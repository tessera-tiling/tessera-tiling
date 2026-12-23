// SPDX-License-Identifier: GPL-3.0-or-later
//! The output facet: RandR monitors, the output cache and the work areas.

use super::*;
use tessera_backend::facets::WorkAreaSource;
use tessera_core::geometry::{RationalScale, Rotation};

/// Whether `event` can change the outputs the session caches.
///
/// RandR notifications cover the mode, CRTC, output and property changes, but
/// of the properties only `edid` (the one the monitor identity reads) counts:
/// another one, such as a backlight level, would cost a hardware probe per
/// change for nothing. A custom monitor (`xrandr --setmonitor`/`--delmonitor`)
/// sends no RandR event, only a core `ConfigureNotify` on the root window
/// (xserver 21.1 `randr/rrmonitor.c:712-714`, `:739-741`).
pub fn changes_outputs(
    event: &x11rb::protocol::Event,
    root: Window,
    edid: x11rb::protocol::xproto::Atom,
) -> bool {
    use x11rb::protocol::Event as X11Event;
    use x11rb::protocol::randr::Notify;
    match event {
        X11Event::RandrNotify(notify) if notify.sub_code == Notify::OUTPUT_PROPERTY => {
            notify.u.as_op().atom == edid
        }
        X11Event::RandrNotify(_) | X11Event::RandrScreenChangeNotify(_) => true,
        X11Event::ConfigureNotify(configure) => configure.window == root,
        _ => false,
    }
}

/// Runs `f` on the output cache while it is out of the session state.
///
/// The cache leaves the session state for the read, like the event cache in
/// `events`: no session borrow is held while the server answers, and no RandR
/// event is decoded in between.
fn with_output_cache<R>(
    inner: &RefCell<SessionInner>,
    f: impl FnOnce(&mut randr::OutputCache) -> R,
) -> R {
    let mut cache = std::mem::take(&mut inner.borrow_mut().outputs);
    let result = f(&mut cache);
    inner.borrow_mut().outputs = cache;
    result
}

/// The cached monitors, or the ones `read` returns when nothing is cached for
/// the live `root`.
pub fn read_cached_monitors<E>(
    inner: &RefCell<SessionInner>,
    root: Rect,
    read: impl FnOnce() -> Result<Vec<randr::ObservedMonitor>, E>,
) -> Result<Vec<randr::ObservedMonitor>, E> {
    with_output_cache(inner, |cache| cache.monitors(root, read))
}

/// The cached rotations, or the ones `read` returns when nothing is cached for
/// the live `root`.
pub fn read_cached_rotations<E>(
    inner: &RefCell<SessionInner>,
    root: Rect,
    read: impl FnOnce() -> Result<Vec<(OutputId, Rotation)>, E>,
) -> Result<Vec<(OutputId, Rotation)>, E> {
    with_output_cache(inner, |cache| cache.rotations(root, read))
}

/// A connected output and the CRTC it drives, as `Xfwm4Session::connected_crtcs` reads them.
struct ConnectedCrtc {
    output: u32,
    connector: String,
    crtc: x11rb::protocol::randr::GetCrtcInfoReply,
    edid: Option<Vec<u8>>,
    size_mm: (u32, u32),
}

impl Xfwm4Session {
    fn observed_rotations(&self, root: Rect) -> Result<Vec<(OutputId, Rotation)>, BackendError> {
        let version = randr_version(&self.connection)?;
        let resources = self.screen_resources()?;
        let monitors = read_cached_monitors(&self.inner, root, || self.observed_monitors(root))?;
        let mut result = Vec::with_capacity(monitors.len());

        if has_logical_monitors(version) {
            for monitor in &monitors {
                let mut rotation = Rotation::Normal;
                for connector in monitor
                    .identity_connectors()
                    .chain(monitor.connectors.iter().map(String::as_str))
                {
                    if let Some(output_xid) = self.find_output_by_name(&resources, connector)? {
                        let info = self.output_info(output_xid, resources.config_timestamp)?;
                        if info.crtc != 0 {
                            let crtc = self
                                .connection
                                .randr_get_crtc_info(info.crtc, resources.config_timestamp)
                                .map_err(protocol_error(
                                    tessera_backend::BackendOperation::OutputGeometryRead,
                                ))?
                                .reply()
                                .map_err(protocol_error(
                                    tessera_backend::BackendOperation::OutputGeometryRead,
                                ))?;
                            rotation = randr::map_randr_rotation(crtc.rotation);
                            break;
                        }
                    }
                }
                result.push((monitor.identity.id(), rotation));
            }
        } else {
            for output in self.connected_crtcs(&resources)? {
                let identity = randr::identity_for_output(
                    &output.connector,
                    &output.connector,
                    output.edid.as_deref(),
                );
                result.push((
                    identity.id(),
                    randr::map_randr_rotation(output.crtc.rotation),
                ));
            }
        }
        Ok(result)
    }

    /// Every connected output that drives a CRTC, with that CRTC's state, its connector name and
    /// its EDID: the RandR < 1.5 read of one output per monitor.
    fn connected_crtcs(
        &self,
        resources: &x11rb::protocol::randr::GetScreenResourcesReply,
    ) -> Result<Vec<ConnectedCrtc>, BackendError> {
        let mut result = Vec::new();
        for &output in &resources.outputs {
            let info = self.output_info(output, resources.config_timestamp)?;
            if info.connection != x11rb::protocol::randr::Connection::CONNECTED || info.crtc == 0 {
                continue;
            }
            let crtc = self
                .connection
                .randr_get_crtc_info(info.crtc, resources.config_timestamp)
                .map_err(protocol_error(
                    tessera_backend::BackendOperation::OutputGeometryRead,
                ))?
                .reply()
                .map_err(protocol_error(
                    tessera_backend::BackendOperation::OutputGeometryRead,
                ))?;
            result.push(ConnectedCrtc {
                output,
                connector: String::from_utf8_lossy(&info.name).into_owned(),
                crtc,
                edid: randr::MonitorReads::edid(self, output)?,
                size_mm: (info.mm_width, info.mm_height),
            });
        }
        Ok(result)
    }

    fn find_output_by_name(
        &self,
        resources: &x11rb::protocol::randr::GetScreenResourcesReply,
        connector: &str,
    ) -> Result<Option<u32>, BackendError> {
        for &output in &resources.outputs {
            let info = self.output_info(output, resources.config_timestamp)?;
            if String::from_utf8_lossy(&info.name) == connector {
                return Ok(Some(output));
            }
        }
        Ok(None)
    }
}

impl Xfwm4Session {
    pub(crate) fn root_rect(&self) -> Result<Rect, BackendError> {
        if let Some(root) = self.inner.borrow().root_reads.geometry {
            return Ok(root);
        }
        if let Some(observer) = &self.observer {
            observer.on_root_read();
        }
        // setup is immutable and stale after a RandR resize.
        let screen = self
            .connection
            .get_geometry(self.root)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowGeometryRead,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowGeometryRead,
            ))?;
        let root = Rect::new(0, 0, u32::from(screen.width), u32::from(screen.height))
            .ok_or_else(|| BackendError::malformed("X11 screen", "screen has zero dimensions"))?;
        self.inner.borrow_mut().root_reads.geometry = Some(root);
        Ok(root)
    }
}

impl Xfwm4Session {
    pub(crate) fn output_snapshot(&self, root: Rect) -> Result<Vec<OutputInfo>, BackendError> {
        let monitors = read_cached_monitors(&self.inner, root, || self.observed_monitors(root));
        let mut inner = self.inner.borrow_mut();
        let monitors = monitors?;
        // The RandR monitors are already read for the snapshot, so the
        // built-in display is recognized here instead of costing another
        // round trip to the server.
        inner.builtin_output = randr::builtin_output(&monitors);
        Ok(monitors
            .into_iter()
            .map(|monitor| OutputInfo {
                identity: match &monitor.identity {
                    crate::xfwm4::randr::OutputIdentity::Edid {
                        manufacturer,
                        product,
                        serial,
                        ..
                    } => tessera_backend::MonitorIdentity::new(
                        manufacturer,
                        &product.to_string(),
                        &serial.to_string(),
                    ),
                    crate::xfwm4::randr::OutputIdentity::EdidWithoutSerial {
                        manufacturer,
                        product,
                        ..
                    } => tessera_backend::MonitorIdentity::new(
                        manufacturer,
                        &product.to_string(),
                        "",
                    ),
                    _ => None,
                },
                physical_size: monitor.physical_size(),
                output: monitor.identity.id(),
                // The RandR output name is the connector the X server exposes.
                connector: Some(monitor.name.clone()),
                name: monitor.name,
                frame: Rect::new(
                    monitor.geometry.x,
                    monitor.geometry.y,
                    monitor.geometry.width,
                    monitor.geometry.height,
                ),
                primary: monitor.primary,
                connected: true,
            })
            .collect())
    }

    /// The RandR monitors of this session, in the stable spatial order.
    ///
    /// The list is the single source of the output identities: the snapshot
    /// and the built-in display are both derived from it, so the identity of
    /// the embedded panel never drifts from the identity of the output it
    /// drives.
    fn observed_monitors(&self, root: Rect) -> Result<Vec<randr::ObservedMonitor>, BackendError> {
        let version = randr_version(&self.connection)?;
        if has_logical_monitors(version) {
            let monitors = self
                .connection
                .randr_get_monitors(self.root, true)
                .map_err(protocol_error(
                    tessera_backend::BackendOperation::OutputEnumerate,
                ))?
                .reply()
                .map_err(protocol_error(
                    tessera_backend::BackendOperation::OutputEnumerate,
                ))?;
            return randr::observe_monitors(&monitors.monitors, self);
        }
        // RandR <1.5: degraded one-output-per-monitor identity. Never use an
        // index; connector plus EDID remains stable under enumeration reorder.
        let resources = self.screen_resources()?;
        // A failed sub-read fails the read: a degraded list would be cached.
        let primary = self
            .connection
            .randr_get_output_primary(self.root)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?
            .output;
        let mut monitors = Vec::new();
        for output in self.connected_crtcs(&resources)? {
            let frame = Rect::new(
                i32::from(output.crtc.x),
                i32::from(output.crtc.y),
                u32::from(output.crtc.width),
                u32::from(output.crtc.height),
            )
            .and_then(|frame| frame.intersection(root));
            if let Some(monitor) = randr::monitor_for_output(
                &output.connector,
                output.edid.as_deref(),
                frame,
                primary == output.output,
                output.size_mm,
            ) {
                monitors.push(monitor);
            }
        }
        randr::order_monitors(&mut monitors);
        Ok(monitors)
    }
}

impl Xfwm4Session {
    fn dock_struts(&self) -> Result<Vec<ewmh::DockStrut>, BackendError> {
        // The type and the strut of every client are asked for on every call,
        // so they come from the same cache the inventory fills, forgotten by
        // the same events. The cache leaves the session state for the read.
        let cache = std::mem::take(&mut self.inner.borrow_mut().read_cache);
        let reader = batch::CachedReader::new(&self.connection, cache);
        let struts = self.dock_struts_from(&reader);
        self.inner.borrow_mut().read_cache = reader.into_cache();
        struts
    }

    fn dock_struts_from(
        &self,
        reader: &batch::CachedReader<'_, RustConnection>,
    ) -> Result<Vec<ewmh::DockStrut>, BackendError> {
        // Validate struts against the live root geometry. `setup` is stale
        // after a RandR resize, and xfwm4-4.20.0 re-validates every client
        // strut on screen resize (`src/client.c:4036`).
        let root = self.root_rect()?;
        let clients = self.client_list()?;
        collect_dock_struts(reader, self.root, root, &clients, &self.atoms)
    }
}

/// The struts of the docks among `clients`. A dock that vanished mid-read, or
/// whose frame cannot be measured anymore, is skipped: its strut would
/// otherwise apply to every monitor. Any other refusal propagates.
fn collect_dock_struts(
    reader: &(impl ewmh::PropertySource + ewmh::FrameSource),
    root_window: Window,
    root: Rect,
    clients: &[tessera_backend::WindowId],
    atoms: &Atoms,
) -> Result<Vec<ewmh::DockStrut>, BackendError> {
    let root_geometry = randr::MonitorGeometry::from(root);
    let mut struts = Vec::new();
    for id in clients {
        let Ok(window) = u32::try_from(id.raw()) else {
            continue;
        };
        match dock_strut(reader, root_window, root_geometry, window, atoms) {
            Ok(Some(dock)) => struts.push(dock),
            Ok(None) | Err(BackendError::WindowGone { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(struts)
}

fn dock_strut(
    reader: &(impl ewmh::PropertySource + ewmh::FrameSource),
    root_window: Window,
    root_geometry: randr::MonitorGeometry,
    window: Window,
    atoms: &Atoms,
) -> Result<Option<ewmh::DockStrut>, BackendError> {
    let Some(window_type) = reader.property(window, atoms.net_wm_window_type)? else {
        return Ok(None);
    };
    if window_type.format != 32 {
        return Ok(None);
    }
    let Ok(types) = ewmh::window_type_atoms(&window_type) else {
        return Ok(None);
    };
    if !types.contains(&atoms.net_wm_window_type_dock) {
        return Ok(None);
    }
    let partial = reader.property(window, atoms.net_wm_strut_partial)?;
    let legacy = if partial.is_none() {
        reader.property(window, atoms.net_wm_strut)?
    } else {
        None
    };
    let Some(strut) = ewmh::parse_dock_strut(
        partial.as_ref().map(|p| (p.bytes.as_slice(), p.format)),
        legacy.as_ref().map(|p| (p.bytes.as_slice(), p.format)),
        root_geometry,
    ) else {
        return Ok(None);
    };
    // `None` is a dock that went away; without its frame the strut would
    // inset every monitor.
    let Some(frame) = ewmh::client_frame(reader, reader, root_window, window, atoms)? else {
        return Ok(None);
    };
    Ok(Some(ewmh::DockStrut {
        strut,
        frame: Some(randr::MonitorGeometry::from(frame)),
    }))
}

/// The RandR 1.5 monitor sub-reads; each error propagates, so a degraded
/// monitor never reaches the output cache.
impl Xfwm4Session {
    /// `RRGetScreenResources` of the root: it polls the hardware.
    fn screen_resources(
        &self,
    ) -> Result<x11rb::protocol::randr::GetScreenResourcesReply, BackendError> {
        self.connection
            .randr_get_screen_resources(self.root)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))
    }

    /// `RRGetOutputInfo` of one output, as of `config_timestamp`.
    fn output_info(
        &self,
        output: u32,
        config_timestamp: u32,
    ) -> Result<x11rb::protocol::randr::GetOutputInfoReply, BackendError> {
        self.connection
            .randr_get_output_info(output, config_timestamp)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))
    }
}

impl randr::MonitorReads for Xfwm4Session {
    type Error = BackendError;

    fn atom_name(&self, atom: u32) -> Result<String, BackendError> {
        ewmh::PropertySource::atom_name(&self.connection, atom)
    }

    fn poll_outputs(&self) -> Result<u32, BackendError> {
        // Not `RRGetScreenResourcesCurrent`: this read polls the hardware, which
        // refreshes the EDID and connection state on drivers without hotplug
        // notification. It runs once per monitor read, and the output cache
        // makes that once per RandR change.
        Ok(self.screen_resources()?.config_timestamp)
    }

    fn output_name(&self, output: u32, config_timestamp: u32) -> Result<String, BackendError> {
        let info = self.output_info(output, config_timestamp)?;
        Ok(String::from_utf8_lossy(&info.name).into_owned())
    }

    fn edid(&self, output: u32) -> Result<Option<Vec<u8>>, BackendError> {
        let atom = self.atoms.edid;
        let reply = self
            .connection
            .randr_get_output_property(
                output,
                atom,
                x11rb::protocol::xproto::AtomEnum::ANY,
                0,
                128,
                false,
                true,
            )
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::OutputEnumerate,
            ))?;
        // No EDID property (type `None`) or a short one is an answer, not a failure.
        Ok(
            (reply.type_ != u32::from(x11rb::protocol::xproto::AtomEnum::NONE)
                && reply.format == 8
                && reply.data.len() >= 128)
                .then_some(reply.data),
        )
    }
}

impl OutputEnumeration for Xfwm4Session {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        self.output_snapshot(self.root_rect()?)
    }
}

impl OutputGeometry for Xfwm4Session {
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        let outputs = OutputEnumeration::outputs(self)?;
        let info = outputs
            .iter()
            .find(|info| info.output == output)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        let frame = info
            .frame
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        // xfwm4-4.20.0 computes `_NET_WORKAREA` from primary-monitor struts
        // only (`src/workspaces.c:547-583`). Read each dock's partial strut and
        // intersect its ranges with this output instead of reusing that global
        // primary-only rectangle.
        let root = self.root_rect()?;
        let reservations =
            ewmh::dock_reservations(&self.dock_struts()?, randr::MonitorGeometry::from(root));
        // Degenerate struts are discarded before this point (xfwm4-4.20.0
        // `clientValidateNetStrut`, `src/netwm.c:993-1028`), so the whole monitor
        // as the answer means the surviving struts really do consume it.
        Ok(tessera_core::geometry::work_area_or_frame(
            frame,
            root,
            &reservations,
        ))
    }

    // xfwm4-4.20.0 `clientConstrainPos` (`src/placement.c:548-563`) moves a
    // frame that overlaps a strut below it and keeps its height.
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::PlatformEnforcedReservation
    }

    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError> {
        let outputs = OutputEnumeration::outputs(self)?;
        if outputs.iter().any(|info| info.output == output) {
            Ok(RationalScale::ONE)
        } else {
            Err(tessera_backend::unknown_output(output))
        }
    }

    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError> {
        let root = self.root_rect()?;
        let rotations = read_cached_rotations(&self.inner, root, || self.observed_rotations(root))?;
        rotations
            .iter()
            .find(|(id, _)| *id == output)
            .map(|(_, rot)| *rot)
            .ok_or_else(|| tessera_backend::unknown_output(output))
    }
}

#[cfg(test)]
mod dock_strut_tests {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use tessera_backend::WindowId;

    const ROOT: Window = 1;

    fn gone(window: Window) -> BackendError {
        BackendError::WindowGone {
            window: WindowId::new(u64::from(window)),
        }
    }

    fn atoms() -> Atoms {
        Atoms {
            net_wm_window_type: 21,
            net_wm_window_type_dock: 22,
            net_wm_strut_partial: 19,
            net_wm_strut: 20,
            net_frame_extents: 12,
            gtk_frame_extents: 33,
            ..Atoms::default()
        }
    }

    fn cardinals(values: &[u32]) -> ewmh::Property {
        ewmh::Property {
            type_: 6,
            format: 32,
            bytes: values.iter().flat_map(|v| v.to_ne_bytes()).collect(),
        }
    }

    /// Docks with a top strut at known frames; `gone_props` fail their
    /// property reads with `WindowGone`, `gone_frames` their geometry reads,
    /// `broken` their property reads with a protocol error.
    #[derive(Default)]
    struct Fake {
        props: HashMap<(Window, u32), ewmh::Property>,
        gone_props: HashSet<Window>,
        gone_frames: HashSet<Window>,
        broken: HashSet<Window>,
    }

    impl Fake {
        fn dock(&mut self, window: Window) {
            let a = atoms();
            self.props.insert(
                (window, a.net_wm_window_type),
                cardinals(&[a.net_wm_window_type_dock]),
            );
            self.props.insert(
                (window, a.net_wm_strut_partial),
                cardinals(&[0, 0, 40, 0, 0, 0, 0, 0, 0, 1919, 0, 0]),
            );
        }
    }

    impl ewmh::PropertySource for Fake {
        fn property(
            &self,
            window: Window,
            property: u32,
        ) -> Result<Option<ewmh::Property>, BackendError> {
            if self.gone_props.contains(&window) {
                return Err(gone(window));
            }
            if self.broken.contains(&window) {
                return Err(BackendError::protocol(
                    tessera_backend::BackendOperation::WindowInspect,
                    "BadAlloc",
                ));
            }
            Ok(self.props.get(&(window, property)).cloned())
        }

        fn atom_name(&self, _: u32) -> Result<String, BackendError> {
            Ok(String::new())
        }
    }

    impl ewmh::FrameSource for Fake {
        fn geometry(&self, window: Window) -> Result<Option<(u16, u16)>, BackendError> {
            Ok((!self.gone_frames.contains(&window)).then_some((1920, 40)))
        }

        fn translate(&self, window: Window, _: Window) -> Result<Option<(i16, i16)>, BackendError> {
            Ok((!self.gone_frames.contains(&window)).then_some((0, 0)))
        }
    }

    fn run(fake: &Fake, windows: &[Window]) -> Result<Vec<ewmh::DockStrut>, BackendError> {
        let clients: Vec<_> = windows
            .iter()
            .map(|w| WindowId::new(u64::from(*w)))
            .collect();
        let root = Rect::new(0, 0, 1920, 1080).unwrap();
        collect_dock_struts(fake, ROOT, root, &clients, &atoms())
    }

    #[test]
    fn a_vanished_dock_is_skipped_not_an_error() {
        let mut fake = Fake::default();
        fake.dock(2);
        fake.dock(3);
        fake.gone_props.insert(2);
        assert_eq!(run(&fake, &[2, 3]).unwrap().len(), 1);
    }

    #[test]
    fn a_dock_without_a_frame_is_skipped_not_applied_everywhere() {
        let mut fake = Fake::default();
        fake.dock(2);
        fake.dock(3);
        fake.gone_frames.insert(2);
        let docks = run(&fake, &[2, 3]).unwrap();
        assert_eq!(docks.len(), 1);
        assert!(docks[0].frame.is_some());
    }

    #[test]
    fn other_protocol_errors_propagate() {
        let mut fake = Fake::default();
        fake.dock(2);
        fake.broken.insert(2);
        assert!(matches!(
            run(&fake, &[2]),
            Err(BackendError::Protocol { .. })
        ));
    }
}
