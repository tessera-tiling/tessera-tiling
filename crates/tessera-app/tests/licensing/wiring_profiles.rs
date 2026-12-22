// SPDX-License-Identifier: GPL-3.0-or-later
//! The session follows the context profiles: a switch projects the profile's
//! values once, and the file keeps only the user's own values.

use std::sync::Arc;

use tessera_app::wiring::{App, Input};
use tessera_app_test_support::harness::session::session_with_config;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};

use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_ui::hud::{HudMessage, HudNotice};

use tessera_app_test_support::harness::log_capture;

const EVENING: &str = "\
window-margin-size: 4
window-margins: true
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      layouts: [wide]
      window-margin-size: 12
      window-margins: false
      output-layouts: { DP-9: monocle }
";

fn monday(hour: u8) -> Fact<LocalTime> {
    Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(hour, 0).unwrap(),
    })
}

/// A Pro session on [`EVENING`] whose wall clock the test moves.
fn evening_session() -> (tempfile::TempDir, App, Arc<FakeWallClock>) {
    let (dir, mut session) = session_with_config(EVENING);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    session.with_feature_access(tessera_app::uniform_state(
        tessera_ui::extension::FeatureGate::Available,
    ));
    session.handle(Input::Tick).result.expect("tick");
    session.drain_feedback();
    (dir, session, clock)
}

fn tick(session: &mut App) {
    session.handle(Input::Tick).result.expect("tick");
}

fn active(session: &App) -> Option<String> {
    session
        .active_profile()
        .map(|name| name.as_str().to_owned())
}

#[test]
fn a_switch_tiles_once_and_announces_once() {
    let ((), log) = log_capture::capture_logs("debug", || {
        let (_dir, mut session, clock) = evening_session();
        clock.set(monday(19));
        let handled = session.handle(Input::Tick);
        handled.result.expect("tick");

        assert_eq!(active(&session), Some("evening".to_owned()));
        assert_eq!(session.config().window_margin_size, 12);
        assert_eq!(
            session
                .state()
                .effective(session.state().command_output())
                .layout()
                .key(),
            "wide"
        );
        let expected = HudNotice::new(
            HudMessage::ProfileSwitched(Some("evening")),
            session.localizer(),
        );
        assert_eq!(handled.feedback, vec![expected]);

        // The same facts again change nothing.
        let again = session.handle(Input::Tick);
        again.result.expect("tick");
        assert_eq!(again.feedback, Vec::new());
    });
    let switches = log
        .lines()
        .filter(|line| line.contains("relayout=\"profile-switch\""))
        .count();
    let outputs = log
        .lines()
        .filter(|line| line.contains("relayout=\"profile-switch\""))
        .filter_map(|line| line.split("output=").nth(1))
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    assert!(switches > 0, "no profile-switch relayout in:\n{log}");
    assert_eq!(switches, outputs, "one relayout per output:\n{log}");
}

#[test]
fn leaving_the_profile_restores_the_file_values_and_names_the_default() {
    let (_dir, mut session, clock) = evening_session();
    clock.set(monday(19));
    tick(&mut session);
    session.drain_feedback();

    clock.set(monday(23));
    let handled = session.handle(Input::Tick);
    handled.result.expect("tick");

    assert_eq!(active(&session), None);
    assert_eq!(session.config().window_margin_size, 4);
    assert!(session.config().window_margins);
    assert_eq!(
        session
            .state()
            .effective(session.state().command_output())
            .layout()
            .key(),
        "tall"
    );
    let expected = HudNotice::new(HudMessage::ProfileSwitched(None), session.localizer());
    assert_eq!(handled.feedback, vec![expected]);
}
