// SPDX-License-Identifier: GPL-3.0-or-later
//! The registry entry of the plain GTK provider: its id, platforms, probe and the application it opens over the shared GTK toolkit.

use std::rc::Rc;
use tessera_ui::ApplicationHandle;
use tessera_ui::provider::{
    DesktopToolkit, Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts,
    UiUnavailableReason,
};
use tessera_ui::system_appearance::follow_system_appearance;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{GtkRuntimeAdapter, GtkSystemAppearance, on_display};
use tessera_ui_platform_freedesktop::contracts::{
    FreedesktopApplicationCatalog, FreedesktopFatalAlert,
};

/// Plain GTK 4: the windows follow the desktop's GTK theme.
#[derive(Clone, Copy, Debug, Default)]
pub struct GtkProvider;

impl GtkProvider {
    /// The single-instance GTK application, with the plain look of the XFCE design (the design of the GTK provider, `Design::of`).
    fn new_application() -> ApplicationHandle {
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook::xfce()));
        // The core follows the GTK theme's accent from the start: every change repaints through
        // its accent listeners.
        runtime.connect_startup_fallible(|| {
            follow_system_appearance(Rc::new(GtkSystemAppearance));
            Ok::<(), std::convert::Infallible>(())
        });
        ApplicationHandle::from_runtime_with_clipboard(runtime)
            .with_catalog(Rc::new(FreedesktopApplicationCatalog))
            .with_fatal_alert(Rc::new(FreedesktopFatalAlert))
    }
}

impl UiProviderFactory for GtkProvider {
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
    /// A display is all GTK needs; the probe does not initialize GTK.
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        on_display(facts, || UiProbe::Available)
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        Ok(Self::new_application())
    }
    /// `GTK 4.24.1`: the library's run-time version, not the one it was built against.
    fn toolkit(&self) -> Option<String> {
        Some(format!(
            "GTK {}.{}.{}",
            gtk4::major_version(),
            gtk4::minor_version(),
            gtk4::micro_version()
        ))
    }
}
