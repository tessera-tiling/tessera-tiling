// SPDX-License-Identifier: Elastic-2.0
use std::time::Duration;

use jiff::ZonedDateTime;
use tessera_app_test_support::{FakeNetworkSource, assert_eq};
use tessera_core::profiles::{
    Condition, ContextFacts, Fact, LocalMinute, LocalTime, NetworkCondition, NetworkFacts,
    NetworkSource, UnknownReason, WallClock, Weekday,
};
use tessera_pro::profiles::{SystemWallClock, local_time, wake_delay};

fn zoned(text: &str) -> ZonedDateTime {
    text.parse().unwrap()
}

#[test]
fn local_time_reads_the_weekday_and_minute_of_the_zone() {
    assert_eq!(
        local_time(&zoned("2026-12-14T18:05:42-03:00[America/Sao_Paulo]")),
        LocalTime {
            day: Weekday::Mon,
            minute: LocalMinute::from_hm(18, 5).unwrap(),
        }
    );
    assert_eq!(
        local_time(&zoned("2026-12-13T23:59:59+00:00[UTC]")).day,
        Weekday::Sun
    );
}

#[test]
fn the_same_instant_in_another_zone_is_another_local_time() {
    let utc = zoned("2026-12-14T01:30:00+00:00[UTC]");
    let sao_paulo = utc.in_tz("America/Sao_Paulo").unwrap();
    assert_eq!(
        local_time(&sao_paulo),
        LocalTime {
            day: Weekday::Sun,
            minute: LocalMinute::from_hm(22, 30).unwrap(),
        }
    );
}

#[test]
fn the_wake_delay_ends_at_the_start_of_the_boundary_minute() {
    let now = zoned("2026-12-14T10:15:20.5+00:00[UTC]");
    assert_eq!(wake_delay(&now, 1), Duration::from_millis(39_500));
    assert_eq!(wake_delay(&now, 3), Duration::from_millis(159_500));
    let on_the_minute = zoned("2026-12-14T10:15:00+00:00[UTC]");
    assert_eq!(wake_delay(&on_the_minute, 2), Duration::from_secs(120));
}

#[test]
fn the_system_wall_clock_knows_the_local_time() {
    assert!(matches!(SystemWallClock.now_local(), Fact::Known(_)));
}

fn network(facts: Fact<NetworkFacts>) -> ContextFacts {
    ContextFacts {
        outputs: Fact::Unknown(UnknownReason::NotYetObserved),
        local_time: Fact::Unknown(UnknownReason::NotYetObserved),
        focused_app: Fact::Unknown(UnknownReason::NotYetObserved),
        network: facts,
    }
}

/// What `network: { ssid: "Office*" }` and `network: { interface: "wl*" }`
/// answer for each shape a source reports.
fn answers(source: &dyn NetworkSource) -> (bool, bool) {
    let facts = network(source.current());
    (
        Condition::Network(NetworkCondition::Ssid("Office*".into())).holds(&facts),
        Condition::Network(NetworkCondition::Interface("wl*".into())).holds(&facts),
    )
}

#[test]
fn each_source_shape_answers_network_conditions() {
    let source = FakeNetworkSource::default();
    assert_eq!(answers(&source), (false, false));

    // NetworkManager on a wireless connection.
    source.set(Fact::Known(NetworkFacts {
        interface: Some("wlp2s0".into()),
        ssid: Fact::Known(Some("Office-5G".into())),
    }));
    assert_eq!(answers(&source), (true, true));

    // NetworkManager on a wired connection: no SSID, known.
    source.set(Fact::Known(NetworkFacts {
        interface: Some("enp3s0".into()),
        ssid: Fact::Known(None),
    }));
    assert_eq!(answers(&source), (false, false));

    // macOS: the interface without Location authorization for the SSID.
    source.set(Fact::Known(NetworkFacts {
        interface: Some("wlan0".into()),
        ssid: Fact::Unknown(UnknownReason::PermissionMissing),
    }));
    assert_eq!(answers(&source), (false, true));

    // NetworkManager absent.
    source.set(Fact::Unknown(UnknownReason::ServiceAbsent));
    assert_eq!(answers(&source), (false, false));
}

#[cfg(target_os = "linux")]
#[test]
fn network_manager_without_a_bus_is_service_absent() {
    use std::sync::mpsc;
    use tessera_pro::profiles::NetworkManagerSource;

    let (changed, notified) = mpsc::channel();
    let bus = zbus::connection::Builder::address("unix:path=/nonexistent/tessera-test-bus");
    let source = NetworkManagerSource::start(bus, move || {
        let _ = changed.send(());
    });
    notified.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        source.current(),
        Fact::Unknown(UnknownReason::ServiceAbsent)
    );
}

#[cfg(target_os = "macos")]
#[test]
fn system_configuration_knows_the_interface_but_not_the_ssid() {
    use tessera_pro::profiles::SystemConfigurationSource;

    let source = SystemConfigurationSource::start(|| {});
    match source.current() {
        Fact::Known(NetworkFacts {
            interface: Some(_),
            ssid,
        }) => assert_eq!(ssid, Fact::Unknown(UnknownReason::PermissionMissing)),
        Fact::Known(offline) => assert_eq!(offline.ssid, Fact::Known(None)),
        Fact::Unknown(reason) => panic!("primary connection unknown: {reason:?}"),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn linux_and_macos_have_a_network_source() {
    assert!(tessera_pro::profiles::network_source(|| {}).is_some());
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[test]
fn other_platforms_have_no_network_source() {
    assert!(tessera_pro::profiles::network_source(|| {}).is_none());
}
