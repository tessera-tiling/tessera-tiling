// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

mod session;

#[test]
fn release_order_and_hostile_documents() {
    let list=br#"[{"tag_name":"1.0.0-alpha.10","draft":false,"assets":[]},{"tag_name":"2.0.0","draft":true,"assets":[]},{"tag_name":"<evil>","draft":false,"assets":[]}]"#;
    let alpha = Version::parse("1.0.0-alpha.7").unwrap();
    assert_eq!(
        select(&alpha, None, list).unwrap().as_deref(),
        Some("1.0.0-alpha.10")
    );
    assert_eq!(select(&alpha, None, b"[]"), Some(None));
    for bad in [
        b"null".as_slice(),
        b"!",
        br#"[{"tag_name":"x","draft":false,"assets":[]}]"#,
        br#"[{"tag_name":"2.0.0"}]"#,
    ] {
        assert!(select(&alpha, None, bad).is_none());
    }
    let stable = Version::parse("1.0.0").unwrap();
    assert_eq!(
        select(
            &stable,
            None,
            br#"{"tag_name":"2.0.0-beta.1","draft":false,"assets":[]}"#
        ),
        Some(None)
    );
    assert_eq!(
        select(
            &stable,
            None,
            br#"{"tag_name":"2.0.0","draft":false,"assets":[]}"#
        )
        .unwrap()
        .as_deref(),
        Some("2.0.0")
    );
}

#[test]
fn a_version_without_a_file_for_this_system_is_not_new() {
    let current = Version::parse("1.0.0-beta.3").unwrap();
    let release = |version: &str, files: &[&str]| {
        serde_json::json!({
            "tag_name": version,
            "draft": false,
            "assets": files.iter().map(|end| serde_json::json!({ "name": format!("tessera-{version}-{end}") })).collect::<Vec<_>>(),
        })
    };
    let others = ["linux-x86_64.tar.gz", "windows-x86_64.msi"];
    let all = [
        others[0],
        others[1],
        "macos-universal-dSYM.zip",
        "macos-universal.dmg",
    ];
    let list = |newest: &[&str]| {
        serde_json::to_vec(&[
            release("1.0.0-beta.5", newest),
            release("1.0.0-beta.4", &all),
        ])
        .unwrap()
    };
    for (platform, newest, wanted) in [
        (Platform::MacOs, &others[..], "1.0.0-beta.4"),
        (Platform::MacOs, &all[..3], "1.0.0-beta.4"),
        (Platform::MacOs, &all[..], "1.0.0-beta.5"),
        (Platform::Linux, &others[..], "1.0.0-beta.5"),
        (Platform::Windows, &others[..], "1.0.0-beta.5"),
    ] {
        assert_eq!(
            select(&current, Some(platform), &list(newest))
                .unwrap()
                .as_deref(),
            Some(wanted),
            "{platform:?} {newest:?}"
        );
    }
}

#[test]
fn day_and_retry_use_elapsed_time_even_when_clock_jumps() {
    let now = Instant::now();
    let mut state = Check::new(None, None, None);
    state.memory.checked_at = Some(1);
    assert!(!state.due(86400, now));
    assert!(state.due(86401, now));
    assert!(state.due(0, now));
    state.complete(None, false, now, 86401);
    assert!(!state.due(200000, now + HOUR - Duration::from_secs(1)));
    assert!(state.due(200000, now + HOUR));
    assert!(!state.start_read(true, true, now, 200000));
}

#[test]
fn refusal_or_unreadable_answer_preserves_card_and_day_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("update-check.json");
    std::fs::write(&file, "broken").unwrap();
    let now = Instant::now();
    let mut state = Check::new(None, None, Some(file.clone()));
    assert!(state.due(5, now));
    state.memory.available = Some("9.0.0".into());
    for reply in [(403, vec![]), (200, b"bad".to_vec())] {
        state.complete(Some(reply), false, now, 10);
        assert!(!state.due(0, now + HOUR));
        state = Check::new(None, None, Some(file.clone()));
        assert!(!state.due(11, now));
        assert!(state.notice(true, true).is_none());
        assert_eq!(state.notice(true, false).as_deref(), Some("9.0.0"));
    }
    state.announce("9.0.0".into());
    state = Check::new(None, None, Some(file));
    assert!(state.notice(true, false).is_none());
}

#[test]
fn manual_read_joins_only_one_worker_and_suppresses_notice() {
    let now = Instant::now();
    let mut state = Check::new(
        None,
        Some(std::sync::Arc::new(|_| {
            Some((
                200,
                br#"[{"tag_name":"9.0.0","draft":false,"assets":[]}]"#.to_vec(),
            ))
        })),
        None,
    );
    assert!(!state.start_read(false, false, now, 10));
    assert!(state.start_read(false, true, now, 10));
    assert!(!state.start_read(true, true, now, 10));
    while state.pending.is_some() {
        assert!(now.elapsed() < Duration::from_secs(5));
        state.poll(Instant::now(), 10);
        std::thread::yield_now();
    }
    assert_eq!(state.memory.available.as_deref(), Some("9.0.0"));
    assert!(state.notice(true, false).is_none());
    state.complete(Some((200, b"[]".to_vec())), false, now, 11);
    assert!(state.memory.available.is_none());
}

#[test]
fn ask_only_on_consent_with_undetermined_system_access() {
    use tessera_settings::NotificationStyle::{Hud, System};
    use tessera_ui::NotificationAccess::{NotApplicable, NotDetermined};
    assert!(ask(false, true, System, NotDetermined));
    assert!(!ask(true, true, System, NotDetermined));
    assert!(!ask(true, false, System, NotDetermined));
    assert!(!ask(false, true, Hud, NotDetermined));
    assert!(!ask(false, true, System, NotApplicable));
}

#[test]
fn a_daily_worker_never_holds_the_loop_or_shutdown() {
    let (started, entered) = std::sync::mpsc::sync_channel(1);
    let (release, wait) = std::sync::mpsc::channel();
    let wait = std::sync::Mutex::new(wait);
    let mut state = Check::new(
        None,
        Some(Arc::new(move |url| {
            started.send(url.to_owned()).unwrap();
            let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
            None
        })),
        None,
    );
    let now = Instant::now();
    assert!(state.start_read(true, false, now, 100));
    let address = entered.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(address.as_str(), STABLE | PREVIEW));
    assert!(!state.poll(now, 100));
    assert!(!state.start_read(true, false, now, 100));
    drop(state);
    // If shutdown joined the worker its receiver would already have gone.
    release.send(()).unwrap();
}

#[test]
fn offline_manual_answer_expires_and_offline_daily_check_stays_silent() {
    let now = Instant::now();
    let mut state = Check::new(None, Some(Arc::new(|_| None)), None);
    state.complete(None, false, now, 2);
    assert!(state.answer.is_none());
    state.complete(None, true, now, 2);
    assert_eq!(state.answer, Some((false, now + HOUR)));
    assert!(state.poll(now + HOUR, 3));
    assert!(state.answer.is_none());
}

#[test]
fn notice_opens_only_the_checked_release() {
    struct Browser;
    impl tessera_ui::Opener for Browser {
        fn open(&self, request: tessera_ui::OpenRequest) -> Result<(), tessera_ui::OpenError> {
            assert_eq!(
                request.target,
                tessera_ui::OpenTarget::Url(
                    "https://github.com/tessera-tiling/tessera-tiling/releases/tag/2.0.0-alpha.10"
                        .into()
                )
            );
            Ok(())
        }
    }
    assert!(open_notes("../latest", &Browser).is_err());
    assert!(open_notes("1..2", &Browser).is_err());
    open_notes("2.0.0-alpha.10", &Browser).unwrap();
}

#[test]
fn daily_answer_counts_sleep_and_bounds_clock_changes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("check.json");
    let mut state = Check::new(None, None, Some(file.clone()));
    let now = Instant::now();
    let wall = DAY.as_secs();
    state.complete(Some((403, vec![])), false, now, wall);
    assert!(!state.due(wall - 1, now + HOUR));
    assert!(state.due(wall - 1, now + DAY));
    assert!(!state.due(wall + DAY.as_secs() - 1, now + HOUR * 8));
    assert!(state.due(wall + 25 * HOUR.as_secs(), now + HOUR * 8));
    assert!(state.due(u64::MAX, now));
    let restarted = Check::new(None, None, Some(file));
    assert!(!restarted.due(wall + 1, now));
    assert!(restarted.due(wall + DAY.as_secs(), now));
    assert!(restarted.due(wall - 1, now));
}

#[test]
fn failed_manual_check_does_not_delay_opt_in() {
    let now = Instant::now();
    let mut state = Check::new(None, Some(Arc::new(|_| None)), None);
    state.complete(None, true, now, 10);
    assert!(!state.start_read(false, false, now, 11));
    assert!(state.start_read(true, false, now, 11));
}

#[test]
fn opt_in_keeps_the_day_after_a_failed_manual_refresh() {
    let now = Instant::now();
    let mut state = Check::new(None, Some(Arc::new(|_| None)), None);
    state.complete(Some((403, vec![])), false, now, 10);
    state.complete(None, true, now, 11);
    assert!(!state.start_read(false, false, now, 11));
    assert!(!state.start_read(true, false, now, 12));
}
