use soroban_sdk::{contracttype, Env};
use sororand_types::{CoordinatorConfig, RandomnessRequest, SoroRandError};

const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND_TO: u32 = 500_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Config,
    NextRequestId,
    Request(u64),
}

pub fn set_config(env: &Env, config: &CoordinatorConfig) {
    env.storage().instance().set(&DataKey::Config, config);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_config(env: &Env) -> Result<CoordinatorConfig, SoroRandError> {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(SoroRandError::Unauthorized)
}

pub fn next_request_id(env: &Env) -> Result<u64, SoroRandError> {
    let id: u64 = env
        .storage()
        .instance()
        .get(&DataKey::NextRequestId)
        .unwrap_or(1);
    let next = id.checked_add(1).ok_or(SoroRandError::ArithmeticOverflow)?;
    env.storage().instance().set(&DataKey::NextRequestId, &next);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
    Ok(id)
}

pub fn set_request(env: &Env, req: &RandomnessRequest) {
    let key = DataKey::Request(req.id);
    env.storage().persistent().set(&key, req);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_request(env: &Env, request_id: u64) -> Option<RandomnessRequest> {
    let key = DataKey::Request(request_id);
    let val = env.storage().persistent().get(&key);
    if val.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    val
}
