use soroban_sdk::{contracttype, Address, BytesN, Vec};

/// Configuration for the `beacon_verifier` contract.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BeaconConfig {
    pub admin: Address,
    pub public_key_g2: BytesN<96>,
    pub genesis_time: u64,
    pub period: u64,
    pub chain_hash: BytesN<32>,
}

/// Lifecycle status of a coordinator randomness request.
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum RequestStatus {
    Pending,
    Fulfilled,
    Cancelled,
}

/// A randomness request escrowed in the `coordinator` contract.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RandomnessRequest {
    pub id: u64,
    pub requester: Address,
    pub callback_contract: Address,
    pub round: u64,
    pub fee: i128,
    pub status: RequestStatus,
    pub randomness: Option<BytesN<32>>,
}

/// Configuration for the `coordinator` contract.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoordinatorConfig {
    pub admin: Address,
    pub verifier: Address,
    pub fee_token: Address,
    pub min_fee: i128,
}

/// State of a raffle in the `demo_raffle` consumer contract.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RaffleData {
    pub id: u64,
    pub creator: Address,
    pub ticket_price: i128,
    pub close_time: u64,
    pub drand_round: u64,
    pub request_id: Option<u64>,
    pub participants: Vec<Address>,
    pub winner: Option<Address>,
    pub claimed: bool,
}
