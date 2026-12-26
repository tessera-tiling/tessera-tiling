// SPDX-License-Identifier: GPL-3.0-or-later
//! Context profiles follow only with Pro: without it the base configuration is
//! in effect and an explicit choice is refused; losing Pro leaves the profile
//! once, regaining it resumes the selection, and neither writes the file.

use std::sync::Arc;
use std::time::Instant;

use rstest::rstest;
use serde_json::Value;
use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::{App, Input};
use tessera_app_test_support::harness::session::session_with_config;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_control::{CONFIRM_DEADLINE, Request, Response};

use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_i18n::ids;
use tessera_ui::hud::HudNotice;
use tokio::sync::oneshot;

const EVENING: &str = "\
window-margin-size: 4
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
";

fn pro() -> tessera_app::LicenseState {
    tessera_app::uniform_state(tessera_app::FeatureGate::Available)
}

fn free() -> tessera_app::LicenseState {
    tessera_app::uniform_state(tessera_app::FeatureGate::Locked)
}

/// A session on [`EVENING`] with `access`, at Monday 19:00, after one tick.
fn evening_session(access: tessera_app::LicenseState) -> (tempfile::TempDir, App) {
    let (dir, mut session) = session_with_config(EVENING);
    session.with_feature_access(access);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(19, 0).unwrap(),
    }));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
    session.handle(Input::Tick).result.expect("tick");
    session.drain_feedback();
    (dir, session)
}

fn active(session: &App) -> Option<String> {
    session
        .active_profile()
        .map(|name| name.as_str().to_owned())
}

fn file(dir: &tempfile::TempDir) -> Vec<u8> {
    std::fs::read(dir.path().join("tessera.yml")).expect("configuration file")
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

#[rstest]
#[case::free(free())]
#[case::unknown_platform(tessera_app::uniform_state(tessera_app::FeatureGate::Unsupported))]
fn without_pro_a_matching_profile_stays_inactive(#[case] access: tessera_app::LicenseState) {
    let (_dir, mut session) = evening_session(access);
    assert_eq!(active(&session), None);
    assert_eq!(session.config().window_margin_size, 4);

    let handled = session.handle(Input::Tick);
    handled.result.expect("tick");
    assert_eq!(active(&session), None);
    assert_eq!(handled.feedback, Vec::new());
}

#[rstest]
#[case::free(free(), ids::ERROR_PRO_REQUIRED.as_str())]
#[case::unknown_platform(
    tessera_app::uniform_state(tessera_app::FeatureGate::Unsupported),
    ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE.as_str()
)]
fn an_explicit_choice_without_pro_is_refused(
    #[case] access: tessera_app::LicenseState,
    #[case] error_id: &str,
) {
    let (_dir, mut session) = evening_session(access);
    for name in [Some("evening".to_owned()), None] {
        let answer = ask(
            &mut session,
            Request::Local(tessera_control::LocalRequest::UseProfile(name)),
        );
        assert_eq!(answer["ok"], Value::Bool(false));
        assert_eq!(answer["error_id"], Value::from(error_id));
        assert_eq!(active(&session), None);
    }
}

#[test]
fn losing_pro_applies_the_base_configuration_once_without_writing_the_file() {
    let (dir, mut session) = evening_session(pro());
    assert_eq!(active(&session), Some("evening".to_owned()));
    assert_eq!(session.config().window_margin_size, 12);
    let before = file(&dir);

    session.with_feature_access(free());

    assert_eq!(active(&session), None);
    assert_eq!(session.config().window_margin_size, 4);
    let expected = HudNotice::told(
        tessera_ui::toolkit::component::Level::Warning,
        session.localizer().text(tessera_i18n::ids::UI_PRO_ENDED),
    );
    assert_eq!(session.drain_feedback(), vec![expected]);
    let handled = session.handle(Input::Tick);
    handled.result.expect("tick");
    assert_eq!(handled.feedback, Vec::new());
    assert_eq!(file(&dir), before);
}

#[test]
fn regaining_pro_resumes_the_selection_without_writing_the_file() {
    let (dir, mut session) = evening_session(free());
    let before = file(&dir);

    session.with_feature_access(pro());

    assert_eq!(active(&session), Some("evening".to_owned()));
    assert_eq!(session.config().window_margin_size, 12);
    assert_eq!(file(&dir), before);
}

#[test]
fn a_choice_kept_while_pro_is_away_is_unused_until_it_returns() {
    let (_dir, mut session) = evening_session(pro());
    let answer = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::UseProfile(Some(
            "evening".to_owned(),
        ))),
    );
    assert_eq!(answer["ok"], Value::Bool(true));

    session.with_feature_access(free());
    let report = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadProfiles),
    );
    assert_eq!(report["active"], Value::Null);
    assert_eq!(report["access"], Value::from("locked"));

    session.with_feature_access(pro());
    let report = ask(
        &mut session,
        Request::Local(tessera_control::LocalRequest::ReadProfiles),
    );
    assert_eq!(report["active"], Value::from("evening"));
    assert_eq!(report["manual"], Value::from("evening"));
    assert_eq!(report["access"], Value::from("available"));
}
