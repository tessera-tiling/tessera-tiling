// SPDX-License-Identifier: GPL-3.0-or-later
//! Native tray backend contract, handle and provider for a host that draws its own status item.

use std::sync::Arc;
use tessera_i18n::Localizer;

#[cfg(test)]
use super::memory::InMemoryTrayBackend;
use super::memory::UnsupportedTrayBackend;
use super::{
    DrawnValues, TrayAction, TrayActionCallback, TrayAvailability, TrayError, TrayHandle, TrayIcon,
    TrayProvider, Tree,
};

/// Host backend interface of a native tray.
///
/// The trait asks for no `Send` or `Sync`: a peer a [`ToolkitFactory`] creates from a node may
/// stay on the thread that owns its window. [`NativeTrayProvider`] shares a backend across
/// threads, so it takes `Arc<dyn NativeTrayBackend + Send + Sync>`; a backend that is not
/// thread-safe cannot be handed to it.
///
/// [`ToolkitFactory`]: crate::toolkit::factory::ToolkitFactory
pub trait NativeTrayBackend {
    /// Checks availability of the host status bar / notification area.
    fn availability(&self) -> TrayAvailability;

    /// Receives the callback the host must invoke on its tray thread when a
    /// menu entry fires. Called once by `spawn`, before the first
    /// [`Self::publish`].
    fn set_action_sink(&self, on_action: TrayActionCallback);

    /// Attaches or updates the tray icon, tooltip and menu.
    ///
    /// `icon` is the icon the tray shows. `tree` is the menu
    /// ([`tray_menu`](crate::toolkit::tray::tray_menu)): its root text is
    /// the tooltip, its children the entries with their actions, state and shortcut hints; the
    /// backend words them with `localizer` and keeps no rule of its own.
    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError>;

    /// Removes the tray icon from the host.
    fn remove(&self) -> Result<(), TrayError>;
}

/// Tray handle over a [`NativeTrayBackend`].
pub struct NativeTrayHandle {
    backend: Arc<dyn NativeTrayBackend + Send + Sync>,
    published: Arc<std::sync::Mutex<(TrayIcon, Tree)>>,
    localizer: Arc<std::sync::Mutex<Arc<Localizer>>>,
    on_action: TrayActionCallback,
}

impl NativeTrayHandle {
    /// Simulates firing an action from the native tray menu.
    pub fn trigger_action(&self, action: TrayAction) {
        (self.on_action)(action);
    }

    fn push_update(&self) -> Result<(), TrayError> {
        let (icon, tree) = self
            .published
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let localizer = self
            .localizer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        self.backend.publish(icon, &tree, &localizer)
    }
}

impl TrayHandle for NativeTrayHandle {
    fn update(&self, icon: TrayIcon, tree: &Tree, _drawn: &DrawnValues) -> Result<(), TrayError> {
        *self
            .published
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = (icon, tree.clone());
        self.push_update()
    }

    fn set_localizer(&self, localizer: Arc<Localizer>) -> Result<(), TrayError> {
        *self
            .localizer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = localizer;
        self.push_update()
    }

    fn shutdown(self: Box<Self>) -> Result<(), TrayError> {
        self.backend.remove()
    }
}

/// `TrayProvider` managing a native tray icon via [`NativeTrayBackend`].
#[derive(Clone)]
pub struct NativeTrayProvider {
    backend: Arc<dyn NativeTrayBackend + Send + Sync>,
}

impl NativeTrayProvider {
    /// Creates a provider over an injectable native tray backend.
    pub fn with_backend(backend: Arc<dyn NativeTrayBackend + Send + Sync>) -> Self {
        Self { backend }
    }

    /// Creates an in-memory provider for tests.
    #[cfg(test)]
    pub fn in_memory() -> (Self, InMemoryTrayBackend) {
        let backend = InMemoryTrayBackend::new();
        let provider = Self::with_backend(Arc::new(backend.clone()));
        (provider, backend)
    }

    /// Creates an explicitly unavailable provider for tests.
    #[cfg(test)]
    pub fn unavailable(reason: TrayError) -> Self {
        Self::with_backend(Arc::new(InMemoryTrayBackend::unavailable(reason)))
    }

    /// Queries availability of the native tray service.
    pub fn availability(&self) -> TrayAvailability {
        self.backend.availability()
    }
}

impl Default for NativeTrayProvider {
    fn default() -> Self {
        Self::with_backend(Arc::new(UnsupportedTrayBackend::default()))
    }
}

impl TrayProvider for NativeTrayProvider {
    fn spawn(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        _drawn: &DrawnValues,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        if let TrayAvailability::Unavailable { reason } = self.backend.availability() {
            return Err(reason);
        }
        self.backend.set_action_sink(Arc::clone(&on_action));
        self.backend.publish(icon, tree, &localizer)?;
        Ok(Box::new(NativeTrayHandle {
            backend: Arc::clone(&self.backend),
            published: Arc::new(std::sync::Mutex::new((icon, tree.clone()))),
            localizer: Arc::new(std::sync::Mutex::new(localizer)),
            on_action,
        }))
    }
}
