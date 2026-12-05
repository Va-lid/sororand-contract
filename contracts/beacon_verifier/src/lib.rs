#![no_std]

mod storage;

use soroban_sdk::contract;

#[contract]
pub struct BeaconVerifier;
