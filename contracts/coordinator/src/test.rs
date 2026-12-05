#![cfg(test)]

extern crate std;

use beacon_verifier::BeaconVerifier;
use soroban_sdk::{
    contract, contractimpl, symbol_short,
    testutils::Address as _,
    token::{Client as TokenClient, StellarAssetClient},
    Address, BytesN, Env,
};
use sororand_types::{RequestStatus, SoroRandError};

use crate::{Coordinator, CoordinatorClient};

const QUICKNET_PK_HEX: &str = "83cf0f2896adee7eb8b5f01fcad3912212c437e0073e911fb90022d3e760183c8c4b450b6a0a6c3ac6a5776a2d1064510d1fec758c921cc22b0e17e63aaf4bcb5ed66304de9cf809bd274ca73bab4af5a6e9c76a4bc09e76eae8991ef5ece45a";
const QUICKNET_CHAIN_HASH_HEX: &str =
    "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971";
const ROUND_1000_SIG_HEX: &str = "b44679b9a59af2ec876b1a6b1ad52ea9b1615fc3982b19576350f93447cb1125e342b73a8dd2bacbe47e4b6b63ed5e39";
const ROUND_1000_RAND_HEX: &str =
    "fe290beca10872ef2fb164d2aa4442de4566183ec51c56ff3cd603d930e54fdd";

fn decode_hex<const N: usize>(hex: &str) -> [u8; N] {
    let bytes = hex.as_bytes();
    assert_eq!(bytes.len(), N * 2);
    let mut out = [0u8; N];
    for i in 0..N {
        let hi = (bytes[i * 2] as char).to_digit(16).unwrap() as u8;
        let lo = (bytes[i * 2 + 1] as char).to_digit(16).unwrap() as u8;
        out[i] = (hi << 4) | lo;
    }
    out
}

#[contract]
pub struct MockConsumer;

#[contractimpl]
impl MockConsumer {
    pub fn fulfill_randomness(
        env: Env,
        request_id: u64,
        round: u64,
        randomness: BytesN<32>,
    ) -> Result<(), SoroRandError> {
        env.storage()
            .instance()
            .set(&symbol_short!("last"), &(request_id, round, randomness));
        Ok(())
    }

    pub fn last(env: Env) -> Option<(u64, u64, BytesN<32>)> {
        env.storage().instance().get(&symbol_short!("last"))
    }
}

struct TestCtx<'a> {
    coordinator: CoordinatorClient<'a>,
    token: TokenClient<'a>,
    requester: Address,
    relayer: Address,
    consumer: MockConsumerClient<'a>,
}

fn setup(env: &Env) -> TestCtx<'_> {
    env.mock_all_auths();

    let admin = Address::generate(env);
    let token_admin = Address::generate(env);
    let requester = Address::generate(env);
    let relayer = Address::generate(env);

    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    StellarAssetClient::new(env, &token_id).mint(&requester, &1_000_000);
    let token = TokenClient::new(env, &token_id);

    let pk = BytesN::from_array(env, &decode_hex::<96>(QUICKNET_PK_HEX));
    let chain_hash = BytesN::from_array(env, &decode_hex::<32>(QUICKNET_CHAIN_HASH_HEX));
    let verifier_id = env.register(
        BeaconVerifier,
        (&admin, &pk, &1692803367u64, &3u64, &chain_hash),
    );

    let coord_id = env.register(
        Coordinator,
        (&admin, &verifier_id, &token_id, &10_000i128),
    );
    let consumer_id = env.register(MockConsumer, ());

    TestCtx {
        coordinator: CoordinatorClient::new(env, &coord_id),
        token,
        requester,
        relayer,
        consumer: MockConsumerClient::new(env, &consumer_id),
    }
}

#[test]
fn test_request_and_fulfill_round_1000() {
    let env = Env::default();
    let ctx = setup(&env);

    let req_id = ctx.coordinator.request_randomness(
        &ctx.requester,
        &ctx.consumer.address,
        &1000u64,
        &25_000i128,
    );
    assert_eq!(req_id, 1);
    assert_eq!(ctx.token.balance(&ctx.requester), 975_000);
    assert_eq!(ctx.token.balance(&ctx.coordinator.address), 25_000);

    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let expected_rand = BytesN::from_array(&env, &decode_hex::<32>(ROUND_1000_RAND_HEX));

    let rand = ctx
        .coordinator
        .fulfill_request(&ctx.relayer, &req_id, &sig);
    assert_eq!(rand, expected_rand);
    assert_eq!(ctx.token.balance(&ctx.relayer), 25_000);
    assert_eq!(ctx.token.balance(&ctx.coordinator.address), 0);
    assert_eq!(ctx.consumer.last(), Some((1u64, 1000u64, expected_rand.clone())));

    let stored = ctx.coordinator.get_request(&req_id).unwrap();
    assert_eq!(stored.status, RequestStatus::Fulfilled);
    assert_eq!(stored.randomness, Some(expected_rand));
}

#[test]
fn test_request_rejects_fee_too_low() {
    let env = Env::default();
    let ctx = setup(&env);

    let res = ctx.coordinator.try_request_randomness(
        &ctx.requester,
        &ctx.consumer.address,
        &1000u64,
        &5_000i128,
    );
    assert_eq!(res, Err(Ok(SoroRandError::FeeTooLow)));
}

#[test]
fn test_cancel_request_refunds_requester() {
    let env = Env::default();
    let ctx = setup(&env);

    let req_id = ctx.coordinator.request_randomness(
        &ctx.requester,
        &ctx.consumer.address,
        &1000u64,
        &20_000i128,
    );
    assert_eq!(ctx.token.balance(&ctx.requester), 980_000);

    ctx.coordinator.cancel_request(&ctx.requester, &req_id);
    assert_eq!(ctx.token.balance(&ctx.requester), 1_000_000);
    assert_eq!(ctx.token.balance(&ctx.coordinator.address), 0);

    let stored = ctx.coordinator.get_request(&req_id).unwrap();
    assert_eq!(stored.status, RequestStatus::Cancelled);

    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let res = ctx
        .coordinator
        .try_fulfill_request(&ctx.relayer, &req_id, &sig);
    assert_eq!(res, Err(Ok(SoroRandError::RequestNotPending)));
}

#[test]
fn test_cancel_request_unauthorized_non_requester() {
    let env = Env::default();
    let ctx = setup(&env);

    let req_id = ctx.coordinator.request_randomness(
        &ctx.requester,
        &ctx.consumer.address,
        &1000u64,
        &20_000i128,
    );
    let intruder = Address::generate(&env);
    let res = ctx.coordinator.try_cancel_request(&intruder, &req_id);
    assert_eq!(res, Err(Ok(SoroRandError::Unauthorized)));
}

#[test]
fn test_fulfill_rejects_invalid_signature() {
    let env = Env::default();
    let ctx = setup(&env);

    let req_id = ctx.coordinator.request_randomness(
        &ctx.requester,
        &ctx.consumer.address,
        &1001u64,
        &20_000i128,
    );
    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let res = ctx
        .coordinator
        .try_fulfill_request(&ctx.relayer, &req_id, &sig);
    assert_eq!(res, Err(Ok(SoroRandError::VerificationFailed)));

    let stored = ctx.coordinator.get_request(&req_id).unwrap();
    assert_eq!(stored.status, RequestStatus::Pending);
}
