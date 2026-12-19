// SPDX-License-Identifier: GPL-3.0-or-later
//! The context-profile follower behind its port: the core build has none, so
//! the base configuration stays in force even with Pro and a chosen profile.

use std::sync::Arc;

use tessera_app::runtime::wakeup::WakeUnavailable;
use tessera_app::wiring::Input;
use tessera_app::{ContextProfilePort, Extensions, NoContextProfiles};
use tessera_app_test_support::harness::pro;
use tessera_app_test_support::harness::session::session_with_config;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, ProfileName, Weekday};

const EVENING: &str = "\
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
";

fn monday(hour: u8) -> Fact<LocalTime> {
    Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(hour, 0).unwrap(),
    })
}

fn active(port: Box<dyn ContextProfilePort>) -> Option<String> {
    let (_dir, mut session) = session_with_config(EVENING);
    session.install_context_profiles(port);
    session.with_feature_access(pro());
    session.handle(Input::Tick).result.expect("tick");
    session
        .active_profile()
        .map(|name| name.as_str().to_owned())
}

#[test]
fn the_core_build_follows_no_profile() {
    let mut port = Extensions::none().context_profiles(Err(WakeUnavailable::Missing));
    port.choose(Some(ProfileName::parse("evening").unwrap()));
    assert_eq!(port.manual(), None);
    assert_eq!(port.next_check(), None);
    assert_eq!(port.explanation(), None);
    assert_eq!(active(port), None);
}

#[test]
fn an_installed_follower_switches_the_session_and_the_null_one_does_not() {
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(19));
    assert_eq!(
        active(Box::new(FakeContextProfiles::new(clock))),
        Some("evening".to_owned())
    );
    assert_eq!(active(Box::new(NoContextProfiles)), None);
}
