// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt provider's entry in the registry: the toolkit of the KDE Plasma and LXQt desktops.

use std::rc::Rc;

use tessera_ui::{
    ApplicationHandle, DesktopToolkit, Platform, UiProbe, UiProviderFactory, UiProviderId,
    UiSessionFacts, UiUnavailableReason, provider::priority,
};
use tessera_ui_platform_freedesktop::contracts::{
    FreedesktopApplicationCatalog, FreedesktopFatalAlert,
};

use crate::runtime::QtRuntime;

/// The QPA platform plugins Qt ships. An unknown `QT_QPA_PLATFORM` makes Qt call `qFatal`
/// (SIGABRT) at construction, which no code can recover from, so it is refused before Qt starts.
const QPA_PLATFORMS: &[&str] = &[
    "xcb",
    "wayland",
    "wayland-egl",
    "offscreen",
    "minimal",
    "minimalegl",
    "eglfs",
    "linuxfb",
    "vnc",
    "vkkhrdisplay",
];

/// Whether `QT_QPA_PLATFORM` (`name:option`, fallbacks split by `;`) names a platform Qt ships.
fn qpa_usable(requested: Option<&str>) -> bool {
    requested.is_none_or(|list| {
        list.split(';').any(|entry| {
            let name = entry.split(':').next().unwrap_or_default();
            QPA_PLATFORMS.contains(&name)
        })
    })
}

/// What stops Qt on any desktop: a platform other than Linux, a session without display, or a
/// QPA platform Qt cannot load (`facts.qt_platform`, the value of `QT_QPA_PLATFORM`).
fn session_refusal(facts: &UiSessionFacts<'_>) -> Option<UiUnavailableReason> {
    if facts.os != Platform::Linux {
        return Some(UiUnavailableReason::NotCompiled);
    }
    if facts.display.is_none_or(str::is_empty) {
        return Some(UiUnavailableReason::NoDisplay);
    }
    if !qpa_usable(facts.qt_platform) {
        return Some(UiUnavailableReason::NoDisplay);
    }
    None
}

/// The probe, over `qt_platform` (the value of `QT_QPA_PLATFORM`); desktop ranking belongs to
/// the registry.
fn probe_with(facts: &UiSessionFacts<'_>) -> UiProbe {
    match session_refusal(facts) {
        None => UiProbe::Available,
        Some(reason) => UiProbe::Unavailable { reason },
    }
}

/// Qt 6 with Kirigami.
///
/// Pattern: Strategy (one provider of the registry), Abstract Factory and Factory Method
/// through [`UiProviderFactory`], §4.
#[derive(Clone, Copy, Debug, Default)]
pub struct QtProvider;

impl UiProviderFactory for QtProvider {
    fn id(&self) -> UiProviderId {
        UiProviderId::QT
    }

    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Linux]
    }

    fn priority(&self) -> u8 {
        priority::QT
    }
    fn preferred_desktop_toolkit(&self) -> Option<DesktopToolkit> {
        Some(DesktopToolkit::Qt)
    }

    /// A display, then a Qt desktop (or the request by name (env or configured ui-style)). Starts no Qt.
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        probe_with(facts)
    }

    /// Opens Qt on any desktop with a display: the probe only ranks Qt below the desktop's own
    /// toolkit, and the registry opens a provider the probe passed over when it is the only one
    /// installed (providers are independent packages).
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        match session_refusal(facts) {
            None => QtRuntime::new(facts.locale, facts.scheme).map(|rt| {
                ApplicationHandle::from_runtime_with_clipboard(rt)
                    .with_catalog(Rc::new(FreedesktopApplicationCatalog))
                    .with_fatal_alert(Rc::new(FreedesktopFatalAlert))
            }),
            Some(reason) => Err(reason),
        }
    }

    /// `Qt 6.8.1`: the library's run-time version (`qVersion()`).
    fn toolkit(&self) -> Option<String> {
        crate::platform::shim::runtime_version().map(|version| format!("Qt {version}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(
        desktop: Option<&'static str>,
        display: Option<&'static str>,
    ) -> UiSessionFacts<'static> {
        UiSessionFacts::new(Platform::Linux)
            .with_desktop(desktop)
            .with_display(display)
    }

    /// The Interface row of About names Qt with the version of the library in use.
    #[test]
    fn the_qt_provider_names_the_runtime_version() {
        let toolkit = QtProvider.toolkit().expect("Qt names its version");
        let version = toolkit
            .strip_prefix("Qt 6.")
            .unwrap_or_else(|| panic!("{toolkit}"));
        assert!(
            version.split('.').all(|part| part.parse::<u32>().is_ok()),
            "{toolkit}"
        );
    }

    #[test]
    fn only_the_platform_and_the_display_stop_qt_from_opening() {
        assert_eq!(session_refusal(&facts(Some("GNOME"), Some(":0"))), None);
        assert_eq!(session_refusal(&facts(Some("KDE"), Some(":0"))), None);
        assert_eq!(
            session_refusal(&facts(Some("GNOME"), None)),
            Some(UiUnavailableReason::NoDisplay)
        );
        assert_eq!(
            session_refusal(&UiSessionFacts::new(Platform::MacOs).with_display(Some(":0"))),
            Some(UiUnavailableReason::NotCompiled)
        );
    }

    /// A `QT_QPA_PLATFORM` Qt cannot load is refused here: past this point Qt would abort.
    #[test]
    fn an_unknown_qpa_platform_is_refused_before_qt_starts() {
        let session = facts(Some("KDE"), Some(":0"));
        assert_eq!(
            session_refusal(&session.with_qt_platform(Some("nonexistent"))),
            Some(UiUnavailableReason::NoDisplay)
        );
        assert_eq!(
            session_refusal(&session.with_qt_platform(Some("xcb:tray=1"))),
            None
        );
        assert_eq!(
            session_refusal(&session.with_qt_platform(Some("nonexistent;offscreen"))),
            None
        );
        assert_eq!(session_refusal(&session), None);
        assert_eq!(
            probe_with(&session.with_qt_platform(Some("nonexistent"))),
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NoDisplay
            }
        );
    }

    /// The probe does not rank desktops: another desktop's toolkit is the registry's concern,
    /// and Qt stays available there (and when asked for by name).
    #[test]
    fn another_desktop_does_not_stop_the_probe() {
        let other = facts(Some("GNOME"), Some(":0"));
        assert_eq!(probe_with(&other), UiProbe::Available);
        assert_eq!(
            probe_with(&other.with_forced(Some(" QT "))),
            UiProbe::Available
        );
        assert_eq!(
            probe_with(&facts(Some("KDE"), Some(":0"))),
            UiProbe::Available
        );
    }

    #[test]
    fn without_a_display_or_off_linux_the_provider_says_why() {
        assert_eq!(
            probe_with(&facts(Some("KDE"), None)),
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NoDisplay
            }
        );
        assert_eq!(
            probe_with(&facts(Some("KDE"), Some(""))),
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NoDisplay
            }
        );
        let mac = UiSessionFacts::new(Platform::MacOs).with_display(Some(":0"));
        assert_eq!(
            probe_with(&mac),
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NotCompiled
            }
        );
    }
}
