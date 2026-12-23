// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless window, application, and environment inspection.
//!
//! These routines back `tessera debug windows`, `tessera debug apps`, and
//! `tessera --debug-info`. They connect to the X server as an ordinary client,
//! read properties, and never select events, claim a manager selection, or
//! touch GTK, so they run in CI shells and bug-report scripts.
//!
//! The I/O layer is generic over [`x11rb::connection::Connection`] and only
//! gathers raw facts ([`RawWindow`]). Every decision (manageability, floating,
//! title redaction, application grouping) is a pure function over those facts
//! and is unit-tested without an X server.
//!
//! Malformed optional properties of one client are treated as absent: a
//! diagnostic dump must survive the odd client that publishes garbage. A
//! client that vanishes while it is being read is skipped, mirroring the
//! session inventory in the parent module.

use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendOperation, EnvironmentDebugInfo, FrameExtents,
    InspectionFacet, InspectionRequest, InspectionScope, MonitorDebugInfo, OperationSet,
    SessionDriver, Snapshot, UnsupportedReason, WindowDebugInfo, WindowState, WindowType,
    unsupported_operation,
};
use tessera_core::geometry::Rect;
use tessera_core::inspection::group_apps;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::{self, Observed, ParentRelation, Unobserved, WindowMembership};
use tessera_core::rules::{WindowRuleSet, placement_class_under_rules};
use x11rb::connection::Connection;
use x11rb::errors::ConnectionError;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Window};

use x11rb::rust_connection::RustConnection;

use crate::error::protocol_error;
use crate::error::window_failure;
use crate::xfwm4::ewmh::{
    self, NET_ACTIVE_WINDOW, NET_CURRENT_DESKTOP, NET_NUMBER_OF_DESKTOPS, NET_SUPPORTING_WM_CHECK,
    NET_WM_DESKTOP,
};
use crate::xfwm4::ewmh::{Atoms, Property, PropertySource};
use crate::xfwm4::has_logical_monitors;

/// Raw facts about one client, before any policy is applied.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawWindow {
    pub id: u32,
    pub title: String,
    pub instance: String,
    pub class: String,
    pub frame: Rect,
    /// `_NET_FRAME_EXTENTS`, `None` when absent or malformed.
    pub extents: Option<FrameExtents>,
    /// Client area size in pixels (what the small-window rule compares).
    pub client_size: (u32, u32),
    pub types: Vec<WindowType>,
    pub state: WindowState,
    /// `WM_TRANSIENT_FOR` ([`ewmh::parse_transient_for`]).
    pub parent: ParentRelation,
    pub desktop: Option<u32>,
    /// `_NET_WM_PID`, the process the client says owns the window.
    pub pid: Option<u32>,
}

/// Applies the manageable-window and floating rules to raw facts.
pub fn describe_window(
    raw: &RawWindow,
    rules: &WindowRuleSet,
    redact_titles: bool,
) -> WindowDebugInfo {
    // Same evaluator as the session inventory: managed ⇔ no reason.
    let unmanaged_reason = ewmh::unmanaged_reason_for(
        &raw.types,
        &raw.state,
        raw.parent.is_transient(),
        raw.class == ewmh::XFCE_PANEL_CLASS,
    );
    let is_managed = unmanaged_reason.is_none();
    let mut snapshot = observed::Window::new(
        WindowId::new(u64::from(raw.id)),
        OutputId::new(0),
        WorkspaceId::new(raw.desktop.unwrap_or(0)),
    );
    snapshot.observed.frame = Some(raw.frame);
    snapshot.observed.client = tessera_core::geometry::Rect::new(
        raw.frame.x(),
        raw.frame.y(),
        raw.client_size.0,
        raw.client_size.1,
    );
    snapshot.observed.identity.instance = raw.instance.as_str().into();
    snapshot.observed.identity.class = raw.class.as_str().into();
    snapshot.observed.identity.class_field = tessera_core::IdentityField::WmClass;
    snapshot.observed.minimized = raw.state.iconic;
    snapshot.observed.off_space = raw.state.off_space;
    if raw.state.sticky.is_known_true() {
        snapshot.observed.membership = WindowMembership::All;
    }
    snapshot.observed.fullscreen = raw.state.fullscreen;
    snapshot.observed.maximized = raw.state.maximized;
    snapshot.observed.parent = raw.parent;
    snapshot.observed.modal = raw.state.modal;
    snapshot.observed.fixed_size = raw.state.fixed_size;
    let mut info = WindowDebugInfo {
        id: u64::from(raw.id),
        title: raw.title.clone(),
        app_name: if raw.class.is_empty() {
            raw.instance.clone()
        } else {
            raw.class.clone()
        },
        application_instance: raw.instance.clone(),
        frame: raw.frame,
        frame_extents: raw.extents,
        is_managed,
        unmanaged_reason,
        placement: placement_class_under_rules(&snapshot, rules, None),
        fullscreen: snapshot.observed.fullscreen,
        pid: raw.pid,
    };
    info.apply_redaction(redact_titles);
    info
}

/// Splits `WM_CLASS` (`instance NUL class NUL`) of property type `type_` into
/// `(instance, class)`.
pub fn parse_wm_class(type_: Atom, bytes: &[u8]) -> (String, String) {
    let mut parts = bytes.split(|byte| *byte == 0);
    let mut next = || {
        parts
            .next()
            .map(|part| ewmh::parse_property_text(type_, part))
            .unwrap_or_default()
    };
    let instance = next();
    let class = next();
    (instance, class)
}

/// A read-only X11 session for the headless diagnostic dumps.
///
/// It connects as an ordinary client: it never selects events, claims a
/// manager selection, or touches GTK, so it works where no window manager
/// owns the display.
pub struct InspectionSession {
    connection: x11rb::rust_connection::RustConnection,
    /// The root of the screen `DISPLAY` names, as the session reads it.
    root: Window,
}

impl InspectionSession {
    /// Connects to the X server named by `DISPLAY`.
    pub fn connect() -> Result<Self, BackendError> {
        let (connection, screen) = x11rb::connect(None).map_err(protocol_error(
            tessera_backend::BackendOperation::WindowObserve,
        ))?;
        let root = screen_root(&connection.setup().roots, screen)
            .ok_or_else(|| BackendError::malformed("X11 setup", "screen index is invalid"))?;
        Ok(Self { connection, root })
    }
}

/// The root of the screen `DISPLAY` names, never the first root of the server.
///
/// A display names a screen as `:N.screen`; every screen has its own root, so
/// the index selects which root the inspection reads.
fn screen_root(roots: &[x11rb::protocol::xproto::Screen], screen: usize) -> Option<Window> {
    roots.get(screen).map(|root| root.root)
}

#[cfg(test)]
mod screen_index_tests {
    use super::screen_root;
    use x11rb::protocol::xproto::Screen;

    #[test]
    fn the_inspection_reads_the_screen_the_display_names() {
        let first = Screen {
            root: 0x100,
            ..Screen::default()
        };
        let second = Screen {
            root: 0x200,
            ..Screen::default()
        };
        let roots = vec![first, second];

        assert_eq!(screen_root(&roots, 0), Some(0x100));
        assert_eq!(screen_root(&roots, 1), Some(0x200));
        assert_eq!(screen_root(&roots, 2), None);
    }
}

impl SessionDriver for InspectionSession {
    // Inspection describes the X11 tiling adapter even though this session is read-only.
    fn reports_mouse_resize(&self) -> bool {
        true
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(unsupported_operation(
            BackendOperation::WindowEnumerate,
            UnsupportedReason::InspectionSessionReadOnly,
        ))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn session_operations(&self) -> OperationSet {
        OperationSet::empty()
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        Some(self)
    }

    /// This session reports no coordinates (`snapshot` always fails), so the
    /// space is declared deliberately, as the X11 adapter's own: `Root`.
    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

/// The inspection facet of a session that holds a `connection` and the
/// `root` of its screen: the read-only session and the Xfwm4 session answer
/// the dumps the same way.
macro_rules! inspection_facet {
    ($session:ty) => {
        impl InspectionFacet for $session {
            fn windows(
                &self,
                request: InspectionRequest,
                rules: &WindowRuleSet,
            ) -> Result<Vec<WindowDebugInfo>, BackendError> {
                inspect_windows_with_rules(
                    &self.connection,
                    self.root,
                    request.scope.includes_unmanaged(),
                    request.titles.is_redacted(),
                    rules,
                )
            }

            fn apps(
                &self,
                scope: InspectionScope,
                rules: &WindowRuleSet,
            ) -> Result<Vec<AppDebugInfo>, BackendError> {
                inspect_apps_with_rules(
                    &self.connection,
                    self.root,
                    scope.includes_unmanaged(),
                    rules,
                )
            }

            fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
                inspect_environment(&self.connection, self.root)
            }
        }
    };
}

inspection_facet!(InspectionSession);
inspection_facet!(crate::session::Xfwm4Session);

/// Inspects every client in `_NET_CLIENT_LIST` with the user's window rules, so `placement`
/// applies them: at the client size read now, where the running controller judges the
/// size a window has on its own (see `WindowDebugInfo::placement`).
pub fn inspect_windows_with_rules(
    connection: &RustConnection,
    root: Window,
    include_unmanaged: bool,
    redact_titles: bool,
    rules: &WindowRuleSet,
) -> Result<Vec<WindowDebugInfo>, BackendError> {
    let atoms = Atoms::intern(connection)?;
    let mut windows = Vec::new();
    for client in ewmh::read_client_list(connection, root, &atoms)? {
        let Ok(client) = u32::try_from(client.raw()) else {
            continue;
        };
        let raw = match read_raw_window(connection, root, client, &atoms) {
            Ok(raw) => raw,
            Err(BackendError::WindowGone { .. }) => continue,
            Err(error) => return Err(error),
        };
        let Some(raw) = raw else { continue };
        let info = describe_window(&raw, rules, redact_titles);
        if include_unmanaged || info.is_managed {
            windows.push(info);
        }
    }
    Ok(windows)
}

/// Groups the inspected windows into applications, with the user's window rules.
pub fn inspect_apps_with_rules(
    connection: &RustConnection,
    root: Window,
    include_unmanaged: bool,
    rules: &WindowRuleSet,
) -> Result<Vec<AppDebugInfo>, BackendError> {
    // Titles are irrelevant to grouping, so always redact them.
    inspect_windows_with_rules(connection, root, include_unmanaged, true, rules).map(|windows| {
        group_apps(
            windows
                .iter()
                .map(|w| (w.id, w.app_name.as_str(), w.app_name.as_str())),
        )
    })
}

/// Reads the window manager, desktops, active window, and RandR monitors.
pub fn inspect_environment(
    connection: &RustConnection,
    root: Window,
) -> Result<EnvironmentDebugInfo, BackendError> {
    let atoms = Atoms::intern(connection)?;
    let source = Tolerant(connection);
    let read = |window: Window, atom: Atom| source.property(window, atom);

    let window_manager = match read(root, atoms.net_supporting_wm_check)? {
        Some(property) => match ewmh::parse_cardinal(NET_SUPPORTING_WM_CHECK, &property.bytes) {
            Ok(check) if check != 0 => {
                read(check, atoms.net_wm_name)?.map(|property| ewmh::parse_text(&property.bytes))
            }
            _ => None,
        },
        None => None,
    };
    let cardinal = |atom: Atom, name: &'static str| -> Result<Option<u32>, BackendError> {
        Ok(read(root, atom)?.and_then(|property| ewmh::parse_cardinal(name, &property.bytes).ok()))
    };
    let active_window = read(root, atoms.net_active_window)?
        .and_then(|property| ewmh::parse_active_window(NET_ACTIVE_WINDOW, &property.bytes).ok())
        .flatten()
        .map(|window| window.raw());
    let desktop_names = read(root, atoms.net_desktop_names)?
        .map(|property| ewmh::parse_desktop_names(&property.bytes))
        .unwrap_or_default();

    Ok(EnvironmentDebugInfo {
        window_manager,
        current_desktop: cardinal(atoms.net_current_desktop, NET_CURRENT_DESKTOP)?,
        desktop_count: cardinal(atoms.net_number_of_desktops, NET_NUMBER_OF_DESKTOPS)?.unwrap_or(1),
        desktop_names,
        details: Vec::new(),
        active_window,
        monitors: read_monitors(connection, root)?,
    })
}

/// The connection, with a malformed property read as absent: a dump must
/// survive the odd client that publishes garbage, so one bad property never
/// fails it. A destroyed window ([`BackendError::WindowGone`]) also reaches the
/// caller, which skips that client; any other refusal fails the dump, which
/// never lists a client as absent because the read failed.
struct Tolerant<'a>(&'a RustConnection);

impl PropertySource for Tolerant<'_> {
    fn property(&self, window: Window, property: Atom) -> Result<Option<Property>, BackendError> {
        match ewmh::read_property(self.0, window, property) {
            Err(BackendError::Malformed { .. }) => Ok(None),
            other => other,
        }
    }

    fn atom_name(&self, atom: Atom) -> Result<String, BackendError> {
        self.0.atom_name(atom)
    }

    fn window_type_name(&self, atom: Atom) -> Result<String, BackendError> {
        self.0.window_type_name(atom)
    }
}

/// A malformed value as its default, for the fields a dump tolerates.
fn malformed_as_default<T: Default>(result: Result<T, BackendError>) -> Result<T, BackendError> {
    match result {
        Err(BackendError::Malformed { .. }) => Ok(T::default()),
        other => other,
    }
}

fn read_raw_window(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atoms: &Atoms,
) -> Result<Option<RawWindow>, BackendError> {
    let source = Tolerant(connection);
    let read = |property: Atom| source.property(window, property);
    let title = match read(atoms.net_wm_name)? {
        Some(property) => ewmh::parse_property_text(property.type_, &property.bytes),
        None => read(AtomEnum::WM_NAME.into())?
            .map(|property| ewmh::parse_property_text(property.type_, &property.bytes))
            .unwrap_or_default(),
    };
    let (instance, class) = read(atoms.wm_class)?
        .map(|property| parse_wm_class(property.type_, &property.bytes))
        .unwrap_or_default();

    // The inspection is tolerant: a malformed property reads as absent.
    let net_wm_state = read(atoms.net_wm_state)?
        .and_then(|property| ewmh::parse_net_wm_state(&property.bytes, &atoms.table()).ok());
    let icccm_iconic =
        read(atoms.wm_state)?.and_then(|property| ewmh::parse_icccm_iconic(&property.bytes).ok());
    let fixed_size = match read(atoms.wm_normal_hints)? {
        Some(property) if property.format == 32 => {
            ewmh::parse_normal_hints_fixed_size(&property.bytes)
                .ok()
                .map_or(Observed::Unknown(Unobserved::Unread), Observed::Known)
        }
        Some(_) => Observed::Unknown(Unobserved::Unread),
        None => Observed::Known(false),
    };
    let desktop = read(atoms.net_wm_desktop)?
        .and_then(|property| ewmh::parse_cardinal(NET_WM_DESKTOP, &property.bytes).ok());
    let current = source
        .property(root, atoms.net_current_desktop)?
        .and_then(|property| ewmh::parse_cardinal(NET_CURRENT_DESKTOP, &property.bytes).ok());
    let state = ewmh::window_state(net_wm_state, icccm_iconic, fixed_size, desktop, current);

    let parent = ewmh::parse_transient_for(
        read(atoms.wm_transient_for)?
            .as_ref()
            .map(|property| property.bytes.as_slice()),
    );
    let types = malformed_as_default(ewmh::read_window_types(&source, window, atoms))?;
    let pid = read(atoms.net_wm_pid)?
        .and_then(|property| ewmh::parse_cardinal("_NET_WM_PID", &property.bytes).ok());
    // Absent or malformed extents are unknown, not zero, and are
    // reported so; only the frame, which needs a number, counts them as zero.
    let extents = read(atoms.net_frame_extents)?
        .and_then(|property| ewmh::parse_frame_extents(&property.bytes).ok());
    // The same frame the tiler places: client-side shadows excluded.
    let shape = ewmh::FrameShape {
        decorations: extents.unwrap_or_default(),
        client_side: read(atoms.gtk_frame_extents)?.and_then(|property| {
            ewmh::gtk_frame_extents(property.type_, property.format, &property.bytes)
        }),
    };

    let geometry = connection
        .get_geometry(window)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowGeometryRead,
        ))?
        .reply()
        .map_err(|error| {
            window_failure(
                window,
                tessera_backend::BackendOperation::WindowGeometryRead,
                error,
            )
        })?;
    let origin = connection
        .translate_coordinates(window, root, 0, 0)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowGeometryRead,
        ))?
        .reply()
        .map_err(|error| {
            window_failure(
                window,
                tessera_backend::BackendOperation::WindowGeometryRead,
                error,
            )
        })?;
    let client = Rect::new(
        i32::from(origin.dst_x),
        i32::from(origin.dst_y),
        u32::from(geometry.width).max(1),
        u32::from(geometry.height).max(1),
    );
    let Some(client) = client else {
        return Ok(None);
    };
    let frame = shape.frame_of(client).unwrap_or(client);

    Ok(Some(RawWindow {
        id: window,
        title,
        instance,
        class,
        frame,
        extents,
        client_size: (client.width(), client.height()),
        types,
        state,
        parent,
        desktop,
        pid,
    }))
}

/// Runs `query` only on a server with RandR 1.5 logical monitors. An older
/// server (or one without RandR, `None`) answers `GetMonitors` with BadRequest,
/// and the dump lists no monitors rather than failing; a failed `query` on a
/// capable server still propagates.
fn monitors_when_supported(
    version: Option<(u32, u32)>,
    query: impl FnOnce() -> Result<Vec<MonitorDebugInfo>, BackendError>,
) -> Result<Vec<MonitorDebugInfo>, BackendError> {
    match version {
        Some(version) if has_logical_monitors(version) => query(),
        _ => Ok(Vec::new()),
    }
}

fn read_monitors(
    connection: &RustConnection,
    root: Window,
) -> Result<Vec<MonitorDebugInfo>, BackendError> {
    let version = match connection.randr_query_version(1, 5) {
        Ok(cookie) => {
            let reply = cookie.reply().map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?;
            Some((reply.major_version, reply.minor_version))
        }
        Err(ConnectionError::UnsupportedExtension) => None,
        Err(error) => {
            return Err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            )(error));
        }
    };
    monitors_when_supported(version, || {
        let reply = connection
            .randr_get_monitors(root, true)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?;
        let mut monitors = Vec::new();
        for monitor in reply.monitors {
            let name = connection.atom_name(monitor.name)?;
            let Some(frame) = Rect::new(
                i32::from(monitor.x),
                i32::from(monitor.y),
                u32::from(monitor.width),
                u32::from(monitor.height),
            ) else {
                continue;
            };
            monitors.push(MonitorDebugInfo {
                name,
                primary: monitor.primary,
                frame,
            });
        }
        Ok(monitors)
    })
}

#[cfg(test)]
mod monitor_gate_tests {
    use super::{MonitorDebugInfo, monitors_when_supported};
    use tessera_backend::BackendError;

    #[test]
    fn a_server_below_randr_1_5_dumps_no_monitors_without_asking() {
        for version in [(1, 2), (1, 4)] {
            let monitors = monitors_when_supported(Some(version), || {
                panic!("GetMonitors must not be sent below RandR 1.5")
            });
            assert!(matches!(monitors, Ok(list) if list.is_empty()));
        }
        assert!(monitors_when_supported(None, || panic!("no RandR")).is_ok());
    }

    #[test]
    fn a_logical_monitor_server_is_asked_and_its_failure_propagates() {
        let listed: Vec<MonitorDebugInfo> = Vec::new();
        assert!(monitors_when_supported(Some((1, 5)), || Ok(listed)).is_ok());
        let failed = monitors_when_supported(Some((1, 5)), || {
            Err(BackendError::protocol(
                tessera_backend::BackendOperation::OutputEnumerate,
                "io",
            ))
        });
        assert!(failed.is_err());
    }
}
