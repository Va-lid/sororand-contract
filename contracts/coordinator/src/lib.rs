#![no_std]

mod storage;

use soroban_sdk::{contract, contractimpl, symbol_short, token, Address, Env};
use sororand_types::{CoordinatorConfig, RandomnessRequest, RequestStatus, SoroRandError};

#[contract]
pub struct Coordinator;

#[contractimpl]
impl Coordinator {
    /// Initializes the coordinator with verifier, fee token, and minimum fee.
    pub fn __constructor(
        env: Env,
        admin: Address,
        verifier: Address,
        fee_token: Address,
        min_fee: i128,
    ) -> Result<(), SoroRandError> {
        if min_fee < 0 {
            return Err(SoroRandError::FeeTooLow);
        }
        let config = CoordinatorConfig {
            admin,
            verifier,
            fee_token,
            min_fee,
        };
        storage::set_config(&env, &config);
        Ok(())
    }

    /// Creates a randomness request and escrows `fee` in the SAC fee token.
    pub fn request_randomness(
        env: Env,
        requester: Address,
        callback_contract: Address,
        round: u64,
        fee: i128,
    ) -> Result<u64, SoroRandError> {
        requester.require_auth();

        let config = storage::get_config(&env)?;
        if fee < config.min_fee || fee < 0 {
            return Err(SoroRandError::FeeTooLow);
        }

        if fee > 0 {
            let token_client = token::Client::new(&env, &config.fee_token);
            token_client.transfer(&requester, &env.current_contract_address(), &fee);
        }

        let id = storage::next_request_id(&env)?;
        let req = RandomnessRequest {
            id,
            requester,
            callback_contract,
            round,
            fee,
            status: RequestStatus::Pending,
            randomness: None,
        };
        storage::set_request(&env, &req);

        env.events().publish((symbol_short!("rand_req"), id), round);

        Ok(id)
    }
}
