// SPDX-License-Identifier: Elastic-2.0
//! Offline licence verification. Pure: no I/O, no clock, no environment.

mod display;
mod key;
mod lease;
mod time;

pub use key::{IdPolicy, License, LicenseError, TRUSTED, TrustedKey, verify};
pub use lease::{
    Lease, LeaseError, MAX_FUTURE_SKEW, MAX_LEASE_LIFETIME, SeatProof, TRUSTED_LEASE_KEYS,
    TrustedLeaseKey, secret_commitment, verify_lease,
};
pub use time::{ClockError, EffectiveTime, TimeSample, effective_time};
