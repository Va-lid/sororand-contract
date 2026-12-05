#![cfg(test)]

extern crate std;

use beacon_verifier::BeaconVerifier;
use coordinator::{Coordinator, CoordinatorClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token::{Client as TokenClient, StellarAssetClient},
    Address, BytesN, Env,
};
use sororand_types::SoroRandError;

use crate::{DemoRaffle, DemoRaffleClient};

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

struct RaffleTestCtx<'a> {
    raffle: DemoRaffleClient<'a>,
    coordinator: CoordinatorClient<'a>,
    token: TokenClient<'a>,
    creator: Address,
    alice: Address,
    bob: Address,
    carol: Address,
    relayer: Address,
}

fn setup(env: &Env) -> RaffleTestCtx<'_> {
    env.mock_all_auths();

    let admin = Address::generate(env);
    let token_admin = Address::generate(env);
    let creator = Address::generate(env);
    let alice = Address::generate(env);
    let bob = Address::generate(env);
    let carol = Address::generate(env);
    let relayer = Address::generate(env);

    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    let asset = StellarAssetClient::new(env, &token_id);
    for user in [&creator, &alice, &bob, &carol] {
        asset.mint(user, &1_000_000);
    }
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
    let raffle_id = env.register(DemoRaffle, (&coord_id, &token_id));

    RaffleTestCtx {
        raffle: DemoRaffleClient::new(env, &raffle_id),
        coordinator: CoordinatorClient::new(env, &coord_id),
        token,
        creator,
        alice,
        bob,
        carol,
        relayer,
    }
}

#[test]
fn test_end_to_end_raffle_draw_and_claim() {
    let env = Env::default();
    let ctx = setup(&env);

    let raffle_id = ctx
        .raffle
        .create_raffle(&ctx.creator, &100_000i128, &1000u64, &1000u64);
    assert_eq!(raffle_id, 1);

    ctx.raffle.enter(&ctx.alice, &raffle_id);
    ctx.raffle.enter(&ctx.bob, &raffle_id);
    ctx.raffle.enter(&ctx.carol, &raffle_id);
    assert_eq!(ctx.token.balance(&ctx.raffle.address), 300_000);

    env.ledger().with_mut(|l| l.timestamp = 1000);

    let req_id = ctx
        .raffle
        .request_draw(&ctx.creator, &raffle_id, &25_000i128);
    assert_eq!(req_id, 1);

    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let rand = ctx
        .coordinator
        .fulfill_request(&ctx.relayer, &req_id, &sig);
    let expected_rand = decode_hex::<32>(ROUND_1000_RAND_HEX);
    assert_eq!(rand.to_array(), expected_rand);

    let sample = u64::from_be_bytes(expected_rand[..8].try_into().unwrap());
    let expected_idx = (sample % 3) as usize;
    let participants = [&ctx.alice, &ctx.bob, &ctx.carol];
    let expected_winner = participants[expected_idx];

    let data = ctx.raffle.get_raffle(&raffle_id).unwrap();
    assert_eq!(data.winner, Some(expected_winner.clone()));
    assert!(!data.claimed);

    let pre_balance = ctx.token.balance(expected_winner);
    ctx.raffle.claim_prize(expected_winner, &raffle_id);
    assert_eq!(ctx.token.balance(expected_winner), pre_balance + 300_000);
    assert_eq!(ctx.token.balance(&ctx.raffle.address), 0);

    let data_after = ctx.raffle.get_raffle(&raffle_id).unwrap();
    assert!(data_after.claimed);
}

#[test]
fn test_request_draw_fails_before_close_time() {
    let env = Env::default();
    let ctx = setup(&env);

    let raffle_id = ctx
        .raffle
        .create_raffle(&ctx.creator, &100_000i128, &1000u64, &1000u64);
    ctx.raffle.enter(&ctx.alice, &raffle_id);

    let res = ctx
        .raffle
        .try_request_draw(&ctx.creator, &raffle_id, &25_000i128);
    assert_eq!(res, Err(Ok(SoroRandError::RaffleStillOpen)));
}

#[test]
fn test_enter_fails_after_close_time() {
    let env = Env::default();
    let ctx = setup(&env);

    let raffle_id = ctx
        .raffle
        .create_raffle(&ctx.creator, &100_000i128, &1000u64, &1000u64);
    env.ledger().with_mut(|l| l.timestamp = 1000);

    let res = ctx.raffle.try_enter(&ctx.alice, &raffle_id);
    assert_eq!(res, Err(Ok(SoroRandError::RaffleClosed)));
}

#[test]
fn test_claim_prize_rejects_non_winner_and_double_claim() {
    let env = Env::default();
    let ctx = setup(&env);

    let raffle_id = ctx
        .raffle
        .create_raffle(&ctx.creator, &100_000i128, &1000u64, &1000u64);
    ctx.raffle.enter(&ctx.alice, &raffle_id);
    ctx.raffle.enter(&ctx.bob, &raffle_id);

    env.ledger().with_mut(|l| l.timestamp = 1000);
    let req_id = ctx
        .raffle
        .request_draw(&ctx.creator, &raffle_id, &25_000i128);
    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    ctx.coordinator.fulfill_request(&ctx.relayer, &req_id, &sig);

    let winner = ctx.raffle.get_raffle(&raffle_id).unwrap().winner.unwrap();
    let loser = if winner == ctx.alice {
        &ctx.bob
    } else {
        &ctx.alice
    };

    assert_eq!(
        ctx.raffle.try_claim_prize(loser, &raffle_id),
        Err(Ok(SoroRandError::Unauthorized))
    );

    ctx.raffle.claim_prize(&winner, &raffle_id);
    assert_eq!(
        ctx.raffle.try_claim_prize(&winner, &raffle_id),
        Err(Ok(SoroRandError::AlreadyClaimed))
    );
}
