#![no_std]

mod storage;
#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractclient, contractimpl, symbol_short, token, Address, BytesN, Env};
use sororand_types::{CoordinatorConfig, RandomnessRequest, RequestStatus, SoroRandError};

#[contractclient(name = "VerifierClient")]
pub trait VerifierInterface {
    fn verify_and_store(
        env: Env,
        round: u64,
        signature_g1: BytesN<48>,
    ) -> Result<BytesN<32>, SoroRandError>;
}

#[contractclient(name = "ConsumerClient")]
pub trait ConsumerInterface {
    fn fulfill_randomness(
        env: Env,
        request_id: u64,
        round: u64,
        randomness: BytesN<32>,
    ) -> Result<(), SoroRandError>;
}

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

    /// Fulfills a pending randomness request by verifying the drand signature, invoking the
    /// consumer callback, and paying out the escrowed fee to `relayer`.
    pub fn fulfill_request(
        env: Env,
        relayer: Address,
        request_id: u64,
        signature_g1: BytesN<48>,
    ) -> Result<BytesN<32>, SoroRandError> {
        relayer.require_auth();

        let mut req = storage::get_request(&env, request_id).ok_or(SoroRandError::RequestNotFound)?;
        if req.status != RequestStatus::Pending {
            return Err(SoroRandError::RequestNotPending);
        }

        let config = storage::get_config(&env)?;
        let verifier_client = VerifierClient::new(&env, &config.verifier);
        let randomness = verifier_client
            .try_verify_and_store(&req.round, &signature_g1)
            .map_err(|_| SoroRandError::VerificationFailed)?
            .map_err(|_| SoroRandError::VerificationFailed)?;

        req.status = RequestStatus::Fulfilled;
        req.randomness = Some(randomness.clone());
        storage::set_request(&env, &req);

        let consumer_client = ConsumerClient::new(&env, &req.callback_contract);
        consumer_client.fulfill_randomness(&request_id, &req.round, &randomness);

        if req.fee > 0 {
            let token_client = token::Client::new(&env, &config.fee_token);
            token_client.transfer(&env.current_contract_address(), &relayer, &req.fee);
        }

        env.events()
            .publish((symbol_short!("rand_ful"), request_id), randomness.clone());

        Ok(randomness)
    }

    /// Cancels a pending randomness request and refunds the escrowed fee to `requester`.
    pub fn cancel_request(
        env: Env,
        requester: Address,
        request_id: u64,
    ) -> Result<(), SoroRandError> {
        requester.require_auth();

        let mut req = storage::get_request(&env, request_id).ok_or(SoroRandError::RequestNotFound)?;
        if req.status != RequestStatus::Pending {
            return Err(SoroRandError::RequestNotPending);
        }
        if req.requester != requester {
            return Err(SoroRandError::Unauthorized);
        }

        req.status = RequestStatus::Cancelled;
        storage::set_request(&env, &req);

        if req.fee > 0 {
            let config = storage::get_config(&env)?;
            let token_client = token::Client::new(&env, &config.fee_token);
            token_client.transfer(&env.current_contract_address(), &requester, &req.fee);
        }

        env.events()
            .publish((symbol_short!("rand_can"), request_id), req.fee);

        Ok(())
    }

    /// Returns a randomness request by ID, if it exists.
    pub fn get_request(env: Env, request_id: u64) -> Option<RandomnessRequest> {
        storage::get_request(&env, request_id)
    }

    /// Returns the stored coordinator configuration.
    pub fn get_config(env: Env) -> Result<CoordinatorConfig, SoroRandError> {
        storage::get_config(&env)
    }
}
