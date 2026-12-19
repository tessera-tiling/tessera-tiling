// SPDX-License-Identifier: GPL-3.0-or-later
//! The StatusNotifierItem service of the host, as `tessera-ui` drives it.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::thumbnail::layout_thumbnail_rgba;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items};
use tessera_ui::tray::{
    NativeTrayBackend, NativeTrayProvider, TrayAction, TrayActionCallback, TrayAvailability,
    TrayError, TrayFailure, TrayIcon,
};

use super::item::PublishedTray;

/// Flatpak creates this file in every sandbox it starts.
const FLATPAK_INFO: &str = "/.flatpak-info";

/// Whether this process runs in a Flatpak sandbox.
pub fn running_in_flatpak_sandbox() -> bool {
    in_flatpak_sandbox(Path::new(FLATPAK_INFO))
}

/// Whether the process runs in a Flatpak sandbox, which `info` (the sandbox marker file) says.
///
/// The sandbox only lets an application own its own bus names, so the spec's
/// `org.kde.StatusNotifierItem-<pid>-<id>` name is refused there and ksni must register the
/// item by its unique connection name instead (`disable_dbus_name`). It also keeps the
/// application from writing the user's XDG autostart entry.
fn in_flatpak_sandbox(info: &Path) -> bool {
    info.exists()
}

/// The StatusNotifierItem service of the host, as `tessera-ui` drives it: it publishes what
/// `NativeTrayHandle` hands it and reports every activation to the action sink.
///
/// It is the tray node's peer: a clone shares the running service, so the peer the realizer
/// keeps and the backend a [`NativeTrayProvider`] holds are one.
#[derive(Clone)]
pub struct SniTrayBackend {
    state: Arc<Mutex<BackendState>>,
}

struct BackendState {
    drawn: DrawnValues,
    sink: Option<TrayActionCallback>,
    service: Option<ksni::blocking::Handle<PublishedTray>>,
}

impl BackendState {
    /// Stops the service, if one runs.
    fn stop(&mut self) {
        if let Some(service) = self.service.take() {
            service.shutdown().wait();
        }
    }
}

#[cfg(test)]
impl Default for SniTrayBackend {
    fn default() -> Self {
        Self::new(&DrawnValues::DEFAULT)
    }
}

impl SniTrayBackend {
    /// A backend with `drawn`, until a realization hands it its own.
    pub fn new(drawn: &DrawnValues) -> Self {
        Self {
            state: Arc::new(Mutex::new(BackendState {
                drawn: *drawn,
                sink: None,
                service: None,
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, BackendState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The thumbnail of `layout`, as the drawn values of the realization make it.
    pub fn layout_thumbnail_rgba(&self, layout: LayoutId) -> Vec<u8> {
        layout_thumbnail_rgba(layout, &self.state().drawn)
    }
}

impl NativeTrayBackend for SniTrayBackend {
    /// The bus is reached when the menu is first published, which reports a missing
    /// StatusNotifierWatcher.
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Available
    }

    fn set_action_sink(&self, on_action: TrayActionCallback) {
        self.state().sink = Some(on_action);
    }

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        let mut state = self.state();
        let (items, tooltip) = (tray_items(tree, localizer), tooltip_text(tree, localizer));
        let attention = tree
            .root()
            .attention
            .as_ref()
            .map(|reason| reason.resolve(localizer));
        if let Some(service) = &state.service {
            // `Handle::update` answers `None` once the service stopped.
            return service
                .update(move |tray| {
                    tray.icon = icon;
                    tray.items = items;
                    tray.tooltip = tooltip;
                    tray.attention = attention;
                })
                .ok_or(TrayError::ServiceUnavailable(TrayFailure::ServiceStopped));
        }
        let on_action = state
            .sink
            .clone()
            .unwrap_or_else(|| Arc::new(|_: TrayAction| {}));
        let tray = PublishedTray {
            icon,
            items,
            tooltip,
            attention,
            drawn: state.drawn,
            on_action,
        };
        use ksni::blocking::TrayMethods;
        let service = tray
            .disable_dbus_name(running_in_flatpak_sandbox())
            .spawn()
            .map_err(|error| TrayError::SpawnFailed(TrayFailure::Host(error.to_string())))?;
        state.service = Some(service);
        Ok(())
    }

    fn remove(&self) -> Result<(), TrayError> {
        self.state().stop();
        Ok(())
    }
}

impl Peer for SniTrayBackend {
    fn update(&mut self, node: &ResolvedNode) {
        let drawn = *node.drawn;
        let mut state = self.state();
        state.drawn = drawn;
        if let Some(service) = &state.service {
            let _ = service.update(move |tray| tray.drawn = drawn);
        }
    }

    /// The tray menu has no siblings to order.
    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {
        self.state().stop();
    }
}

/// The tray provider over the host's StatusNotifierItem service, drawing the thumbnails of
/// `drawn`.
pub fn sni_tray_provider(drawn: &DrawnValues) -> NativeTrayProvider {
    NativeTrayProvider::with_backend(Arc::new(SniTrayBackend::new(drawn)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sandbox_is_detected_from_its_marker_file() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join(".flatpak-info");
        assert!(!in_flatpak_sandbox(&marker));
        std::fs::write(&marker, "[Application]\n").unwrap();
        assert!(in_flatpak_sandbox(&marker));
    }
}
