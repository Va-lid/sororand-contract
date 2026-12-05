#![cfg(test)]

extern crate std;

use soroban_sdk::{testutils::Address as _, Address, BytesN, Env};
use sororand_types::SoroRandError;

use crate::{BeaconVerifier, BeaconVerifierClient};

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

fn setup_verifier(env: &Env) -> (BeaconVerifierClient<'_>, Address) {
    let admin = Address::generate(env);
    let pk = BytesN::from_array(env, &decode_hex::<96>(QUICKNET_PK_HEX));
    let chain_hash = BytesN::from_array(env, &decode_hex::<32>(QUICKNET_CHAIN_HASH_HEX));
    let contract_id = env.register(
        BeaconVerifier,
        (&admin, &pk, &1692803367u64, &3u64, &chain_hash),
    );
    (BeaconVerifierClient::new(env, &contract_id), admin)
}

#[test]
fn test_verify_and_store_real_drand_quicknet_round_1000() {
    let env = Env::default();
    let (client, admin) = setup_verifier(&env);

    let cfg = client.get_config();
    assert_eq!(cfg.admin, admin);
    assert_eq!(cfg.period, 3);
    assert_eq!(cfg.genesis_time, 1692803367);

    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let expected_rand = BytesN::from_array(&env, &decode_hex::<32>(ROUND_1000_RAND_HEX));

    let rand = client.verify_and_store(&1000u64, &sig);
    assert_eq!(rand, expected_rand);
    assert_eq!(client.get_round(&1000u64), Some(expected_rand));
}

#[test]
fn test_verify_and_store_uses_cache_on_repeat_round() {
    let env = Env::default();
    let (client, _) = setup_verifier(&env);

    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let expected_rand = BytesN::from_array(&env, &decode_hex::<32>(ROUND_1000_RAND_HEX));
    assert_eq!(client.verify_and_store(&1000u64, &sig), expected_rand);

    // Repeat call returns cached value even with a zeroed signature.
    let dummy_sig = BytesN::from_array(&env, &[0u8; 48]);
    assert_eq!(client.verify_and_store(&1000u64, &dummy_sig), expected_rand);
}

#[test]
fn test_verify_and_store_rejects_invalid_signature() {
    let env = Env::default();
    let (client, _) = setup_verifier(&env);

    let sig = BytesN::from_array(&env, &decode_hex::<48>(ROUND_1000_SIG_HEX));
    let res = client.try_verify_and_store(&1001u64, &sig);
    assert_eq!(res, Err(Ok(SoroRandError::VerificationFailed)));
    assert_eq!(client.get_round(&1001u64), None);
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn test_constructor_rejects_zero_period() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let pk = BytesN::from_array(&env, &decode_hex::<96>(QUICKNET_PK_HEX));
    let chain_hash = BytesN::from_array(&env, &decode_hex::<32>(QUICKNET_CHAIN_HASH_HEX));
    env.register(
        BeaconVerifier,
        (&admin, &pk, &1692803367u64, &0u64, &chain_hash),
    );
}
