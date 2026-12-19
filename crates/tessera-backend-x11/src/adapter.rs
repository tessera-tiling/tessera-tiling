// SPDX-License-Identifier: GPL-3.0-or-later
//! The Xfwm4 backend factory: the probe and the sessions it opens.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::{cell::RefCell, collections::HashMap};

use tessera_backend::capabilities::{OutputEnumerationGate, output_enumeration_gate};
use tessera_backend::operation::{OperationId, OperationTrace};
use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, BackendRegistry, BackendSlug, DegradedReason,
    Probe, SessionDriver, SessionFacts, UnavailableReason,
};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::xkb::{
    ConnectionExt as XkbExt, EventType, ID, MapPart, SelectEventsAux, SelectEventsAuxStateNotify,
    StatePart,
};
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as XprotoExt, EventMask};
use x11rb::rust_connection::RustConnection;

use crate::error::protocol_error;
use crate::session::{SessionInner, SessionOptions, Xfwm4Session};
use crate::xfwm4::debug;
use crate::xfwm4::ewmh::{self, Atoms};
use crate::xfwm4::{LOGICAL_MONITORS_RANDR, PHYSICAL_OUTPUTS_RANDR, randr, randr_version};
use std::os::fd::AsFd;

use x11rb::protocol::xinput::{self, ConnectionExt as XinputConnectionExt, XIEventMask};

#[derive(Clone, Copy, Debug, Default)]
pub struct Xfwm4BackendFactory;

impl BackendFactory for Xfwm4BackendFactory {
    fn id(&self) -> BackendSlug {
        XFWM4_SLUG
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["x11", "xfce", "xfwm"]
    }

    fn support_tier(&self) -> tessera_backend::SupportTier {
        tessera_backend::SupportTier::Verified
    }

    fn primary_identity_field(&self) -> tessera_core::IdentityField {
        tessera_core::IdentityField::WmClass
    }

    fn serves(&self, session: &SessionFacts<'_>) -> bool {
        let desktop_is_xfce = session.desktop.is_none_or(|desktop| desktop.is_empty())
            || session.names_desktop("xfce");
        desktop_is_xfce && session.is_x11()
    }

    fn probe(&self) -> Probe {
        let Ok((connection, screen)) = x11rb::connect(None) else {
            return Probe::unavailable(UnavailableReason::DisplayConnectionFailed);
        };
        let Some(root) = connection
            .setup()
            .roots
            .get(screen)
            .map(|screen| screen.root)
        else {
            return Probe::unavailable(UnavailableReason::DisplayScreenMissing);
        };
        let Ok(atoms) = Atoms::intern(&connection) else {
            return Probe::unavailable(UnavailableReason::ProtocolAtomsUnavailable);
        };
        match ewmh::read_wm_name(&connection, root, &atoms) {
            Ok(Some(name)) if name.eq_ignore_ascii_case("xfwm4") => {
                // RandR 1.5 logical monitors are preferred; 1.2-1.4 can still
                // enumerate physical outputs through the documented fallback.
                //
                // `WindowFullscreen` stays advertised: `Xfwm4Session::set_fullscreen`
                // performs it natively through `_NET_WM_STATE_FULLSCREEN`, which
                // xfwm4 honors. No output or input gate above removes it.
                let mut operations = crate::session::driver::xfwm4_operations();
                let mut degraded = Vec::new();
                let version = randr_version(&connection).ok();
                match output_enumeration_gate(
                    version,
                    LOGICAL_MONITORS_RANDR,
                    PHYSICAL_OUTPUTS_RANDR,
                ) {
                    OutputEnumerationGate::Logical => {}
                    OutputEnumerationGate::Fallback(reason) => {
                        degraded.push((BackendOperation::OutputEnumerate, reason.clone()));
                        degraded.push((BackendOperation::OutputGeometryRead, reason.clone()));
                        degraded.push((BackendOperation::OutputObserve, reason));
                    }
                    OutputEnumerationGate::Refused => {
                        operations = operations
                            .without(BackendOperation::OutputEnumerate)
                            .without(BackendOperation::OutputGeometryRead)
                            .without(BackendOperation::OutputObserve);
                    }
                }
                if !binary_available("xfconf-query") {
                    degraded.push((
                        BackendOperation::GlobalHotkeyRegister,
                        DegradedReason::ShortcutInventoryUnreadable,
                    ));
                }
                // XInput 2 raw releases end a drag; without them the drop is polled.
                if !xinput_raw_release_available(&connection) {
                    degraded.push((BackendOperation::WindowMove, DegradedReason::DragDropPolled));
                    degraded.push((
                        BackendOperation::WindowResize,
                        DegradedReason::DragDropPolled,
                    ));
                }
                // Shortcuts are declared: the session grabs them on the root
                // window (`XGrabKey`) and reads the XFCE shortcut inventory
                // (`xfconf-query`, channel `xfce4-keyboard-shortcuts`) so an
                // occupied chord is reported, never stolen.
                if degraded.is_empty() {
                    Probe::available(operations)
                } else {
                    Probe::available_degraded(operations, degraded)
                }
            }
            Ok(Some(name)) => Probe::unavailable(UnavailableReason::WrongWindowManager {
                expected: "Xfwm4",
                found: name,
            }),
            Ok(None) => Probe::unavailable(UnavailableReason::WindowManagerCheckAbsent),
            Err(error) => Probe::unavailable(UnavailableReason::WindowManagerQueryFailed {
                detail: error.to_string(),
            }),
        }
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(open_session(probe, SessionOptions::default())?))
    }

    /// Opens a read-only session for the diagnostic dumps.
    ///
    /// It skips the probe on purpose: a dump must work even where no window
    /// manager owns the display.
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(debug::InspectionSession::connect()?))
    }
}

/// Whether the server speaks XInput 2.0 or later, which raw releases need.
fn xinput_raw_release_available(connection: &RustConnection) -> bool {
    connection
        .xinput_xi_query_version(2, 0)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .is_some_and(|reply| reply.major_version >= 2)
}

/// Whether the probe degraded window drags to a polled drop.
fn drag_release_polled(probe: &Probe) -> bool {
    probe
        .degraded_operations()
        .iter()
        .any(|(_, reason)| matches!(reason, DegradedReason::DragDropPolled))
}

/// Opens a session configured with injectable runtime `options`.
pub(crate) fn open_session(
    probe: &Probe,
    options: SessionOptions,
) -> Result<Xfwm4Session, BackendError> {
    if let Some(reason) = probe.reason() {
        return Err(BackendError::UnavailableBackend {
            id: XFWM4_SLUG,
            reason: reason.clone(),
        });
    }
    let (connection, screen) = x11rb::connect(None).map_err(protocol_error(
        tessera_backend::BackendOperation::WindowObserve,
    ))?;
    let root = connection
        .setup()
        .roots
        .get(screen)
        .ok_or_else(|| BackendError::malformed("X11 setup", "screen index is invalid"))?
        .root;
    let atoms = Atoms::intern(&connection)?;
    // change_window_attributes is the x11rb 0.14 selection API. Never
    // include SUBSTRUCTURE_REDIRECT; see module safety argument above.
    connection
        .change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new()
                // STRUCTURE_NOTIFY delivers the root `ConfigureNotify` that
                // `xrandr --setmonitor`/`--delmonitor` send instead of a RandR
                // event (xserver 21.1 `randr/rrmonitor.c:712-714`, `:739-741`).
                .event_mask(
                    EventMask::PROPERTY_CHANGE
                        | EventMask::SUBSTRUCTURE_NOTIFY
                        | EventMask::STRUCTURE_NOTIFY,
                ),
        )
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowObserve,
        ))?
        .check()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowObserve,
        ))?;
    // The RandR events are what invalidates the output cache: a session
    // that could not select them reads the outputs on every tick.
    let randr_selection = connection
        .randr_select_input(
            root,
            x11rb::protocol::randr::NotifyMask::SCREEN_CHANGE
                | x11rb::protocol::randr::NotifyMask::CRTC_CHANGE
                | x11rb::protocol::randr::NotifyMask::OUTPUT_CHANGE
                | x11rb::protocol::randr::NotifyMask::OUTPUT_PROPERTY,
        )
        .map_err(protocol_error(
            tessera_backend::BackendOperation::OutputObserve,
        ))
        .and_then(|cookie| {
            cookie.check().map_err(protocol_error(
                tessera_backend::BackendOperation::OutputObserve,
            ))
        });
    // XKB group changes reach clients only as XkbStateNotify once the
    // extension is negotiated and the group-state detail is selected; without
    // this a layout switch is invisible and KeyboardLayoutChanged never fires.
    // StateNotify is selected for GROUP_STATE alone, so modifier and pointer
    // button changes do not wake the connection. MapNotify selects every
    // keymap component, so a keymap edit without a group change is reported
    // as well.
    let xkb_supported = connection
        .xkb_use_extension(1, 0)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?
        .reply()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?
        .supported;
    if !xkb_supported {
        return Err(BackendError::fault(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            tessera_backend::FaultKind::Unavailable,
            "the X server reports no XKB extension",
        ));
    }
    let map_components = MapPart::KEY_TYPES
        | MapPart::KEY_SYMS
        | MapPart::MODIFIER_MAP
        | MapPart::EXPLICIT_COMPONENTS
        | MapPart::KEY_ACTIONS
        | MapPart::KEY_BEHAVIORS
        | MapPart::VIRTUAL_MODS
        | MapPart::VIRTUAL_MOD_MAP;
    let group_state = SelectEventsAux::new().state_notify(SelectEventsAuxStateNotify {
        affect_state: StatePart::GROUP_STATE,
        state_details: StatePart::GROUP_STATE,
    });
    connection
        .xkb_select_events(
            u16::from(ID::USE_CORE_KBD),
            EventType::default(),
            EventType::NEW_KEYBOARD_NOTIFY | EventType::MAP_NOTIFY,
            map_components,
            map_components,
            &group_state,
        )
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?
        .check()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?;
    let clock = Arc::clone(&options.clock);
    let shortcut_worker = Arc::new(
        crate::hotkeys::ShortcutWorker::with_ports(
            connection.stream().as_fd(),
            Arc::clone(&clock),
            Arc::clone(&options.shortcut_inventory),
            Arc::clone(&options.shortcut_spawner),
        )
        .map_err(|err| {
            BackendError::fault(
                tessera_backend::BackendOperation::GlobalHotkeyRegister,
                tessera_backend::FaultKind::Internal,
                err.to_string(),
            )
        })?,
    );
    // Raw button releases end a window drag; without them the drag is polled.
    let drag_polled = drag_release_polled(probe);
    if !drag_polled {
        connection
            .xinput_xi_select_events(
                root,
                &[xinput::EventMask {
                    // All master devices: the release may come from any pointer.
                    deviceid: 1,
                    mask: vec![XIEventMask::RAW_BUTTON_RELEASE],
                }],
            )
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowObserve,
            ))?
            .check()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowObserve,
            ))?;
    }
    let session = Xfwm4Session {
        connection,
        root,
        atoms,
        clock,
        outputs_enabled: probe
            .operations()
            .contains(BackendOperation::OutputEnumerate),
        atom_names: RefCell::new(HashMap::new()),
        peeked: RefCell::new(None),
        operation_trace: RefCell::new(OperationTrace::new()),
        next_operation_id: AtomicU64::new(OperationId::FIRST.0),
        inner: RefCell::new(SessionInner::with_read_cache_refresh(
            options.read_cache_refresh,
        )),
        shortcut_worker,
        observer: options.observer,
    };
    session.inner.borrow_mut().outputs = randr::OutputCache::for_selection(randr_selection);
    // The baseline of the restart watch: the window manager that runs now.
    if let Some(check) = ewmh::read_wm_check(&session.connection, session.root, &session.atoms)? {
        session.inner.borrow_mut().wm_check.observe(check);
    }
    session.inner.borrow_mut().drag_polled = drag_polled;
    // Subscribe before returning: lifecycle notifications must not depend
    // on the caller remembering to take an initial snapshot.
    session.refresh_window_events()?;
    Ok(session)
}

fn binary_available(program: &str) -> bool {
    std::process::Command::new(program)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}

/// The slug of the Xfwm4 adapter.
pub const XFWM4_SLUG: BackendSlug = BackendSlug::new("xfwm4");

static FACTORY: Xfwm4BackendFactory = Xfwm4BackendFactory;

pub fn registry() -> BackendRegistry {
    BackendRegistry::new().register(&FACTORY)
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    use tessera_backend::registry::SupportTier;

    #[test]
    fn factory_declares_x11_aliases_tier_and_wm_class() {
        let factory = Xfwm4BackendFactory;
        assert!(factory.aliases().contains(&"x11"));
        assert!(factory.aliases().contains(&"xfce"));
        assert_eq!(factory.support_tier(), SupportTier::Verified);
        assert_eq!(
            factory.primary_identity_field(),
            tessera_core::IdentityField::WmClass
        );
    }
}
