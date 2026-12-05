use soroban_sdk::contracterror;

/// Errors returned by SoroRand contracts.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum SoroRandError {
    InvalidPeriod = 1,
    InvalidSignatureLength = 2,
    InvalidPublicKeyLength = 3,
    VerificationFailed = 4,
    FeeTooLow = 5,
    RequestNotFound = 6,
    RequestNotPending = 7,
    Unauthorized = 8,
    RaffleNotFound = 9,
    RaffleClosed = 10,
    RaffleStillOpen = 11,
    NoParticipants = 12,
    AlreadyDrawn = 13,
    AlreadyClaimed = 14,
    ArithmeticOverflow = 15,
}
