// SPDX-License-Identifier: GPL-3.0-or-later
//! Desktop-aware selection among providers of the same platform.
//!
//! Neutral: no toolkit and no display. The fakes use the priorities and desktop rule of the
//! real providers; the priority constants come from the provider contract. The tests prove what
//! the session's `XDG_CURRENT_DESKTOP` decides.

use tessera_ui::provider::priority::{ADWAITA as ADWAITA_PRIORITY, GTK as GTK_PRIORITY};
use tessera_ui::provider::{is_qt_desktop, is_xfce_desktop};
use tessera_ui::{DesktopToolkit as Family, Platform, UiProviderId, UiRegistry, UiSessionFacts};

mod common;
use common::fake_provider::{DesktopToolkit, FakeProvider, FamilyProvider, take_log};

const LINUX: &[Platform] = &[Platform::Linux];

static ADWAITA: DesktopToolkit = DesktopToolkit {
    id: "adwaita",
    priority: ADWAITA_PRIORITY,
};

static GTK: FamilyProvider = FamilyProvider {
    inner: FakeProvider {
        id: "gtk",
        priority: GTK_PRIORITY,
        platforms: LINUX,
        probe: Ok(()),
        open: Ok(()),
    },
    family: Family::Gtk,
};

fn facts(desktop: &str) -> UiSessionFacts<'_> {
    UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some(desktop))
        .with_session_type(Some("x11"))
        .with_display(Some(":97"))
}

fn both() -> UiRegistry {
    UiRegistry::new().register(&GTK).register(&ADWAITA)
}

/// The desktop decides between the two GTK-family looks: libadwaita wins by priority
/// wherever it is the desktop's toolkit, and plain GTK wins on XFCE.
#[test]
fn the_desktop_decides_which_gtk_family_provider_serves() {
    for desktop in ["GNOME", "ubuntu:GNOME", "KDE", "", "LXQt"] {
        let chosen = both().preview(&facts(desktop)).expect("a provider serves");
        assert_eq!(
            chosen.id,
            UiProviderId::ADWAITA,
            "{desktop:?}: libadwaita is the higher priority and the desktop does not refuse it"
        );
        assert_eq!(
            chosen.fallback, None,
            "{desktop:?}: nothing was passed over"
        );
    }

    for desktop in ["XFCE", " xfce ", "ubuntu:XFCE"] {
        let chosen = both().preview(&facts(desktop)).expect("plain GTK serves");
        assert_eq!(
            chosen.id,
            UiProviderId::GTK,
            "{desktop:?}: on XFCE plain GTK follows the desktop's GTK theme"
        );
        assert_eq!(
            chosen.fallback, None,
            "{desktop:?}: nothing was passed over"
        );
    }
}

/// A provider the desktop does not want is never opened to learn so. The libadwaita stand-in
/// here fails to open, so a selection that opened it on XFCE would record its reason.
#[test]
fn the_provider_of_another_desktop_is_passed_over_before_it_opens() {
    take_log();

    let selection = both().select(&facts("XFCE")).expect("plain GTK opens");

    assert_eq!(selection.id, UiProviderId::GTK);
    assert_eq!(
        selection.fallback, None,
        "the provider of another desktop was never opened: {:?}",
        selection.fallback
    );
    assert_eq!(
        take_log(),
        ["probe gtk", "open gtk"],
        "plain GTK is the only provider the selection probed and opened"
    );
}

/// Providers are independent packages, so none is the default one: where libadwaita is the
/// only provider installed it serves XFCE too, rather than leaving the session with no window.
#[test]
fn the_only_provider_installed_serves_the_desktop_it_refuses() {
    let alone = UiRegistry::new().register(&ADWAITA);

    let chosen = alone
        .preview(&facts("XFCE"))
        .expect("the last resort serves");

    assert_eq!(chosen.id, UiProviderId::ADWAITA);
    assert_eq!(
        chosen.fallback, None,
        "the only provider is no hand-over: {:?}",
        chosen.fallback
    );
}

/// `TESSERA_UI=adwaita` and `ui-style: adwaita` reach the probe as `forced`, and the probe
/// honors the request on XFCE: a person who asks for libadwaita there gets it.
#[test]
fn a_request_by_name_outranks_the_desktop() {
    let chosen = both()
        .preview(&facts("XFCE").with_forced(Some("adwaita")))
        .expect("the requested provider serves");

    assert_eq!(chosen.id, UiProviderId::ADWAITA);
    assert_eq!(
        chosen.fallback, None,
        "the request was honored: {:?}",
        chosen.fallback
    );

    // Blanks and case come from the environment and the configuration file as the user wrote
    // them; the registry trims the value before the probe reads it.
    for requested in [" adwaita ", "ADWAITA"] {
        assert_eq!(
            both()
                .preview(&facts("XFCE").with_forced(Some(requested)))
                .expect("the requested provider serves")
                .id,
            UiProviderId::ADWAITA,
            "{requested:?}"
        );
    }
}

/// `TESSERA_UI=gtk` keeps plain GTK where libadwaita would otherwise win, and the choice is
/// recorded as honored.
#[test]
fn a_request_for_plain_gtk_is_honored_on_a_libadwaita_desktop() {
    let chosen = both()
        .preview(&facts("GNOME").with_forced(Some("gtk")))
        .expect("plain GTK serves");

    assert_eq!(chosen.id, UiProviderId::GTK);
    assert_eq!(chosen.fallback, None, "{:?}", chosen.fallback);
}

/// The two desktop predicates read the same colon-separated list and answer about different
/// desktops: no name is both a Qt desktop and XFCE, and each ignores case and blanks.
#[test]
fn the_desktop_predicates_name_disjoint_desktops() {
    for xdg in ["XFCE", " xfce ", "ubuntu:XFCE", "XFCE:GNOME"] {
        assert!(is_xfce_desktop(xdg), "{xdg:?}");
        assert!(!is_qt_desktop(xdg), "{xdg:?}: XFCE's own toolkit is GTK");
    }
    for xdg in ["KDE", " lxqt ", "ubuntu:KDE"] {
        assert!(is_qt_desktop(xdg), "{xdg:?}");
        assert!(!is_xfce_desktop(xdg), "{xdg:?}");
    }
    for xdg in ["GNOME", "XFCE4", "KDE-Plasma", ""] {
        assert!(!is_xfce_desktop(xdg), "{xdg:?}");
        assert!(!is_qt_desktop(xdg), "{xdg:?}");
    }
}
