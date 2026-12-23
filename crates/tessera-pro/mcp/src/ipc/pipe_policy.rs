// SPDX-License-Identifier: Elastic-2.0
//! Windows pipe creation and trust rules, independent of handle management.

pub(super) struct PipePolicy {
    pub descriptor: String,
    pub first: bool,
    pub reject_remote: bool,
}

impl PipePolicy {
    pub fn new(user: &str, first: bool) -> Self {
        Self {
            descriptor: format!("O:{user}D:P(A;;GA;;;{user})"),
            first,
            reject_remote: true,
        }
    }
}

pub(crate) fn check_owner(user: &str, owner: &str) -> std::io::Result<()> {
    if user == owner {
        Ok(())
    } else {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }
}

pub(crate) fn check_session(local: u32, peer: u32) -> std::io::Result<()> {
    if local == peer {
        Ok(())
    } else {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const USER: &str = "S-1-5-21-1-2-3-1001";

    #[test]
    fn pipe_access_is_protected_and_exclusive_to_the_owner() {
        assert_eq!(
            PipePolicy::new(USER, true).descriptor,
            format!("O:{USER}D:P(A;;GA;;;{USER})")
        );
    }
    #[test]
    fn pipe_creation_claims_the_first_instance_only_once() {
        assert!(PipePolicy::new(USER, true).first);
        assert!(!PipePolicy::new(USER, false).first);
    }
    #[test]
    fn pipe_rejects_remote_clients_on_every_instance() {
        for first in [true, false] {
            assert!(PipePolicy::new(USER, first).reject_remote);
        }
    }
    #[test]
    fn pipe_owner_must_match_before_a_stream_can_be_used() {
        assert!(check_owner(USER, USER).is_ok());
        assert!(check_owner(USER, "S-1-5-21-1-2-3-1002").is_err());
    }
    #[test]
    fn matching_user_cannot_cross_sessions() {
        assert!(check_session(1, 1).is_ok());
        assert_eq!(
            check_session(1, 2).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
    }
}
