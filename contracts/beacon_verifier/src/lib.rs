#![no_std]

mod crypto;
mod storage;
#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, symbol_short, Address, Bytes, BytesN, Env};
use sororand_types::{BeaconConfig, SoroRandError};

#[contract]
pub struct BeaconVerifier;

#[contractimpl]
impl BeaconVerifier {
    /// Initializes the beacon verifier with drand chain parameters.
    pub fn __constructor(
        env: Env,
        admin: Address,
        public_key_g2: BytesN<96>,
        genesis_time: u64,
        period: u64,
        chain_hash: BytesN<32>,
    ) -> Result<(), SoroRandError> {
        if period == 0 {
            return Err(SoroRandError::InvalidPeriod);
        }
        // Validate that public_key_g2 is a valid compressed G2 point in the subgroup.
        let pk_uncompressed = crypto::decompress_g2(&public_key_g2)
            .map_err(|_| SoroRandError::InvalidPublicKeyLength)?;
        let pk = soroban_sdk::crypto::bls12_381::G2Affine::from_bytes(BytesN::from_array(
            &env,
            &pk_uncompressed,
        ));
        if !env.crypto().bls12_381().g2_is_in_subgroup(&pk) {
            return Err(SoroRandError::InvalidPublicKeyLength);
        }

        let config = BeaconConfig {
            admin,
            public_key_g2,
            genesis_time,
            period,
            chain_hash,
        };
        storage::set_config(&env, &config);
        Ok(())
    }

    /// Permissionlessly verifies a drand quicknet signature and caches `sha256(signature_g1)`.
    pub fn verify_and_store(
        env: Env,
        round: u64,
        signature_g1: BytesN<48>,
    ) -> Result<BytesN<32>, SoroRandError> {
        if let Some(cached) = storage::get_round(&env, round) {
            return Ok(cached);
        }

        let config = storage::get_config(&env)?;
        crypto::verify_drand_signature(&env, &config.public_key_g2, round, &signature_g1)?;

        let randomness = env
            .crypto()
            .sha256(&Bytes::from_slice(&env, &signature_g1.to_array()))
            .to_bytes();
        storage::set_round(&env, round, &randomness);

        env.events()
            .publish((symbol_short!("round_ver"), round), randomness.clone());

        Ok(randomness)
    }

    /// Returns cached randomness for `round`, if verified.
    pub fn get_round(env: Env, round: u64) -> Option<BytesN<32>> {
        storage::get_round(&env, round)
    }

    /// Returns the stored beacon configuration.
    pub fn get_config(env: Env) -> Result<BeaconConfig, SoroRandError> {
        storage::get_config(&env)
    }
}
