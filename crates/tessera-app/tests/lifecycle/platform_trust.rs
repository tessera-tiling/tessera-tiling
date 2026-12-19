// SPDX-License-Identifier: GPL-3.0-or-later
use std::os::unix::fs::PermissionsExt;

use tessera_app::platform::trust::{Privilege, TrustError, compose, current, verify};
use tessera_ui::provider::LocationFault;

const PLAIN: Privilege = Privilege {
    at_secure: false,
    uid: 1000,
    euid: 1000,
    suid: 1000,
    gid: 1000,
    egid: 1000,
    sgid: 1000,
    sudo: false,
};

#[test]
fn privilege_elevation_checks() {
    assert!(!PLAIN.is_elevated());

    let secure = Privilege {
        at_secure: true,
        ..PLAIN
    };
    assert!(secure.is_elevated());

    let setuid = Privilege { euid: 0, ..PLAIN };
    assert!(setuid.is_elevated());

    let saved_suid = Privilege { suid: 0, ..PLAIN };
    assert!(saved_suid.is_elevated());

    let setgid = Privilege { egid: 0, ..PLAIN };
    assert!(setgid.is_elevated());

    let saved_sgid = Privilege { sgid: 0, ..PLAIN };
    assert!(saved_sgid.is_elevated());

    let sudo = Privilege {
        sudo: true,
        ..PLAIN
    };
    assert!(sudo.is_elevated());
}

#[test]
fn verify_checks_real_files_and_symlinks() {
    let temp = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let target = temp.path().join("target.so");
    std::fs::write(&target, b"elf").expect("write");
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).expect("chmod");

    let current_user = current(|_| None).euid;
    let verified = verify(&target, current_user, None).expect("verify ok");
    assert_eq!(verified.resolved, std::fs::canonicalize(&target).unwrap());

    // Symlink to target
    let link = temp.path().join("link.so");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    let verified_link = verify(&link, current_user, None).expect("verify link ok");
    assert_eq!(
        verified_link.resolved,
        std::fs::canonicalize(&target).unwrap()
    );

    // Dangling symlink
    let dangling = temp.path().join("dangling.so");
    std::os::unix::fs::symlink(temp.path().join("nonexistent"), &dangling).expect("symlink");
    match verify(&dangling, current_user, None) {
        Err(TrustError::Missing { .. }) => {}
        other => panic!("expected Missing, got {other:?}"),
    }

    // Non-existent path
    match verify(&temp.path().join("none.so"), current_user, None) {
        Err(TrustError::Missing { .. }) => {}
        other => panic!("expected Missing, got {other:?}"),
    }

    // World writable target
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o777)).expect("chmod");
    match verify(&target, current_user, None) {
        Err(TrustError::Unsafe {
            fault: LocationFault::WritableByOthers,
            ..
        }) => {}
        other => panic!("expected WritableByOthers, got {other:?}"),
    }
}

/// A process environment built from `set`, as [`compose`] reads it.
fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        set.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

#[test]
fn unknown_saved_ids_fail_closed() {
    let known = Some((1000, 1000, 1000));
    let plain =
        |users, groups| compose(false, users, groups, (1000, 1000), (1000, 1000), vars(&[]));
    assert!(!plain(known, known).is_elevated());
    assert!(plain(None, known).is_elevated());
    assert!(plain(known, None).is_elevated());
    assert!(plain(None, None).is_elevated());
    // Without saved ids the real and effective ones are reported, the saved id
    // standing in as the effective one.
    let fallback = compose(false, None, known, (1000, 0), (1000, 1000), vars(&[]));
    assert_eq!((fallback.uid, fallback.euid, fallback.suid), (1000, 0, 0));
    // Saved ids that differ elevate with every other fact known.
    assert!(plain(Some((1000, 1000, 0)), known).is_elevated());
    // The kernel's `AT_SECURE` elevates on its own.
    let secure = compose(true, known, known, (1000, 1000), (1000, 1000), vars(&[]));
    assert!(secure.is_elevated());
}

#[test]
fn every_privilege_tool_marker_makes_root_a_session() {
    for marker in [
        "SUDO_UID",
        "SUDO_USER",
        "SUDO_COMMAND",
        "DOAS_USER",
        "PKEXEC_UID",
    ] {
        let env = [(marker, "0")];
        let session = |ids| compose(false, Some(ids), Some(ids), (0, 0), (0, 0), vars(&env));
        assert!(session((1000, 0, 0)).sudo, "{marker}, euid 0");
        assert!(session((0, 1000, 1000)).sudo, "{marker}, uid 0");
        assert!(session((0, 0, 0)).sudo, "{marker}, both 0");
    }
    // Root without any marker is not a session, and a name marker alone does not
    // make a non-root process one.
    let root = (0, 0, 0);
    assert!(!compose(false, Some(root), Some(root), (0, 0), (0, 0), vars(&[])).sudo);
    let user = Some((1000, 1000, 1000));
    let named = vars(&[("SUDO_USER", "x")]);
    assert!(!compose(false, user, user, (1000, 1000), (1000, 1000), named).sudo);
}

#[test]
fn an_invoker_other_than_the_process_user_is_a_session() {
    let alice = Some((1001, 1001, 1001));
    let session = |ids, env: &[(&str, &str)]| {
        compose(false, ids, ids, (1001, 1001), (1001, 1001), vars(env)).sudo
    };
    // `sudo -u alice` from uid 1000: every id is alice's and there is no AT_SECURE,
    // but the invoker id names someone else.
    assert!(session(alice, &[("SUDO_UID", "1000")]));
    assert!(session(alice, &[("PKEXEC_UID", "1000")]));
    // The same user is not elevated by its own invoker id.
    assert!(!session(alice, &[("SUDO_UID", "1001")]));
    // An invoker id that does not parse fails closed.
    assert!(session(alice, &[("SUDO_UID", "junk")]));
}
