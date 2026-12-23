// SPDX-License-Identifier: GPL-3.0-or-later
//! A provider of another desktop's toolkit: the last resort when nothing that matches the
//! desktop opens, and never a provider that is not installed.

use tessera_ui::provider::UiUnavailableReason;
use tessera_ui::{
    ApplicationHandle, DesktopToolkit, Platform, UiError, UiProbe, UiProviderFactory, UiProviderId,
    UiRegistry, UiSessionFacts,
};

use crate::common::fake_provider::{FakeProvider, FamilyProvider, take_log};
use crate::ui_provider_registry::{LINUX, MISSING, PLAIN, facts};

/// A provider of another desktop's toolkit (the Qt provider off Plasma): its probe refuses
/// the session, but it can open when nothing else is installed.
static OTHER_DESKTOP: FakeProvider = FakeProvider {
    id: "other-desktop",
    priority: 120,
    platforms: LINUX,
    probe: Err(|| UiUnavailableReason::NotTheDesktopToolkit {
        desktop: String::new(),
    }),
    open: Ok(()),
};
static OTHER_DESKTOP_BROKEN: FakeProvider = FakeProvider {
    id: "other-desktop-broken",
    priority: 120,
    platforms: LINUX,
    probe: Err(|| UiUnavailableReason::NotTheDesktopToolkit {
        desktop: String::new(),
    }),
    open: Err(|| UiUnavailableReason::NoDisplay),
};

/// Providers are independent packages, so no provider is the default one. A provider
/// that does not match the desktop still serves when it is the only one installed.
#[test]
fn a_provider_of_another_desktop_serves_when_it_is_the_only_one_installed() {
    take_log();
    let registry = UiRegistry::new().register(&OTHER_DESKTOP);

    let selection = registry.select(&facts()).expect("the only provider opens");

    assert_eq!(selection.id, UiProviderId::new("other-desktop"));
    assert!(selection.fallback.is_none(), "{:?}", selection.fallback);
    assert_eq!(take_log(), ["probe other-desktop", "open other-desktop"]);
    assert_eq!(
        registry.preview(&facts()).expect("previews").id,
        UiProviderId::new("other-desktop")
    );
}

#[test]
fn a_provider_of_another_desktop_never_beats_one_that_matches() {
    take_log();
    let registry = UiRegistry::new().register(&OTHER_DESKTOP).register(&PLAIN);

    let selection = registry.select(&facts()).expect("plain opens");

    assert_eq!(selection.id, UiProviderId::new("plain"));
    assert!(selection.fallback.is_none(), "{:?}", selection.fallback);
    assert_eq!(
        take_log(),
        ["probe other-desktop", "probe plain", "open plain"],
        "the provider of another desktop is not opened while a matching one serves"
    );
}

#[test]
fn a_provider_of_another_desktop_is_the_last_resort_after_the_matching_ones_fail() {
    take_log();
    let registry = UiRegistry::new()
        .register(&MISSING)
        .register(&OTHER_DESKTOP);

    let selection = registry.select(&facts()).expect("the last resort opens");

    assert_eq!(selection.id, UiProviderId::new("other-desktop"));
    assert_eq!(
        selection
            .fallback
            .expect("the hand-over is recorded")
            .reasons,
        [(
            UiProviderId::new("missing"),
            UiUnavailableReason::NotCompiled
        )]
    );
    assert_eq!(
        take_log(),
        ["probe other-desktop", "probe missing", "open other-desktop"]
    );
}

/// A forced provider that opens only as the last resort is the one the user asked for.
#[test]
fn a_forced_provider_opening_as_the_last_resort_is_reported_honored() {
    take_log();
    let registry = UiRegistry::new().register(&OTHER_DESKTOP);

    let selection = registry
        .select(&facts().with_forced(Some("other-desktop")))
        .expect("the forced last resort opens");

    assert_eq!(selection.id, UiProviderId::new("other-desktop"));
    assert!(selection.fallback.is_none(), "{:?}", selection.fallback);
    take_log();
}

#[test]
fn a_last_resort_that_cannot_open_is_reported_with_its_own_reason() {
    take_log();
    let registry = UiRegistry::new().register(&OTHER_DESKTOP_BROKEN);

    let error = registry.select(&facts()).expect_err("nothing opens");

    assert_eq!(
        error,
        UiError::NoAvailableProvider {
            reasons: vec![(
                UiProviderId::new("other-desktop-broken"),
                UiUnavailableReason::NoDisplay
            )]
        }
    );
}

/// The stand-in of a plugin that is not installed refuses the desktop like the real one, but
/// it is no last resort: previewing and selecting report no provider instead of choosing it.
struct NotInstalled;

impl UiProviderFactory for NotInstalled {
    fn id(&self) -> UiProviderId {
        UiProviderId::new("absent-plugin")
    }
    fn platforms(&self) -> &'static [Platform] {
        LINUX
    }
    fn priority(&self) -> u8 {
        120
    }
    fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
        UiProbe::Unavailable {
            reason: UiUnavailableReason::NotTheDesktopToolkit {
                desktop: "XFCE".to_owned(),
            },
        }
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        panic!("a provider that is not installed is never opened");
    }
    fn installed(&self) -> bool {
        false
    }
}

static ABSENT_PLUGIN: NotInstalled = NotInstalled;

#[test]
fn a_provider_that_is_not_installed_is_never_the_last_resort() {
    let registry = UiRegistry::new().register(&ABSENT_PLUGIN);
    let expected = UiError::NoAvailableProvider {
        reasons: vec![(
            UiProviderId::new("absent-plugin"),
            UiUnavailableReason::NotTheDesktopToolkit {
                desktop: "XFCE".to_owned(),
            },
        )],
    };
    assert_eq!(registry.preview(&facts()).err(), Some(expected.clone()));
    assert_eq!(registry.select(&facts()).err(), Some(expected));
}

/// A provider of another desktop (libadwaita on XFCE) that cannot serve the session either:
/// the desktop turned it away before its probe, so it is probed before it is the last resort.
static OTHER_DESKTOP_HEADLESS: FamilyProvider = FamilyProvider {
    inner: FakeProvider {
        id: "other-desktop-headless",
        priority: 120,
        platforms: LINUX,
        probe: Err(|| UiUnavailableReason::NoDisplay),
        open: Ok(()),
    },
    family: DesktopToolkit::Adwaita,
};

#[test]
fn a_last_resort_whose_probe_refuses_the_session_is_neither_previewed_nor_opened() {
    take_log();
    let registry = UiRegistry::new().register(&OTHER_DESKTOP_HEADLESS);
    let expected = UiError::NoAvailableProvider {
        reasons: vec![(
            UiProviderId::new("other-desktop-headless"),
            UiUnavailableReason::NoDisplay,
        )],
    };

    assert_eq!(registry.preview(&facts()).err(), Some(expected.clone()));
    assert_eq!(registry.select(&facts()).err(), Some(expected));
    assert_eq!(
        take_log(),
        [
            "probe other-desktop-headless",
            "probe other-desktop-headless"
        ],
        "never opened"
    );
}
