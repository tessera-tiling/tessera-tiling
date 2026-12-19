// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel indicator the GNOME Shell extension draws, as a tray provider.
//!
//! On GNOME the extension draws Tessera's own indicator, including the layout thumbnail
//! defined by `tessera-ui` and shortcut hints. AppIndicator hosts use their own menu and
//! omit those hints. This provider renders the neutral menu tree the other tray providers
//! render: it flattens the entries, already localized, into the extension's wire menu and
//! hands the entry the user picks back as the tree's own action.
//!
//! It is chosen only while the extension announces the indicator and confirms the first
//! publication. In every other case `spawn` declines with `Unsupported`, so the caller falls
//! back to the StatusNotifierItem tray, and only one of the two ever shows an icon.

use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::ShellIndicatorChannel;
use tessera_ui::tray::{
    TrayActionCallback, TrayError, TrayFailure, TrayHandle, TrayIcon, TrayProvider,
};

/// Spawns the extension's indicator when it is there and declines with `Unsupported` when it
/// is not, so the caller's own tray shows instead.
pub struct GnomeIndicatorProvider<P> {
    panel: Arc<P>,
}

impl<P: ShellIndicatorChannel> GnomeIndicatorProvider<P> {
    pub fn new(panel: Arc<P>) -> Self {
        Self { panel }
    }
}

/// The indicator the connected GNOME extension draws, through `channel`.
pub fn provider<C: ShellIndicatorChannel + 'static>(channel: Arc<C>) -> Rc<dyn TrayProvider> {
    Rc::new(GnomeIndicatorProvider::new(channel))
}

impl<P: ShellIndicatorChannel + 'static> TrayProvider for GnomeIndicatorProvider<P> {
    fn spawn(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        drawn: &DrawnValues,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        let available = self.panel.available();
        tracing::debug!(available);
        if available {
            match IndicatorHandle::start(
                Arc::clone(&self.panel),
                icon,
                tree.clone(),
                *drawn,
                Arc::clone(&localizer),
                on_action.clone(),
            ) {
                Ok(handle) => return Ok(Box::new(handle)),
                Err(error) => {
                    tracing::warn!(%error, indicator = "panel-extension");
                }
            }
        }
        Err(TrayError::Unsupported("gnome-indicator"))
    }
}
struct Inner {
    seq: u64,
    icon: TrayIcon,
    tree: Tree,
    drawn: DrawnValues,
    localizer: Arc<Localizer>,
}

struct IndicatorHandle<P> {
    panel: Arc<P>,
    inner: Mutex<Inner>,
    /// Read by the activation sink, which runs while the driver holds the extension client: it
    /// never waits on `inner`, which is held across a publication.
    table: Arc<Mutex<ActionTable>>,
}

impl<P: ShellIndicatorChannel> IndicatorHandle<P> {
    fn start(
        panel: Arc<P>,
        icon: TrayIcon,
        tree: Tree,
        drawn: DrawnValues,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
    ) -> Result<Self, IndicatorError> {
        let table: Arc<Mutex<ActionTable>> = Arc::default();
        let read = Arc::clone(&table);
        panel.set_sink(Arc::new(move |publish_seq, id| {
            let action = read
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .filter(|(seq, _)| *seq == publish_seq)
                .and_then(|(_, actions)| actions.get(usize::try_from(id).ok()?).cloned().flatten());
            if let Some(action) = action {
                on_action(action);
            }
        }));
        let handle = Self {
            panel,
            inner: Mutex::new(Inner {
                seq: 0,
                icon,
                tree,
                drawn,
                localizer,
            }),
            table,
        };
        let started = handle.republish(&mut handle.lock());
        if let Err(error) = started {
            // Whatever the extension drew must not stay next to the fallback icon.
            handle.panel.clear_sink();
            let _ = handle.panel.remove();
            return Err(error);
        }
        Ok(handle)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Publishes the current menu as the next publication.
    fn republish(&self, inner: &mut Inner) -> Result<(), IndicatorError> {
        let seq = inner.seq + 1;
        let (indicator, actions) =
            build(inner.icon, &inner.tree, &inner.drawn, &inner.localizer, seq);
        let previous = self
            .table
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace((seq, actions));
        let sent = indicator
            .validate()
            .and_then(|()| serde_json::to_vec(&indicator).map_err(IndicatorError::from))
            .and_then(|payload| self.panel.publish(&payload).map_err(IndicatorError::from));
        match sent {
            Ok(()) => {
                inner.seq = seq;
                Ok(())
            }
            Err(error) => {
                *self.table.lock().unwrap_or_else(PoisonError::into_inner) = previous;
                Err(error)
            }
        }
    }
}

fn unavailable(error: &IndicatorError) -> TrayError {
    TrayError::ServiceUnavailable(TrayFailure::Host(error.to_string()))
}

impl<P: ShellIndicatorChannel> TrayHandle for IndicatorHandle<P> {
    fn update(&self, icon: TrayIcon, tree: &Tree, drawn: &DrawnValues) -> Result<(), TrayError> {
        let mut inner = self.lock();
        inner.icon = icon;
        inner.tree = tree.clone();
        inner.drawn = *drawn;
        self.republish(&mut inner).map_err(|e| unavailable(&e))
    }

    fn set_localizer(&self, localizer: Arc<Localizer>) -> Result<(), TrayError> {
        let mut inner = self.lock();
        inner.localizer = localizer;
        self.republish(&mut inner).map_err(|e| unavailable(&e))
    }

    fn shutdown(self: Box<Self>) -> Result<(), TrayError> {
        self.panel.clear_sink();
        self.panel
            .remove()
            .map_err(|e| unavailable(&IndicatorError::from(e)))
    }
}

mod model;
mod wire;

pub use model::{
    INDICATOR_IMAGE_BYTES, INDICATOR_IMAGE_HEIGHT, INDICATOR_IMAGE_WIDTH, IndicatorError,
    IndicatorItem, IndicatorKind, IndicatorPublish, MAX_INDICATOR_DEPTH, MAX_INDICATOR_ITEMS,
    MAX_INDICATOR_TEXT,
};
use wire::{ActionTable, build};
