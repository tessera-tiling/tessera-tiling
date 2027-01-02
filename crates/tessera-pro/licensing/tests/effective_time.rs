// SPDX-License-Identifier: Elastic-2.0
use tessera_license::{ClockError, EffectiveTime, TimeSample, effective_time};

const T: u64 = 1_800_000_000;

fn sample(wall: u64, floor: u64) -> TimeSample {
    TimeSample { wall, floor }
}

#[test]
fn wall_ahead_of_floor_advances_both() {
    assert_eq!(
        effective_time(sample(T + 60, T)),
        Ok(EffectiveTime {
            now: T + 60,
            floor: T + 60
        })
    );
}

#[test]
fn small_correction_never_moves_backwards() {
    assert_eq!(
        effective_time(sample(T - 300, T)),
        Ok(EffectiveTime { now: T, floor: T })
    );
}

#[test]
fn rollback_beyond_tolerance_resolves_no_time() {
    assert_eq!(
        effective_time(sample(T - 301, T)),
        Err(ClockError::Rollback)
    );
}

#[test]
fn clock_recovery_clears_rollback() {
    assert!(effective_time(sample(T - 3600, T)).is_err());
    assert_eq!(effective_time(sample(T + 1, T)).unwrap().now, T + 1);
}

#[test]
fn restart_with_persisted_floor_keeps_expiry() {
    // A lease seen expired at the floor stays expired after a restart with an earlier wall clock.
    let expiry = T;
    let now = effective_time(sample(T - 120, T)).unwrap().now;
    assert!(now >= expiry);
}
