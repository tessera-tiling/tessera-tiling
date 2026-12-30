// SPDX-License-Identifier: GPL-3.0-or-later
//! Static backend registry and probe result.
//!
//! The session contract, the events and the errors live in their own modules;
//! they are re-exported here so their `registry::` paths keep working.
//!
//! Factories are compiled in and passed to the registry by the composition root;
//! there is no plugin loader, no runtime registration from configuration, and no
//! silent fallback to another backend. Probing must not take a window-manager
//! role: it only reads what the session already exposes.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::capabilities::{AvailabilityReason, BackendOperation, CapabilityReport, OperationSet};
use crate::session::Facet;

mod availability;
mod backend_registry;

pub use crate::error::{
    BackendError, DegradedReason, ExtensionIntegrityFault, IntegrationKind, UnavailableReason,
    UnsupportedReason, unknown_output, unsupported_operation, validate_required_operations,
};
pub use crate::events::{BackendEvent, DropTarget};
pub use crate::session::{
    BackendSession, BackendTick, ObservationFailure, ObservationStage, SessionDriver,
};
pub use availability::{
    MACOS_PRIMARY_IDENTITY, MacOsFeatures, kwin_script_operations, macos_probe,
    macos_supported_operations, remote_inventory_probe, x11_capability_probe,
};
pub use backend_registry::BackendRegistry;

/// Opaque identity of one compiled-in backend: the slug its adapter declares.
///
/// This crate does not know which adapters exist; the composition root owns the closed
/// list of backends and maps it to and from these slugs.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BackendSlug(&'static str);

impl BackendSlug {
    pub const fn new(slug: &'static str) -> Self {
        Self(slug)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for BackendSlug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

/// Retains a value after a successful initialization and leaves failures retryable.
pub struct SuccessfulCache<T> {
    value: Mutex<Option<Arc<T>>>,
}

impl<T> Default for SuccessfulCache<T> {
    fn default() -> Self {
        Self {
            value: Mutex::new(None),
        }
    }
}

impl<T> SuccessfulCache<T> {
    /// Returns the cached value or runs `open`. A failed `open` is not retained.
    pub fn get_or_try_init<E>(
        &self,
        open: impl FnOnce() -> Result<Arc<T>, E>,
    ) -> Result<Arc<T>, E> {
        let mut value = self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(cached) = value.as_ref() {
            return Ok(Arc::clone(cached));
        }
        let opened = open()?;
        *value = Some(Arc::clone(&opened));
        Ok(opened)
    }
}

/// Result of asking a factory whether it can serve the current session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Probe {
    reason: Option<UnavailableReason>,
    operations: OperationSet,
    degraded: Vec<(BackendOperation, DegradedReason)>,
    unavailable: Vec<(BackendOperation, UnsupportedReason)>,
    conditions: Vec<(BackendOperation, AvailabilityReason)>,
}

impl Probe {
    /// The backend can serve, with the given operations.
    pub const fn available(operations: OperationSet) -> Self {
        Self {
            reason: None,
            operations,
            unavailable: Vec::new(),
            degraded: Vec::new(),
            conditions: Vec::new(),
        }
    }

    /// Available through a connected component; `whole` is a reason that holds for the component
    /// as a whole, such as an installed copy that drifted, and degrades every operation it serves.
    #[must_use]
    pub fn available_with(operations: OperationSet, whole: Option<DegradedReason>) -> Self {
        match whole {
            Some(reason) => Self::available_degraded(
                operations,
                operations.iter().map(|op| (op, reason.clone())),
            ),
            None => Self::available(operations),
        }
    }

    /// Available with a reduced-fidelity implementation for one or more operations.
    pub fn available_degraded(
        operations: OperationSet,
        degraded: impl IntoIterator<Item = (BackendOperation, DegradedReason)>,
    ) -> Self {
        Self {
            reason: None,
            operations,
            unavailable: Vec::new(),
            degraded: degraded
                .into_iter()
                .filter(|(operation, reason)| {
                    CapabilityReport::degradation_applies_to(*operation, reason)
                })
                .collect(),
            conditions: Vec::new(),
        }
    }

    /// The backend cannot serve, with the typed cause a diagnostic must show.
    pub const fn unavailable(reason: UnavailableReason) -> Self {
        Self {
            reason: Some(reason),
            operations: OperationSet::empty(),
            unavailable: Vec::new(),
            degraded: Vec::new(),
            conditions: Vec::new(),
        }
    }

    pub const fn is_available(&self) -> bool {
        self.reason.is_none()
    }

    /// Operations the adapter really implements in this session.
    pub const fn operations(&self) -> OperationSet {
        self.operations
    }

    pub fn degraded_operations(&self) -> &[(BackendOperation, DegradedReason)] {
        &self.degraded
    }

    /// Names why unavailable operations are unavailable; one not named reads as not implemented.
    #[must_use]
    pub fn with_unavailable_reasons(
        mut self,
        reasons: impl IntoIterator<Item = (BackendOperation, UnsupportedReason)>,
    ) -> Self {
        self.unavailable = reasons.into_iter().collect();
        self
    }

    pub fn unavailable_reasons(&self) -> &[(BackendOperation, UnsupportedReason)] {
        &self.unavailable
    }

    /// The backend can serve exactly what its `facets` hand out: the declared operations are
    /// derived from the facet table, never listed by hand.
    pub const fn serving(facets: &[Facet]) -> Self {
        Self::available(OperationSet::serving(facets))
    }

    /// Names the run-time condition behind each unavailable operation.
    #[must_use]
    pub fn with_conditions(
        mut self,
        conditions: impl IntoIterator<Item = (BackendOperation, AvailabilityReason)>,
    ) -> Self {
        self.conditions = conditions.into_iter().collect();
        self
    }

    pub fn conditions(&self) -> &[(BackendOperation, AvailabilityReason)] {
        &self.conditions
    }

    pub const fn reason(&self) -> Option<&UnavailableReason> {
        self.reason.as_ref()
    }
}

/// What the session environment says about the running desktop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionFacts<'a> {
    /// Names of desktop environments reported by the session.
    pub desktop: Option<&'a str>,
    /// Session type reported by the session.
    pub session_type: Option<&'a str>,
    /// Display endpoint reported by the session.
    pub display: Option<&'a str>,
}

impl<'a> SessionFacts<'a> {
    /// Sets the reported desktop environment names.
    #[must_use]
    pub const fn with_desktop(mut self, desktop: Option<&'a str>) -> Self {
        self.desktop = desktop;
        self
    }

    /// Sets the reported session type.
    #[must_use]
    pub const fn with_session_type(mut self, session_type: Option<&'a str>) -> Self {
        self.session_type = session_type;
        self
    }

    /// Sets the reported display endpoint.
    #[must_use]
    pub const fn with_display(mut self, display: Option<&'a str>) -> Self {
        self.display = display;
        self
    }

    /// The detected desktop and session type, as an unsupported-session error reports them.
    #[must_use]
    pub fn unsupported_detail(&self) -> String {
        format!(
            "XDG_CURRENT_DESKTOP={} XDG_SESSION_TYPE={}",
            self.desktop.unwrap_or_default(),
            self.session_type.unwrap_or_default(),
        )
    }

    /// Whether the session reports X11 or has an X11 display without a non-X11 session type.
    #[must_use]
    pub fn is_x11(&self) -> bool {
        let session_type = self.session_type.filter(|kind| !kind.is_empty());
        session_type.is_some_and(|kind| kind.eq_ignore_ascii_case("x11"))
            || (self.display.is_some_and(|display| !display.is_empty())
                && session_type.is_none_or(|kind| kind.eq_ignore_ascii_case("tty")))
    }

    /// Whether the session names macOS: a `macos` or `darwin` session type, or a `macos`
    /// desktop. The display endpoint says nothing here: XQuartz exports one on macOS.
    #[must_use]
    pub fn is_macos(&self) -> bool {
        self.session_type.is_some_and(|kind| {
            kind.eq_ignore_ascii_case("macos") || kind.eq_ignore_ascii_case("darwin")
        }) || self.names_desktop("macos")
    }

    /// A macOS build with no desktop identity is an Aqua session.
    pub fn serves_aqua(&self, macos_build: bool) -> bool {
        self.is_macos() || (self.desktop.is_none() && macos_build)
    }

    /// An X11 session with absent, empty or Xfce desktop identity can use Xfwm4.
    pub fn serves_xfwm(&self) -> bool {
        (self.desktop.is_none_or(str::is_empty) || self.names_desktop("xfce")) && self.is_x11()
    }

    /// A KWin Wayland session must report KDE and Wayland explicitly.
    #[must_use]
    pub fn serves_kwin(&self) -> bool {
        self.names_desktop("kde")
            && self
                .session_type
                .is_some_and(|kind| kind.eq_ignore_ascii_case("wayland"))
    }

    /// Whether the detected desktop environment names include `name`, ignoring ASCII case.
    #[must_use]
    pub fn names_desktop(&self, name: &str) -> bool {
        self.desktop.is_some_and(|list| {
            list.split(':')
                .any(|entry| entry.eq_ignore_ascii_case(name))
        })
    }
}

/// Whether a backend requires a permission and whether the process currently has it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PermissionStatus {
    /// This backend requires no permission.
    #[default]
    NotRequired,
    /// The required permission is currently granted.
    Granted,
    /// The required permission is currently missing.
    Missing,
}

/// Live permission gate for backends that require an OS-level grant.
pub trait PermissionGate: Send + Sync {
    /// Current state of the required permission.
    fn status(&self) -> PermissionStatus;

    /// Whether missing permission currently withholds window-mutating operations.
    fn withholds_window_mutations(&self) -> bool;

    /// Optional deep-link URI to the system settings pane where the user grants permission.
    fn system_settings_uri(&self) -> Option<&'static str>;
}
/// Native operating-system session facts reported by a backend adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NativeSessionFacts {
    /// The macOS Aqua session.
    MacosAqua {
        major: u32,
        minor: u32,
        patch: u32,
        build: Option<String>,
    },
    /// A Windows desktop session.
    Windows { major: u32 },
}

/// Support tier declared by a compiled-in backend adapter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SupportTier {
    /// Verified and supported for general use.
    #[default]
    Verified,
    /// Opt-in / experimental adapter.
    Experimental,
}

impl SupportTier {
    /// Whether this backend is experimental.
    #[must_use]
    pub const fn is_experimental(self) -> bool {
        matches!(self, Self::Experimental)
    }
}

/// One compiled-in backend adapter.
pub trait BackendFactory {
    fn id(&self) -> BackendSlug;
    /// Accepted configuration aliases for this backend.
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }
    /// Support tier of this adapter.
    fn support_tier(&self) -> SupportTier {
        SupportTier::Verified
    }
    /// Native application identifier field carried by `WindowIdentity::class`.
    fn primary_identity_field(&self) -> tessera_core::IdentityField {
        tessera_core::IdentityField::WmClass
    }
    /// Pre-selection compositor endpoint lifecycle, when this adapter speaks to one.
    fn endpoint(&self) -> Option<&dyn crate::endpoint::CompositorEndpoint> {
        None
    }
    /// Installable compositor package (script/extension), when this adapter ships one.
    fn package(&self) -> Option<&dyn crate::package::CompositorPackage> {
        None
    }
    /// The live state of a permission this backend requires.
    ///
    /// The default means this backend requires no permission.
    fn permission_status(&self) -> PermissionStatus {
        PermissionStatus::NotRequired
    }

    /// Live permission gate, when this adapter requires an OS-level grant.
    fn permission_gate(&self) -> Option<&dyn PermissionGate> {
        None
    }

    /// Inspects the session without taking a window-manager role.
    fn probe(&self) -> Probe;

    /// What the diagnostic dumps report as this adapter's operations.
    ///
    /// Only [`BackendRegistry::select_inspection`] calls it; selection and `open` keep using
    /// [`Self::probe`]. An adapter whose own component is not connected, but which can read what
    /// a running peer process offers (the daemon next to a `--debug-info` run), overrides it
    /// with that. The default is the probe.
    fn probe_inspection(&self) -> Probe {
        self.probe()
    }

    /// Opens the session the probe accepted.
    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError>;

    /// Opens a read-only session for the diagnostic dumps.
    ///
    /// Diagnostics must work where no window manager owns the display, so this
    /// path does not go through the probe. The default refuses, so an adapter
    /// that cannot inspect says so instead of reporting an empty session.
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Err(unsupported_operation(
            BackendOperation::WindowInspect,
            UnsupportedReason::NotImplemented,
        ))
    }

    /// Whether this adapter can serve the given session.
    ///
    /// The default implementation serves every session; adapters that target a
    /// specific desktop or display server override this to declare their scope.
    fn serves(&self, _session: &SessionFacts<'_>) -> bool {
        true
    }
    /// Native operating-system session facts, when this backend can report them.
    fn native_session_facts(&self) -> Option<NativeSessionFacts> {
        None
    }
}

#[cfg(test)]
mod session_facts_tests {
    use super::SessionFacts;

    #[test]
    fn a_desktop_list_names_a_desktop_by_whole_entry_ignoring_ascii_case() {
        let facts = SessionFacts::default().with_desktop(Some("ubuntu:KDE"));
        assert!(facts.names_desktop("kde"));
        assert!(facts.names_desktop("ubuntu"));
        assert!(
            !SessionFacts::default()
                .with_desktop(Some("KDEX"))
                .names_desktop("kde")
        );
        assert!(!SessionFacts::default().names_desktop("kde"));
    }
    #[test]
    fn x11_detection_uses_session_type_and_display_fallback() {
        assert!(
            SessionFacts::default()
                .with_session_type(Some("X11"))
                .is_x11()
        );
        assert!(
            SessionFacts::default()
                .with_session_type(Some("tty"))
                .with_display(Some(":0"))
                .is_x11()
        );
        assert!(SessionFacts::default().with_display(Some(":0")).is_x11());
        assert!(
            !SessionFacts::default()
                .with_session_type(Some("wayland"))
                .with_display(Some(":0"))
                .is_x11()
        );
        assert!(
            !SessionFacts::default()
                .with_session_type(Some("tty"))
                .is_x11()
        );
    }

    #[test]
    fn macos_detection_reads_the_session_type_or_desktop_and_ignores_the_display() {
        let facts = SessionFacts::default();
        assert!(facts.with_session_type(Some("macOS")).is_macos());
        assert!(facts.with_session_type(Some("darwin")).is_macos());
        assert!(facts.with_desktop(Some("macOS")).is_macos());
        assert!(!facts.with_display(Some(":0")).is_macos());
        assert!(!facts.with_session_type(Some("x11")).is_macos());
        assert!(!facts.is_macos());
    }

    #[test]
    fn kwin_serving_requires_a_kde_wayland_session() {
        let kde = SessionFacts::default().with_desktop(Some("Ubuntu:KDE"));
        let kde_wayland = kde.with_session_type(Some("WAYLAND"));
        assert!(kde_wayland.serves_kwin());
        assert!(!kde.with_display(Some(":0")).serves_kwin());
        assert!(!kde.with_session_type(Some("X11")).serves_kwin());
        assert!(!kde_wayland.with_desktop(Some("KDEX")).serves_kwin());
        assert!(!kde_wayland.with_desktop(None).serves_kwin());
    }

    #[test]
    fn aqua_and_xfwm_serving_vary_the_desktop_identity_and_the_display_independently() {
        // A macOS build with no desktop identity is Aqua even when the neutral predicate
        // is false; a named foreign desktop is not.
        let bare = SessionFacts::default().with_session_type(Some("tty"));
        assert!(!bare.is_macos());
        assert!(bare.serves_aqua(true));
        assert!(!bare.serves_aqua(false));
        assert!(
            !SessionFacts::default()
                .with_desktop(Some("KDE"))
                .serves_aqua(true)
        );
        assert!(
            SessionFacts::default()
                .with_desktop(Some("macOS"))
                .serves_aqua(false)
        );

        // Xfwm4 needs an X11 session and an absent, empty or Xfce desktop identity.
        let display = SessionFacts::default().with_display(Some(":0"));
        assert!(display.serves_xfwm());
        assert!(display.with_desktop(Some("")).serves_xfwm());
        assert!(display.with_desktop(Some("xfce:ubuntu")).serves_xfwm());
        assert!(!display.with_desktop(Some("KDE")).serves_xfwm());
        assert!(
            !SessionFacts::default()
                .with_desktop(Some("XFCE"))
                .serves_xfwm()
        );
    }
}

#[cfg(test)]
mod drift_tests {
    use super::*;

    #[test]
    fn a_drifted_component_degrades_the_operations_it_serves() {
        let operations = OperationSet::default().with(BackendOperation::WindowMove);
        let drifted = DegradedReason::IntegrationDrifted {
            kind: crate::IntegrationKind::ShellExtension,
        };
        assert_eq!(
            Probe::available_with(operations, Some(drifted.clone())),
            Probe::available_degraded(operations, [(BackendOperation::WindowMove, drifted)])
        );
        assert_eq!(
            Probe::available_with(operations, None),
            Probe::available(operations)
        );
    }
}
