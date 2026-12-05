use soroban_sdk::{contracttype, Address, Env};
use sororand_types::{RaffleData, SoroRandError};

const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND_TO: u32 = 500_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Coordinator,
    TicketToken,
    NextRaffleId,
    Raffle(u64),
    RequestToRaffle(u64),
}

pub fn set_coordinator(env: &Env, coordinator: &Address) {
    env.storage()
        .instance()
        .set(&DataKey::Coordinator, coordinator);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_coordinator(env: &Env) -> Result<Address, SoroRandError> {
    env.storage()
        .instance()
        .get(&DataKey::Coordinator)
        .ok_or(SoroRandError::Unauthorized)
}

pub fn set_ticket_token(env: &Env, token: &Address) {
    env.storage().instance().set(&DataKey::TicketToken, token);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_ticket_token(env: &Env) -> Result<Address, SoroRandError> {
    env.storage()
        .instance()
        .get(&DataKey::TicketToken)
        .ok_or(SoroRandError::Unauthorized)
}

pub fn next_raffle_id(env: &Env) -> Result<u64, SoroRandError> {
    let id: u64 = env
        .storage()
        .instance()
        .get(&DataKey::NextRaffleId)
        .unwrap_or(1);
    let next = id.checked_add(1).ok_or(SoroRandError::ArithmeticOverflow)?;
    env.storage().instance().set(&DataKey::NextRaffleId, &next);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
    Ok(id)
}

pub fn set_raffle(env: &Env, raffle: &RaffleData) {
    let key = DataKey::Raffle(raffle.id);
    env.storage().persistent().set(&key, raffle);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_raffle(env: &Env, raffle_id: u64) -> Option<RaffleData> {
    let key = DataKey::Raffle(raffle_id);
    let val = env.storage().persistent().get(&key);
    if val.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    val
}

pub fn set_request_raffle(env: &Env, request_id: u64, raffle_id: u64) {
    let key = DataKey::RequestToRaffle(request_id);
    env.storage().persistent().set(&key, &raffle_id);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_request_raffle(env: &Env, request_id: u64) -> Option<u64> {
    let key = DataKey::RequestToRaffle(request_id);
    let val = env.storage().persistent().get(&key);
    if val.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    val
}
