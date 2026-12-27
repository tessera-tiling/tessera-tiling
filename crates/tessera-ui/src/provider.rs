// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI provider registry: which toolkit draws the interface of this run.
//!
//! The same shape as the window-manager `BackendRegistry`: factories are handed to the
//! registry by the composition root, either compiled in or taken from a UI plugin
//! library the root loads at run time (`crate::plugin`; the set of provider names stays
//! closed). There is no registration from configuration. Two differences are deliberate:
//!
//! - [`UiProviderId`] is an open newtype, not an enum: this neutral layer
//!   cannot name every provider a build may compile.
//! - Selection **falls back**: a provider that cannot serve hands over to the
//!   next one and its reason is kept ([`UiFallback`]). The toolkit changes how
//!   Tessera looks, never what it tiles, so a missing library is no failure.
//!
//! The only override is one environment variable, read by the composition
//! root alone (`platform.rs` in `tessera-app`) and passed here as `forced`. One provider serves the
//! whole process: there is no switch while it runs.
//!
//! Nothing here touches a toolkit: the module is neutral, so a test drives it
//! with fake providers and no display.

use tessera_i18n::Message;

pub mod availability;
mod design;
mod id;
mod platform;
mod probe;
mod registry;
mod selection;
mod session;

pub use design::Design;
pub use id::UiProviderId;
pub use platform::{
    Desktop, DesktopToolkit, Platform, StyleLabel, UsableAreaCopy, desktop_limits, is_qt_desktop,
    is_xfce_desktop, session_terms,
};
pub use probe::{LocationFault, UiProbe, UiProviderFactory, UiUnavailableReason};
pub use registry::{UiRegistry, priority};
pub use selection::{
    UI_OVERRIDE_VARIABLE, UI_STYLE_KEY, UiChoice, UiError, UiFallback, UiForcedBy, UiSelection,
};
pub use session::UiSessionFacts;
/// A UI look offered for a registered provider.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UiLook {
    /// Stored look name.
    pub name: &'static str,
    /// Catalog message naming the look.
    pub label_id: Message,
    /// Provider that draws this look.
    pub provider: UiProviderId,
}

/// The looks and labels each UI provider offers, in registry order.
pub const UI_LOOKS: [UiLook; 6] = [
    UiLook {
        name: "adwaita",
        label_id: tessera_i18n::ids::UI_UI_STYLE_ADWAITA,
        provider: UiProviderId::ADWAITA,
    },
    UiLook {
        name: "gtk",
        label_id: tessera_i18n::ids::UI_UI_STYLE_GTK,
        provider: UiProviderId::GTK,
    },
    UiLook {
        name: "qt",
        label_id: tessera_i18n::ids::UI_UI_STYLE_QT,
        provider: UiProviderId::QT,
    },
    UiLook {
        name: "appkit",
        label_id: tessera_i18n::ids::UI_UI_STYLE_APPKIT,
        provider: UiProviderId::new("appkit"),
    },
    UiLook {
        name: "winui",
        label_id: tessera_i18n::ids::UI_UI_STYLE_WINUI,
        provider: UiProviderId::new("winui"),
    },
    UiLook {
        name: "iced",
        label_id: tessera_i18n::ids::UI_UI_STYLE_ICED,
        provider: UiProviderId::ICED,
    },
];

#[cfg(test)]
#[test]
fn provider_refusal_precedence_preserves_existing_runtime_policy() {
    use availability::*;

    let low_version = || Ok((1, 4, 99));
    let failure = adwaita_probe(
        || Ok::<_, ()>(()),
        |_| low_version(),
        |_| panic!("below the floor"),
    );
    assert!(matches!(
        failure,
        Err(AdwaitaProbeFailure::TooOld((1, 4, 99)))
    ));

    let load: Result<(), _> = first_loadable([0, 1, 2], |candidate| match candidate {
        0 => Ok(None::<()>),
        1 => Err("first non-missing"),
        _ => Err("later"),
    })
    .map(|_| ());
    assert_eq!(load, Err("first non-missing"));

    assert_eq!(
        winui_runtime(true, false, || true),
        Err(WinUiUnavailable::RuntimeFilesMissing)
    );
    assert!(!winui_shell_available(
        true,
        || panic!("prior failure is first"),
        || true
    ));
}
