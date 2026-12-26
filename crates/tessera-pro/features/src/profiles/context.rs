// SPDX-License-Identifier: Elastic-2.0
//! The context facts the operating system answers for profile conditions: the
//! local wall time from the time zone database, and the primary network
//! connection from the platform's network service.

use std::time::Duration;

use jiff::ZonedDateTime;
use jiff::civil::Weekday as CivilWeekday;
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, NetworkSource, WallClock, Weekday};

#[cfg(target_os = "linux")]
mod network_manager;
#[cfg(target_os = "macos")]
mod system_configuration;

#[cfg(target_os = "linux")]
pub use network_manager::NetworkManagerSource;
#[cfg(target_os = "macos")]
pub use system_configuration::SystemConfigurationSource;

/// The local time of the system time zone, read again on every call so a
/// time zone or clock change shows on the next evaluation.
pub struct SystemWallClock;

impl WallClock for SystemWallClock {
    fn now_local(&self) -> Fact<LocalTime> {
        Fact::Known(local_time(&ZonedDateTime::now()))
    }
}

/// The weekday and minute of the day of `now` in its own time zone.
pub fn local_time(now: &ZonedDateTime) -> LocalTime {
    let day = match now.weekday() {
        CivilWeekday::Monday => Weekday::Mon,
        CivilWeekday::Tuesday => Weekday::Tue,
        CivilWeekday::Wednesday => Weekday::Wed,
        CivilWeekday::Thursday => Weekday::Thu,
        CivilWeekday::Friday => Weekday::Fri,
        CivilWeekday::Saturday => Weekday::Sat,
        CivilWeekday::Sunday => Weekday::Sun,
    };
    let hour = u8::try_from(now.hour()).unwrap_or_default();
    let minute = u8::try_from(now.minute()).unwrap_or_default();
    LocalTime {
        day,
        minute: LocalMinute::from_hm(hour, minute)
            .expect("a civil time has an hour below 24 and a minute below 60"),
    }
}

/// How long to sleep from `now` so the wake lands at the start of the minute
/// `minutes` whole minutes ahead, where a `time` condition changes value.
pub fn wake_delay(now: &ZonedDateTime, minutes: u32) -> Duration {
    let into_minute = Duration::from_secs(u64::try_from(now.second()).unwrap_or_default())
        + Duration::from_nanos(u64::try_from(now.subsec_nanosecond()).unwrap_or_default());
    (Duration::from_secs(60) * minutes).saturating_sub(into_minute)
}

/// The network source of this platform, calling `on_change` from its own
/// thread whenever the primary connection changes; `None` where the platform
/// has no supported source, so `network` conditions read `Unsupported`.
pub fn network_source(
    on_change: impl Fn() + Send + 'static,
) -> Option<Box<dyn NetworkSource + Send + Sync>> {
    #[cfg(target_os = "linux")]
    {
        Some(Box::new(NetworkManagerSource::start(
            zbus::connection::Builder::system(),
            on_change,
        )))
    }
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(SystemConfigurationSource::start(on_change)))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        drop(on_change);
        None
    }
}
