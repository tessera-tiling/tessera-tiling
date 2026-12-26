// SPDX-License-Identifier: GPL-3.0-or-later
//! OS-neutral doubles for the native provider contracts.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use tessera_core::layout::WindowId;
use tessera_i18n::Localizer;
use tessera_ui::notification::{
    NativeNotificationBackend, NativeNotificationProvider, NotificationAvailability,
    NotificationError,
};
use tessera_ui::stacking::{StackingOutcome, WindowStacking};
use tessera_ui::system_appearance::{AppearanceWatch, SystemAppearanceSource};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::tray::notification_text;
use tessera_ui::tray::{
    NativeTrayBackend, NativeTrayProvider, TrayActionCallback, TrayAvailability, TrayError,
    TrayIcon,
};

/// A stacking port that records calls and returns the chosen outcome.
#[derive(Debug)]
pub struct RecordingStacking {
    outcome: StackingOutcome,
    calls: RefCell<Vec<Option<WindowId>>>,
}

impl RecordingStacking {
    pub fn new(outcome: StackingOutcome) -> Self {
        Self {
            outcome,
            calls: RefCell::default(),
        }
    }

    pub fn calls(&self) -> Vec<Option<WindowId>> {
        self.calls.borrow().clone()
    }
}

impl WindowStacking for RecordingStacking {
    fn supports_above(&self) -> bool {
        self.outcome != StackingOutcome::Unsupported
    }

    fn keep_above(&self, window: Option<WindowId>) -> StackingOutcome {
        self.calls.borrow_mut().push(window);
        if window.is_some() {
            self.outcome
        } else {
            StackingOutcome::Unsupported
        }
    }
}

#[derive(Clone, Default)]
pub struct InMemoryTrayBackend(TrayAvailability);

impl NativeTrayBackend for InMemoryTrayBackend {
    fn availability(&self) -> TrayAvailability {
        self.0.clone()
    }

    fn set_action_sink(&self, _: TrayActionCallback) {}

    fn publish(&self, _: TrayIcon, _: &Tree, _: &Localizer) -> Result<(), TrayError> {
        match self.availability() {
            TrayAvailability::Available => Ok(()),
            TrayAvailability::Unavailable { reason } => Err(reason),
        }
    }

    fn remove(&self) -> Result<(), TrayError> {
        Ok(())
    }
}

pub fn unavailable_tray(reason: TrayError) -> NativeTrayProvider {
    NativeTrayProvider::with_backend(Arc::new(InMemoryTrayBackend(
        TrayAvailability::Unavailable { reason },
    )))
}

#[derive(Clone)]
pub struct InMemoryNotificationBackend {
    availability: NotificationAvailability,
    delivered: Arc<Mutex<Vec<(String, String)>>>,
}

impl InMemoryNotificationBackend {
    pub fn delivered(&self) -> Vec<(String, String)> {
        self.delivered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl NativeNotificationBackend for InMemoryNotificationBackend {
    fn availability(&self) -> NotificationAvailability {
        self.availability.clone()
    }

    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        if let NotificationAvailability::Unavailable { reason } = self.availability() {
            return Err(reason);
        }
        let posted =
            notification_text(tree, localizer).ok_or(NotificationError::UnsupportedPlatform)?;
        self.delivered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(posted);
        Ok(())
    }
}

pub fn in_memory_notification() -> (NativeNotificationProvider, InMemoryNotificationBackend) {
    let backend = InMemoryNotificationBackend {
        availability: NotificationAvailability::Available,
        delivered: Arc::default(),
    };
    (
        NativeNotificationProvider::with_backend(Arc::new(backend.clone())),
        backend,
    )
}

pub fn unavailable_notification(reason: NotificationError) -> NativeNotificationProvider {
    NativeNotificationProvider::with_backend(Arc::new(InMemoryNotificationBackend {
        availability: NotificationAvailability::Unavailable { reason },
        delivered: Arc::default(),
    }))
}

/// Text whose id no catalog defines, for fixtures that measure their own words.
pub fn unchecked_text(id: impl Into<String>) -> tessera_ui::toolkit::component::TextRef {
    tessera_ui::toolkit::component::TextRef {
        id: id.into(),
        args: Vec::new(),
    }
}

/// A quiet one-window session, for tests that spell out only the field they exercise.
pub fn quiet_summary() -> tessera_ui::preferences::DiagnosticSummary {
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::{ArrangementChoice, ScopeChoice};
    tessera_ui::preferences::DiagnosticSummary {
        layout: LayoutId::Tall,
        scope: ScopeChoice::AllOutputs,
        arrangement: ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: Vec::new(),
        window_count: 1,
        managed_window_count: 1,
        tiling_enabled: true,
        divergences: Vec::new(),
        geometry_outcomes: Vec::new(),
        missing_operations: Vec::new(),
        observation_failures: Vec::new(),
        workspace_layout_warnings: Vec::new(),
        workspace_assignment_diagnostics: Vec::new(),
        config_warnings: Vec::new(),
    }
}

/// A platform appearance the test changes by hand: the accent it names now, and whether it can
/// announce a change ([`SystemAppearanceSource::watch`]). [`FakeSystemAppearance::change`] stands
/// for the user picking another accent in the platform settings.
pub struct FakeSystemAppearance {
    accent: std::cell::Cell<Option<[u8; 3]>>,
    can_watch: bool,
    changed: RefCell<Option<std::rc::Rc<dyn Fn()>>>,
}

impl FakeSystemAppearance {
    /// A platform that names `accent` and announces each change.
    #[must_use]
    pub fn watching(accent: Option<[u8; 3]>) -> std::rc::Rc<Self> {
        Self::new(accent, true)
    }

    /// A platform that names `accent` but cannot announce a change.
    #[must_use]
    pub fn unsupported(accent: Option<[u8; 3]>) -> std::rc::Rc<Self> {
        Self::new(accent, false)
    }

    fn new(accent: Option<[u8; 3]>, can_watch: bool) -> std::rc::Rc<Self> {
        std::rc::Rc::new(Self {
            accent: std::cell::Cell::new(accent),
            can_watch,
            changed: RefCell::new(None),
        })
    }

    /// The platform now names `accent`, and announces it to whoever watches.
    pub fn change(&self, accent: Option<[u8; 3]>) {
        self.accent.set(accent);
        let changed = self.changed.borrow().clone();
        if let Some(changed) = changed {
            changed();
        }
    }
}

impl SystemAppearanceSource for FakeSystemAppearance {
    fn accent(&self) -> Option<[u8; 3]> {
        self.accent.get()
    }

    fn watch(&self, changed: std::rc::Rc<dyn Fn()>) -> AppearanceWatch {
        if !self.can_watch {
            return AppearanceWatch::Unsupported;
        }
        *self.changed.borrow_mut() = Some(changed);
        AppearanceWatch::Watching
    }
}
