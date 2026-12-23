// SPDX-License-Identifier: Elastic-2.0
// The listener-wide ceiling as the server shares it (the buckets themselves
// are tested in `tessera-core`).

use tessera_core::mcp::{RateLimits, Tick, TokenBucket, ToolClass};
use tessera_mcp::policy::SharedLimiter;

#[test]
fn the_shared_limiter_spends_its_own_ceiling() {
    let t0 = Tick(0);
    let shared = SharedLimiter::new(TokenBucket::global(RateLimits::STANDARD, t0));
    let spent = std::iter::from_fn(|| shared.take(t0, ToolClass::Mutate).then_some(())).count();
    assert_eq!(
        spent,
        RateLimits::STANDARD.mutate_burst * RateLimits::STANDARD.global_factor
    );
}
