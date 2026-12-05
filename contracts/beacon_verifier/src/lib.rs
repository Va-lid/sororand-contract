#![no_std]

#[allow(dead_code)]
mod crypto;
#[allow(dead_code)]
mod storage;

use soroban_sdk::contract;

#[contract]
pub struct BeaconVerifier;
