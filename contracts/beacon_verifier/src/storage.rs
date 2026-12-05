use soroban_sdk::{contracttype, BytesN, Env};
use sororand_types::{BeaconConfig, SoroRandError};

const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND_TO: u32 = 500_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Config,
    Round(u64),
}

pub fn set_config(env: &Env, config: &BeaconConfig) {
    env.storage().instance().set(&DataKey::Config, config);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_config(env: &Env) -> Result<BeaconConfig, SoroRandError> {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(SoroRandError::Unauthorized)
}

pub fn get_round(env: &Env, round: u64) -> Option<BytesN<32>> {
    let key = DataKey::Round(round);
    let val = env.storage().persistent().get(&key);
    if val.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    val
}

pub fn set_round(env: &Env, round: u64, randomness: &BytesN<32>) {
    let key = DataKey::Round(round);
    env.storage().persistent().set(&key, randomness);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}
