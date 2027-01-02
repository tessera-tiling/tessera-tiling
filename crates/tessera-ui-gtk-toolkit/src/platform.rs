// SPDX-License-Identifier: GPL-3.0-or-later
//! What the GTK toolkit asks of GTK and GIO below the widgets: the application object and its
//! icon resources, whether a display is reachable, and screen-reader announcements that survive
//! a session without an assistive technology bus.
//!
//! `gtk_accessible_announce` calls the `announce` virtual function of the
//! widget's `GtkATContext` without a NULL check (GTK 4.24.1,
//! `gtk_at_context_announce`). The AT-SPI and AccessKit contexts implement it;
//! the test context GTK falls back to when no backend is reachable (no AT-SPI
//! bus, Broadway, `GTK_A11Y=test`) does not, so announcing there jumps to
//! address 0 and kills the process with SIGSEGV. With the test context nothing
//! listens, so the announcement is skipped.

use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use tessera_core::geometry::Rect;
use tessera_ui::provider::{UiProbe, UiSessionFacts, UiUnavailableReason};
use tessera_ui::toolkit::component::Live;
use tessera_ui::{APPLICATION_ID, ScreenReaderAnnouncer};
use tessera_ui_platform_freedesktop::icon_dir;

mod announce;
mod appearance;
mod x11;
pub use announce::*;
pub(crate) use appearance::theme_accent_of;
pub use appearance::*;
pub(crate) use x11::*;

/// Creates the single-instance application and installs startup resources.
/// The composition root may register it before opening the backend session.
pub(crate) fn new_gtk_application() -> gtk4::Application {
    let app = gtk4::Application::builder()
        .application_id(APPLICATION_ID)
        .build();

    app.connect_startup(|_| ensure_icon_resources());

    app
}

/// Creates the isolated application of a test fixture: its own name and no unique-name claim,
/// so a Tessera daemon on the same session bus cannot make the fixture remote and skip its
/// startup.
pub(crate) fn new_isolated_gtk_application() -> gtk4::Application {
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.test.isolated")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_startup(|_| ensure_icon_resources());

    app
}

/// Registers the compiled icon resource and adds its path, and the directory of the icons the
/// extensions registered, to the default display's icon theme.
#[doc(hidden)]
pub fn ensure_icon_resources() {
    static REGISTERED: std::sync::Once = std::sync::Once::new();
    REGISTERED.call_once(|| {
        let bytes = glib::Bytes::from_static(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/tessera-icons.gresource"
        )));
        let resource = gio::Resource::from_data(&bytes).expect("compiled icon resource");
        gio::resources_register(&resource);
    });
    if let Some(display) = gtk4::gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&display);
        let path = "/app/tesseratiling/Tessera/icons";
        if !theme.resource_path().iter().any(|p| p == path) {
            theme.add_resource_path(path);
        }
        // Loose files of a search path are found whatever theme the host has.
        if let Some(root) = icon_dir::registered_icon_dir() {
            let contributed = root.join(icon_dir::APPS);
            if !theme.search_path().contains(&contributed) {
                theme.add_search_path(contributed);
            }
        }
    }
}

/// The probe of a GTK-family provider: a display to draw on, then `probe`.
/// Without a display `probe` never runs.
pub fn on_display(facts: &UiSessionFacts<'_>, probe: impl FnOnce() -> UiProbe) -> UiProbe {
    if facts.display.is_none_or(str::is_empty) {
        return UiProbe::Unavailable {
            reason: UiUnavailableReason::NoDisplay,
        };
    }
    probe()
}

/// Whether the GTK runtime is initialized; used by UI integration tests.
pub fn runtime_initialized() -> bool {
    gtk4::is_initialized()
}
