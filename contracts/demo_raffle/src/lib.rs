#![no_std]

mod storage;
#[cfg(test)]
mod test;

use soroban_sdk::{
    contract, contractclient, contractimpl, symbol_short, token, Address, BytesN, Env, Vec,
};
use sororand_types::{RaffleData, SoroRandError};

#[contractclient(name = "CoordinatorClient")]
pub trait CoordinatorInterface {
    fn request_randomness(
        env: Env,
        requester: Address,
        callback_contract: Address,
        round: u64,
        fee: i128,
    ) -> Result<u64, SoroRandError>;
}

#[contract]
pub struct DemoRaffle;

#[contractimpl]
impl DemoRaffle {
    /// Initializes the demo raffle with the SoroRand coordinator and ticket token.
    pub fn __constructor(env: Env, coordinator: Address, ticket_token: Address) {
        storage::set_coordinator(&env, &coordinator);
        storage::set_ticket_token(&env, &ticket_token);
    }

    /// Creates a new raffle targeting a future `drand_round`.
    pub fn create_raffle(
        env: Env,
        creator: Address,
        ticket_price: i128,
        close_time: u64,
        drand_round: u64,
    ) -> Result<u64, SoroRandError> {
        creator.require_auth();

        if ticket_price <= 0 {
            return Err(SoroRandError::FeeTooLow);
        }

        let id = storage::next_raffle_id(&env)?;
        let raffle = RaffleData {
            id,
            creator,
            ticket_price,
            close_time,
            drand_round,
            request_id: None,
            participants: Vec::new(&env),
            winner: None,
            claimed: false,
        };
        storage::set_raffle(&env, &raffle);

        env.events().publish((symbol_short!("raf_new"), id), drand_round);

        Ok(id)
    }

    /// Purchases a ticket for an open raffle.
    pub fn enter(env: Env, participant: Address, raffle_id: u64) -> Result<(), SoroRandError> {
        participant.require_auth();

        let mut raffle =
            storage::get_raffle(&env, raffle_id).ok_or(SoroRandError::RaffleNotFound)?;
        if env.ledger().timestamp() >= raffle.close_time || raffle.request_id.is_some() {
            return Err(SoroRandError::RaffleClosed);
        }

        let ticket_token = storage::get_ticket_token(&env)?;
        let token_client = token::Client::new(&env, &ticket_token);
        token_client.transfer(
            &participant,
            &env.current_contract_address(),
            &raffle.ticket_price,
        );

        raffle.participants.push_back(participant.clone());
        storage::set_raffle(&env, &raffle);

        env.events()
            .publish((symbol_short!("raf_enter"), raffle_id), participant);

        Ok(())
    }

    /// Requests verifiable randomness from the SoroRand coordinator after `close_time`.
    pub fn request_draw(
        env: Env,
        caller: Address,
        raffle_id: u64,
        fee: i128,
    ) -> Result<u64, SoroRandError> {
        caller.require_auth();

        let mut raffle =
            storage::get_raffle(&env, raffle_id).ok_or(SoroRandError::RaffleNotFound)?;
        if env.ledger().timestamp() < raffle.close_time {
            return Err(SoroRandError::RaffleStillOpen);
        }
        if raffle.request_id.is_some() || raffle.winner.is_some() {
            return Err(SoroRandError::AlreadyDrawn);
        }
        if raffle.participants.is_empty() {
            return Err(SoroRandError::NoParticipants);
        }

        let coordinator_addr = storage::get_coordinator(&env)?;
        let coordinator_client = CoordinatorClient::new(&env, &coordinator_addr);
        let request_id = coordinator_client.request_randomness(
            &caller,
            &env.current_contract_address(),
            &raffle.drand_round,
            &fee,
        );

        raffle.request_id = Some(request_id);
        storage::set_raffle(&env, &raffle);
        storage::set_request_raffle(&env, request_id, raffle_id);

        env.events()
            .publish((symbol_short!("raf_draw"), raffle_id), request_id);

        Ok(request_id)
    }

    /// Coordinator callback that selects the raffle winner from verified `randomness`.
    pub fn fulfill_randomness(
        env: Env,
        request_id: u64,
        round: u64,
        randomness: BytesN<32>,
    ) -> Result<(), SoroRandError> {
        let coordinator = storage::get_coordinator(&env)?;
        coordinator.require_auth();

        let raffle_id =
            storage::get_request_raffle(&env, request_id).ok_or(SoroRandError::RequestNotFound)?;
        let mut raffle =
            storage::get_raffle(&env, raffle_id).ok_or(SoroRandError::RaffleNotFound)?;

        if raffle.drand_round != round || raffle.request_id != Some(request_id) {
            return Err(SoroRandError::RequestNotFound);
        }
        if raffle.winner.is_some() {
            return Err(SoroRandError::AlreadyDrawn);
        }
        if raffle.participants.is_empty() {
            return Err(SoroRandError::NoParticipants);
        }

        let rand_bytes = randomness.to_array();
        let sample = u64::from_be_bytes([
            rand_bytes[0],
            rand_bytes[1],
            rand_bytes[2],
            rand_bytes[3],
            rand_bytes[4],
            rand_bytes[5],
            rand_bytes[6],
            rand_bytes[7],
        ]);
        let count = raffle.participants.len() as u64;
        let winner_idx = sample
            .checked_rem(count)
            .ok_or(SoroRandError::ArithmeticOverflow)? as u32;
        let winner = raffle
            .participants
            .get(winner_idx)
            .ok_or(SoroRandError::NoParticipants)?;

        raffle.winner = Some(winner.clone());
        storage::set_raffle(&env, &raffle);

        env.events()
            .publish((symbol_short!("raf_win"), raffle_id), winner);

        Ok(())
    }

    /// Transfers the accumulated ticket pot to the winning participant.
    pub fn claim_prize(env: Env, winner: Address, raffle_id: u64) -> Result<(), SoroRandError> {
        winner.require_auth();

        let mut raffle =
            storage::get_raffle(&env, raffle_id).ok_or(SoroRandError::RaffleNotFound)?;
        if raffle.winner.as_ref() != Some(&winner) {
            return Err(SoroRandError::Unauthorized);
        }
        if raffle.claimed {
            return Err(SoroRandError::AlreadyClaimed);
        }

        let pot = raffle
            .ticket_price
            .checked_mul(raffle.participants.len() as i128)
            .ok_or(SoroRandError::ArithmeticOverflow)?;

        raffle.claimed = true;
        storage::set_raffle(&env, &raffle);

        if pot > 0 {
            let ticket_token = storage::get_ticket_token(&env)?;
            let token_client = token::Client::new(&env, &ticket_token);
            token_client.transfer(&env.current_contract_address(), &winner, &pot);
        }

        env.events()
            .publish((symbol_short!("raf_claim"), raffle_id), (winner, pot));

        Ok(())
    }

    /// Returns raffle data by ID, if it exists.
    pub fn get_raffle(env: Env, raffle_id: u64) -> Option<RaffleData> {
        storage::get_raffle(&env, raffle_id)
    }
}
