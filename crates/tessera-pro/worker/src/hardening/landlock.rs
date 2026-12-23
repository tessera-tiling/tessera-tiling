// SPDX-License-Identifier: Elastic-2.0
//! The Landlock filesystem, network and scope ruleset.

#![forbid(unsafe_code)]

use landlock::{
    ABI, Access, AccessFs, AccessNet, CompatLevel, Compatible, LandlockStatus, RestrictionStatus,
    Ruleset, RulesetAttr, RulesetStatus, Scope,
};

use super::{HardeningError, HardeningReport};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulesetEnforcement {
    FullyEnforced,
    PartiallyEnforced,
    NotEnforced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandlockKernelStatus {
    Available,
    NotEnabled,
    NotImplemented,
}

/// Landlock ABI requested from the kernel: the highest known to landlock 0.4.7
/// (Linux 7.1). BestEffort drops the rights the running kernel does not know yet
/// (ResolveUnix below 7.1, Scope below 6.12, Net below 6.7).
pub(super) const REQUESTED_ABI: ABI = ABI::V9;

/// Restricts the calling process with the Landlock ruleset and checks the floor.
pub(super) fn apply() -> Result<HardeningReport, HardeningError> {
    let status: RestrictionStatus = Ruleset::default()
        .set_compatibility(CompatLevel::BestEffort)
        .handle_access(AccessFs::from_all(REQUESTED_ABI))?
        .handle_access(AccessNet::from_all(REQUESTED_ABI))?
        .scope(Scope::from_all(REQUESTED_ABI))?
        .create()?
        .restrict_self()?;

    let landlock_ruleset = match status.ruleset {
        RulesetStatus::FullyEnforced => RulesetEnforcement::FullyEnforced,
        RulesetStatus::PartiallyEnforced => RulesetEnforcement::PartiallyEnforced,
        RulesetStatus::NotEnforced => RulesetEnforcement::NotEnforced,
    };

    let (landlock_status, effective_abi) = match status.landlock {
        LandlockStatus::Available { effective_abi, .. } => {
            (LandlockKernelStatus::Available, Some(effective_abi as u32))
        }
        LandlockStatus::NotEnabled => (LandlockKernelStatus::NotEnabled, None),
        LandlockStatus::NotImplemented => (LandlockKernelStatus::NotImplemented, None),
    };

    check_floor(landlock_ruleset, landlock_status)?;
    Ok(HardeningReport {
        landlock_ruleset,
        no_new_privs: status.no_new_privs,
        landlock_status,
        effective_abi,
    })
}

/// The accepted Landlock floor: any ABI >= 1 (Linux 5.13) serves, so custom
/// layouts keep working on older kernels, and only a kernel without Landlock is
/// refused. `REQUESTED_ABI` is requested best-effort, so every kernel older than
/// 7.1 reports `PartiallyEnforced`; `apply` logs that at ERROR and keeps doing
/// so, though on 6.12-7.0 the only missing right is the moot ResolveUnix. What
/// each older ABI leaves open:
///
/// - Net (ABI 4, 6.7) and Scope (ABI 6, 6.12): mitigated by seccomp. No socket
///   can be created, and the kill family, the `fcntl` owner/signal commands and
///   `prlimit64` of another process (its limits end in signals) are denied.
/// - Refer (ABI 2, 5.19): no gap, ABI 1 always denies reparenting.
/// - Truncate (ABI 3, 6.2): mitigated by seccomp. On 5.13-6.1 `truncate(2)` by
///   path is the one way left to shrink a file (`open(O_TRUNC)` needs a file
///   right and the ruleset grants none, and `ftruncate(2)` needs an open file,
///   but the worker holds pipes only), and seccomp denies it.
/// - Metadata (no ABI has a right for it): mode, owner, timestamps, extended
///   attributes and inode flags (`file_setattr`, Linux 6.17: project id, extsize,
///   NODUMP/NOATIME/SYNC/DAX) by path (`chmod`, `chown`, `utimensat`, `setxattr`, ...) are
///   denied by seccomp on every kernel. Their descriptor forms (`fchmod`,
///   `fchown`, `fsetxattr`, ...) stay open: the worker holds pipes only.
/// - IoctlDev (ABI 5, 6.10): NOT covered, but it needs an already-open device
///   descriptor and the daemon hands the worker pipes only.
/// - ResolveUnix (ABI 9, 7.1): moot, no socket can be created.
///
/// Accepted residual risk: the IoctlDev gap below 6.10 and the descriptor forms
/// of the metadata calls. Both need a descriptor that is not a pipe, so they
/// are reachable only once native code runs inside the worker (a QuickJS
/// escape) and the daemon passes it one.
fn check_floor(
    enforcement: RulesetEnforcement,
    kernel: LandlockKernelStatus,
) -> Result<(), HardeningError> {
    match enforcement {
        RulesetEnforcement::NotEnforced => Err(HardeningError::LandlockNotEnforced(kernel)),
        RulesetEnforcement::PartiallyEnforced | RulesetEnforcement::FullyEnforced => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_landlock_floor_refuses_only_a_kernel_without_landlock() {
        assert!(matches!(
            check_floor(
                RulesetEnforcement::NotEnforced,
                LandlockKernelStatus::NotEnabled
            ),
            Err(HardeningError::LandlockNotEnforced(
                LandlockKernelStatus::NotEnabled
            ))
        ));
        for accepted in [
            RulesetEnforcement::PartiallyEnforced,
            RulesetEnforcement::FullyEnforced,
        ] {
            assert!(
                check_floor(accepted, LandlockKernelStatus::Available).is_ok(),
                "{accepted:?} must be served"
            );
        }
    }
}
