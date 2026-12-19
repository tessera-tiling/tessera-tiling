// SPDX-License-Identifier: GPL-3.0-or-later
//! What the widget suites expect of the libadwaita look, read from
//! `TESSERA_EXPECT_LIBADWAITA`, and the look they run with.

use std::os::unix::fs::MetadataExt;

use tessera_ui::ApplicationHandle;
use tessera_ui::provider::{
    DesktopToolkit, Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts,
    UiUnavailableReason,
};
use tessera_ui::trust::ProcessTrust;
use tessera_ui_adwaita::AdwLook;
use tessera_ui_gtk_toolkit::on_display;

/// The registration facts of the plain GTK provider (`tessera-ui-gtk`), which `tessera-ui-adwaita`
/// cannot depend on: selection tests register it next to `AdwProvider` and only preview, so it
/// never opens.
#[derive(Clone, Copy, Debug)]
pub struct PlainGtkStandIn;

impl UiProviderFactory for PlainGtkStandIn {
    fn id(&self) -> UiProviderId {
        UiProviderId::GTK
    }
    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Linux]
    }
    fn priority(&self) -> u8 {
        tessera_ui::provider::priority::GTK
    }
    fn preferred_desktop_toolkit(&self) -> Option<DesktopToolkit> {
        Some(DesktopToolkit::Gtk)
    }
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        on_display(facts, || UiProbe::Available)
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        Err(UiUnavailableReason::NotCompiled)
    }
}

/// The trust the suites load with: an unprivileged process, judged as the user that owns
/// the test binary (the privilege probe belongs to the composition root, not the provider).
///
/// # Panics
///
/// The test binary cannot be found or read.
pub fn suite_trust() -> ProcessTrust<'static> {
    let exe = std::env::current_exe().expect("the test binary");
    ProcessTrust {
        elevated: false,
        user: exe.metadata().expect("its metadata").uid(),
        home: None,
    }
}

/// The theme's named colour as linear sRGB plus alpha, `None` when GTK is down
/// or the theme does not define the name: the probe-widget foreground read the
/// palette and scheme use, exposed for the tests that must read theme colours.
pub fn theme_named_color(name: &str) -> Option<[f32; 4]> {
    tessera_ui_adwaita::platform::color_scheme::probe_named_color(name)
}

/// Another libadwaita to load (`TESSERA_LIBADWAITA_PATH`): the test process owns its
/// environment, so the override is read once here; the provider runtime never reads it.
pub fn suite_library() -> Option<String> {
    std::env::var(tessera_ui_adwaita::platform::LIBRARY_PATH_VARIABLE).ok()
}

const EXPECTATION_VARIABLE: &str = "TESSERA_EXPECT_LIBADWAITA";

/// What `TESSERA_EXPECT_LIBADWAITA` asks for: `Some(true)` for `present`,
/// `Some(false)` for `absent`, `None` when unset.
///
/// # Panics
///
/// The variable has another value.
pub fn libadwaita_expected() -> Option<bool> {
    match std::env::var(EXPECTATION_VARIABLE).as_deref() {
        Ok("present") => Some(true),
        Ok("absent") => Some(false),
        Err(_) => None,
        Ok(other) => panic!("{EXPECTATION_VARIABLE} must be present or absent, not {other:?}"),
    }
}

/// The libadwaita look the widget suites run with, besides the plain one
/// (design §8, `providers()`).
///
/// None when `TESSERA_UI=gtk`. `TESSERA_EXPECT_LIBADWAITA=present` requires
/// the look and `absent` requires its absence; unset, a library that does not
/// load is left out with its reason printed, never silently.
///
/// # Panics
///
/// The look contradicts `TESSERA_EXPECT_LIBADWAITA`, or the variable has
/// another value.
pub fn widget_suite_look() -> Option<AdwLook> {
    suite_look_with(tessera_ui_adwaita::look)
}

/// [`widget_suite_look`] over `load`. A unit test of `tessera-ui-adwaita` links the crate twice
/// (itself and this support crate), so it passes its own `look` and gets its own `AdwLook`.
pub fn suite_look_with<L>(
    load: impl FnOnce(&'static str, Option<&str>, &ProcessTrust<'_>) -> Result<L, UiUnavailableReason>,
) -> Option<L> {
    if std::env::var(tessera_ui::UI_OVERRIDE_VARIABLE).is_ok_and(|forced| forced.trim() == "gtk") {
        return None;
    }
    resolve_look(
        libadwaita_expected(),
        load(
            tessera_i18n::FALLBACK_LOCALE,
            suite_library().as_deref(),
            &suite_trust(),
        ),
    )
}

/// The look the suites get from what the host expects and what the library did.
///
/// # Panics
///
/// The look contradicts what the host expects.
pub fn resolve_look<L>(
    expected: Option<bool>,
    loaded: Result<L, UiUnavailableReason>,
) -> Option<L> {
    match (expected, loaded) {
        (Some(true) | None, Ok(look)) => Some(look),
        (Some(false), Err(_)) => None,
        (Some(true), Err(reason)) => panic!("libadwaita expected present: {reason:?}"),
        (Some(false), Ok(_)) => panic!("libadwaita expected absent, but it loads"),
        (None, Err(reason)) => {
            let reason = format!("{reason:?}");
            eprintln!(
                "{}",
                tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE).text_with(
                    "log-ui-provider-adwaita-left-out",
                    &[("reason", reason.as_str())].into_iter().collect()
                )
            );
            None
        }
    }
}
