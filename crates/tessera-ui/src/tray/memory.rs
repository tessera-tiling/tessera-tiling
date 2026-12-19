// SPDX-License-Identifier: GPL-3.0-or-later
//! Backends without a native tray: the unsupported default and the in-memory test double.

#[cfg(test)]
use super::TrayMenuItem;
use super::{NativeTrayBackend, TrayActionCallback, TrayAvailability, TrayError, TrayIcon};
use crate::toolkit::component::Tree;
#[cfg(test)]
use crate::toolkit::tray::tray_items;
use tessera_i18n::Localizer;

/// Backend of a platform whose native tray API is not wired in: it reports
/// itself unavailable and every update fails with [`TrayError::Unsupported`],
/// never a tray nobody can see. This is what `Default` of the native
/// tray provider uses; `InMemoryTrayBackend` is an explicit test double.
#[derive(Clone, Copy, Debug)]
pub struct UnsupportedTrayBackend {
    platform: &'static str,
}

impl UnsupportedTrayBackend {
    /// The backend of `platform`, the name its failures carry.
    pub const fn new(platform: &'static str) -> Self {
        Self { platform }
    }

    fn error(&self) -> TrayError {
        TrayError::Unsupported(self.platform)
    }
}

/// Names no host: whoever builds the backend for a platform uses [`UnsupportedTrayBackend::new`].
impl Default for UnsupportedTrayBackend {
    fn default() -> Self {
        Self::new("unknown")
    }
}

impl NativeTrayBackend for UnsupportedTrayBackend {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Unavailable {
            reason: self.error(),
        }
    }

    /// Never spawns, so no sink is ever invoked.
    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(&self, _: TrayIcon, _: &Tree, _: &Localizer) -> Result<(), TrayError> {
        Err(self.error())
    }

    fn remove(&self) -> Result<(), TrayError> {
        Err(self.error())
    }
}

/// In-memory test backend recording status item / notify icon updates and action triggers.
#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub struct InMemoryTrayBackend {
    availability: std::sync::Arc<std::sync::Mutex<TrayAvailability>>,
    items: std::sync::Arc<std::sync::Mutex<Vec<TrayMenuItem>>>,
    tiling_enabled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    updates_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    shutdown_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[cfg(test)]
impl InMemoryTrayBackend {
    pub fn new() -> Self {
        Self::with_availability(TrayAvailability::Available)
    }

    pub fn unavailable(reason: TrayError) -> Self {
        Self::with_availability(TrayAvailability::Unavailable { reason })
    }

    fn with_availability(availability: TrayAvailability) -> Self {
        Self {
            availability: std::sync::Arc::new(std::sync::Mutex::new(availability)),
            items: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            tiling_enabled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            updates_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            shutdown_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    pub fn set_availability(&self, availability: TrayAvailability) {
        *self
            .availability
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = availability;
    }

    pub fn items(&self) -> Vec<TrayMenuItem> {
        self.items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn tiling_enabled(&self) -> bool {
        self.tiling_enabled
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn updates_count(&self) -> usize {
        self.updates_count.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn shutdown_count(&self) -> usize {
        self.shutdown_count
            .load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
impl NativeTrayBackend for InMemoryTrayBackend {
    fn availability(&self) -> TrayAvailability {
        self.availability
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Native clicks never arrive in the double; tests call `trigger_action` on the handle.
    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        if let TrayAvailability::Unavailable { reason } = NativeTrayBackend::availability(self) {
            return Err(reason);
        }
        self.tiling_enabled.store(
            icon == TrayIcon::Enabled,
            std::sync::atomic::Ordering::SeqCst,
        );
        *self
            .items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = tray_items(tree, localizer);
        self.updates_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    fn remove(&self) -> Result<(), TrayError> {
        self.shutdown_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        Ok(())
    }
}
