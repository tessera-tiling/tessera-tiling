// SPDX-License-Identifier: GPL-3.0-or-later
//! The control port reads the context profiles and sets or clears the user's
//! explicit choice; a missing or invalid name is refused with a typed error.

use std::sync::Arc;
use std::time::Instant;

use rstest::rstest;
use serde_json::{Value, json};
use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::{App, Input};
use tessera_app_test_support::harness::session::session_with_config;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_control::{CONFIRM_DEADLINE, Request, Response};

use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tokio::sync::oneshot;

const PROFILES: &str = "\
profiles:
  - name: evening
    priority: 3
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
  - name: travel
    when:
      network: { ssid: hotel }
    set:
      window-margin-size: 2
";

/// A Pro session on [`PROFILES`] at Monday noon: no profile matches.
fn noon_session() -> (tempfile::TempDir, App) {
    let (dir, mut session) = session_with_config(PROFILES);
    session.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    let clock = Arc::new(FakeWallClock::default());
    clock.set(Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(12, 0).unwrap(),
    }));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
    session.handle(Input::Tick).result.expect("tick");
    session.drain_feedback();
    (dir, session)
}

fn ask(session: &mut App, request: Request) -> Value {
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        session,
        &|_| true,
        ControlJob {
            number: None,
            request,
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    match receiver
        .try_recv()
        .expect("the request is answered at once")
    {
        Response::Json(value) => value,
        other => panic!("expected a JSON answer, got {other:?}"),
    }
}

fn active(session: &App) -> Option<String> {
    session
        .active_profile()
        .map(|name| name.as_str().to_owned())
}

#[test]
fn reading_lists_the_profiles_and_why_none_is_active() {
    let (_dir, mut session) = noon_session();
    let read = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadProfiles),
    );
    assert_eq!(
        read,
        json!({
            "profiles": [
                { "name": "evening", "priority": 3, "verdict":{"Failed":[["Time",null]]} },
                { "name": "travel", "priority": 0, "verdict":{"Failed":[["Network","Unsupported"]]} },
            ],
            "facts":{"outputs":true,"focused-app":true,"time":true,"network":false},
            "active": null,
            "manual": null,
            "reason": "NoMatch",
            "unknown": [ { "fact": "Network", "reason": "Unsupported" } ],
            "access": "available",
        })
    );
}

#[test]
fn a_chosen_profile_wins_until_the_choice_is_cleared() {
    let (_dir, mut session) = noon_session();
    let chosen = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::UseProfile(Some(
            "evening".into(),
        ))),
    );
    assert_eq!(chosen, json!({ "ok": true, "active": "evening" }));
    assert_eq!(active(&session), Some("evening".to_owned()));
    let read = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadProfiles),
    );
    assert_eq!(
        (&read["active"], &read["manual"], &read["reason"]),
        (&json!("evening"), &json!("evening"), &json!("Manual"))
    );
    session.handle(Input::Tick).result.expect("tick");
    assert_eq!(active(&session), Some("evening".to_owned()));

    let cleared = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::UseProfile(None)),
    );
    assert_eq!(cleared, json!({ "ok": true, "active": null }));
    assert_eq!(active(&session), None);
    assert_eq!(
        ask(
            &mut session,
            Request::Local(tessera_control::LocalRequest::ReadProfiles)
        )["manual"],
        json!(null)
    );
}

#[rstest]
#[case::invalid(
    "Travel",
    "error-profile-invalid: character 'T'",
    "error-profile-invalid"
)]
#[case::empty("", "error-profile-invalid: empty", "error-profile-invalid")]
#[case::missing("office", "error-profile-not-found: office", "error-profile-not-found")]
fn a_missing_or_invalid_name_is_refused_and_changes_nothing(
    #[case] name: &str,
    #[case] error: &str,
    #[case] error_id: &str,
) {
    let (_dir, mut session) = noon_session();
    let refused = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::UseProfile(Some(
            name.to_owned(),
        ))),
    );
    assert_eq!(
        refused,
        json!({ "ok": false, "error": error, "error_id": error_id })
    );
    assert_eq!(active(&session), None);
    assert_eq!(
        ask(
            &mut session,
            Request::Local(tessera_control::LocalRequest::ReadProfiles)
        )["manual"],
        json!(null)
    );
    assert!(session.drain_feedback().is_empty(), "nothing is announced");
}
