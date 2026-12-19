// SPDX-License-Identifier: GPL-3.0-or-later
//! The provider's place in a registry. No Qt starts: the checks only read the probe.

use tessera_ui::provider::priority;
use tessera_ui::{
    ApplicationHandle, Platform, UiProbe, UiProviderFactory, UiProviderId, UiRegistry,
    UiSessionFacts, UiUnavailableReason,
};
use tessera_ui_qt::QtProvider;

/// A provider of another toolkit: always available on Linux, at the priority the core names
/// for it.
struct Fake {
    id: UiProviderId,
    priority: u8,
}

impl UiProviderFactory for Fake {
    fn id(&self) -> UiProviderId {
        self.id
    }
    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Linux]
    }
    fn priority(&self) -> u8 {
        self.priority
    }
    fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
        UiProbe::Available
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        // Selection is checked through `preview`, which opens nothing.
        Err(UiUnavailableReason::NoDisplay)
    }
}

static GTK: Fake = Fake {
    id: UiProviderId::GTK,
    priority: priority::GTK,
};

static ADWAITA: Fake = Fake {
    id: UiProviderId::ADWAITA,
    priority: priority::ADWAITA,
};

static QT: QtProvider = QtProvider;

fn chosen(desktop: &'static str, forced: Option<&str>) -> UiProviderId {
    let registry = UiRegistry::new()
        .register(&GTK)
        .register(&ADWAITA)
        .register(&QT);
    let facts = UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some(desktop))
        .with_display(Some(":97"));
    registry
        .preview(&facts.with_forced(forced))
        .expect("a provider serves")
        .id
}

crate::support::qt_tests! {
    fn qt_is_preferred_on_plasma_and_gtk_family_elsewhere() {
        assert_eq!(chosen("KDE", None), UiProviderId::QT);
        assert_eq!(chosen("LXQt", None), UiProviderId::QT);
        assert_eq!(chosen("GNOME", None), UiProviderId::ADWAITA);
        assert_eq!(chosen("XFCE", None), UiProviderId::ADWAITA);
    }

    /// The probe does not rank desktops: ranking another desktop's toolkit is the registry's job.
    fn the_qt_probe_stays_available_off_a_qt_desktop() {
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("GNOME"))
            .with_display(Some(":97"));
        assert_eq!(QT.probe(&facts), UiProbe::Available);
    }
}
