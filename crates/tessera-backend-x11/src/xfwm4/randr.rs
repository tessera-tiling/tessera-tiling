// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure RandR monitor parsing, EDID identity, per-output work areas, and the
//! cache of the monitors read from the server.
//!
//! RandR 1.5 logical monitors are preferred. On 1.2–1.4 servers, synthesize
//! one degraded logical monitor per connected, CRTC-bound output.

use tessera_backend::facets::normalize::physical_size_from_report;
use tessera_backend::{EdidIdentity, OutputId, parse_edid};
use tessera_core::geometry::{RationalScale, Rect, Rotation};
use tessera_core::model::topology::is_builtin_name;
use tessera_core::{OutputKey, OutputOrderKey};
use tessera_core::{PhysicalSize, PhysicalUnknown};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonitorGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl From<Rect> for MonitorGeometry {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x(),
            y: r.y(),
            width: r.width(),
            height: r.height(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedMonitor {
    /// The name of the RandR monitor, which follows the port.
    pub name: String,
    pub edid: Option<EdidIdentity>,
    pub primary: bool,
    pub geometry: MonitorGeometry,
    /// The outputs that drive it; its own name when RandR lists none.
    pub connectors: Vec<String>,
    /// The width and height in millimetres the server reports; `(0, 0)`
    /// when it reports none.
    pub size_mm: (u32, u32),
}

impl ObservedMonitor {
    /// The same for every monitor on this port.
    pub fn id(&self) -> OutputId {
        OutputId::from_stable_key(&self.name)
    }

    /// Whether this monitor is the display built into the machine.
    ///
    /// The embedded panel is recognized by its RandR connector, never by the
    /// enumeration index, so re-ordering or hot-plugging the outputs keeps the
    /// same identity.
    pub fn physical_size(&self) -> PhysicalSize {
        let (width_mm, height_mm) = self.size_mm;
        match Rect::new(
            self.geometry.x,
            self.geometry.y,
            self.geometry.width,
            self.geometry.height,
        ) {
            // X11 has no per-output scale: the logical frame is in device pixels.
            Some(frame) => {
                physical_size_from_report(frame, RationalScale::ONE, width_mm, height_mm)
            }
            None => PhysicalSize::Unknown(PhysicalUnknown::Implausible),
        }
    }

    pub fn is_builtin(&self) -> bool {
        self.connectors
            .iter()
            .any(|connector| is_builtin_name(connector))
    }
}

/// The output that drives the built-in display, when one is connected.
///
/// The answer comes from the RandR connectors of the outputs, not from the
/// enumeration index, so it stays the same when the outputs are re-ordered.
pub fn builtin_output(monitors: &[ObservedMonitor]) -> Option<OutputId> {
    monitors
        .iter()
        .find(|monitor| monitor.is_builtin())
        .map(ObservedMonitor::id)
}

/// Maps an X11 RandR CRTC rotation bitmask to [`Rotation`].
pub fn map_randr_rotation(rotation: x11rb::protocol::randr::Rotation) -> Rotation {
    let raw = u16::from(rotation);
    if raw & u16::from(x11rb::protocol::randr::Rotation::ROTATE90) != 0 {
        Rotation::Rotate90
    } else if raw & u16::from(x11rb::protocol::randr::Rotation::ROTATE180) != 0 {
        Rotation::Rotate180
    } else if raw & u16::from(x11rb::protocol::randr::Rotation::ROTATE270) != 0 {
        Rotation::Rotate270
    } else {
        Rotation::Normal
    }
}

/// The RandR monitors of the session, kept until the server reports a change.
///
/// Pattern: none — a memo of one read. The session invalidates it on every
/// RandR notification it selects (`SCREEN_CHANGE`, `CRTC_CHANGE`,
/// `OUTPUT_CHANGE`, `OUTPUT_PROPERTY`), so an idle tick neither re-reads the
/// monitors, their connectors and EDID nor asks the server to poll the
/// hardware. A failed read is not kept: the next tick asks again.
///
/// It also remembers the root window it was filled with: the snapshot reads
/// the root geometry live on every tick, so a root that no longer matches
/// forgets the monitors in that same tick, before the event that announces
/// the change is drained. A session whose RandR event selection failed keeps
/// nothing ([`OutputCache::uncached`]): without the events, a cache could
/// never be invalidated.
#[derive(Debug)]
pub struct OutputCache {
    monitors: Option<Vec<ObservedMonitor>>,
    rotations: Option<Vec<(OutputId, Rotation)>>,
    root: Option<Rect>,
    enabled: bool,
}

impl Default for OutputCache {
    fn default() -> Self {
        Self {
            monitors: None,
            rotations: None,
            root: None,
            enabled: true,
        }
    }
}

impl OutputCache {
    /// A cache that keeps nothing: every read asks the server.
    pub fn uncached() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }

    /// The cache a session gets from the outcome of its RandR event
    /// selection: the events invalidate the cache, so without them it reads
    /// every tick, as before the cache existed.
    pub fn for_selection<E: std::fmt::Display>(selection: Result<(), E>) -> Self {
        match selection {
            Ok(()) => Self::default(),
            Err(error) => {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::XFWM4_SLUG,
                    &format_args!(
                        "RandR event selection failed; reading the outputs on every tick error={}",
                        error
                    ),
                );
                Self::uncached()
            }
        }
    }

    /// The value in `slot`, or the one `read` returns when nothing is cached for
    /// this `root`.
    fn memo<T: Clone, E>(
        &mut self,
        root: Rect,
        slot: fn(&mut Self) -> &mut Option<T>,
        read: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        if self.root != Some(root) {
            self.monitors = None;
            self.rotations = None;
        }
        if let Some(value) = slot(self) {
            return Ok(value.clone());
        }
        let value = read()?;
        if self.enabled {
            *slot(self) = Some(value.clone());
            self.root = Some(root);
        }
        Ok(value)
    }

    /// The cached monitors, or the ones `read` returns when nothing is cached
    /// for this `root`.
    pub fn monitors<E>(
        &mut self,
        root: Rect,
        read: impl FnOnce() -> Result<Vec<ObservedMonitor>, E>,
    ) -> Result<Vec<ObservedMonitor>, E> {
        self.memo(root, |cache| &mut cache.monitors, read)
    }

    /// The cached output rotations, or the ones `read` returns when nothing is
    /// cached for this `root`.
    pub fn rotations<E>(
        &mut self,
        root: Rect,
        read: impl FnOnce() -> Result<Vec<(OutputId, Rotation)>, E>,
    ) -> Result<Vec<(OutputId, Rotation)>, E> {
        self.memo(root, |cache| &mut cache.rotations, read)
    }

    /// Forgets the monitors and rotations, so the next read asks the server.
    pub fn invalidate(&mut self) {
        self.monitors = None;
        self.rotations = None;
    }
}

/// The server reads one RandR 1.5 monitor needs besides `RRGetMonitors`.
///
/// Pattern: none; a seam so the monitor assembly is tested without a server.
pub trait MonitorReads {
    type Error;
    /// Polls the outputs once (`RRGetScreenResources`, which probes the
    /// hardware on a driver without hotplug notification) and returns the
    /// configuration timestamp the output reads use.
    fn poll_outputs(&self) -> Result<u32, Self::Error>;
    /// The name of the monitor's name atom.
    fn atom_name(&self, atom: u32) -> Result<String, Self::Error>;
    /// The connector name of a RandR output, read at `config_timestamp`.
    fn output_name(&self, output: u32, config_timestamp: u32) -> Result<String, Self::Error>;
    /// The raw EDID of a RandR output; `Ok(None)` when it has none.
    fn edid(&self, output: u32) -> Result<Option<Vec<u8>>, Self::Error>;
}

/// Every RandR 1.5 monitor with its names and EDID identity, in the stable
/// spatial order.
///
/// The hardware is polled once for the whole read, not once per output, and
/// every output's connector is read once.
pub fn observe_monitors<R: MonitorReads>(
    monitors: &[x11rb::protocol::randr::MonitorInfo],
    reads: &R,
) -> Result<Vec<ObservedMonitor>, R::Error> {
    let config_timestamp = reads.poll_outputs()?;
    let mut observed = monitors
        .iter()
        .map(|monitor| observe_monitor(monitor, reads, config_timestamp))
        .collect::<Result<Vec<_>, _>>()?;
    order_monitors(&mut observed);
    Ok(observed)
}

/// One RandR 1.5 monitor with its names and the facts of its EDID.
///
/// Any failed sub-read fails the whole read instead of yielding a degraded
/// name or EDID: the result is cached until the next output event, so a
/// degraded monitor would otherwise stick. A monitor without outputs takes
/// its own name as the connector, and an output without EDID has none; those
/// are answers, not failures.
pub fn observe_monitor<R: MonitorReads>(
    monitor: &x11rb::protocol::randr::MonitorInfo,
    reads: &R,
    config_timestamp: u32,
) -> Result<ObservedMonitor, R::Error> {
    let name = reads.atom_name(monitor.name)?;
    let mut connectors = monitor
        .outputs
        .iter()
        .map(|output| reads.output_name(*output, config_timestamp))
        .collect::<Result<Vec<_>, _>>()?;
    if connectors.is_empty() {
        connectors.push(name.clone());
    }
    let edid = tessera_backend::first_output_identity(monitor.outputs.iter().map(|output| {
        reads
            .edid(*output)
            .map(|bytes| bytes.as_deref().and_then(parse_edid))
    }))?;
    Ok(ObservedMonitor {
        name,
        edid,
        primary: monitor.primary,
        geometry: MonitorGeometry {
            x: i32::from(monitor.x),
            y: i32::from(monitor.y),
            width: u32::from(monitor.width),
            height: u32::from(monitor.height),
        },
        connectors,
        size_mm: (monitor.width_in_millimeters, monitor.height_in_millimeters),
    })
}

/// The degraded monitor of one connected output on a RandR 1.2–1.4 server.
pub fn monitor_for_output(
    connector: &str,
    edid: Option<&[u8]>,
    frame: Option<Rect>,
    primary: bool,
    size_mm: (u32, u32),
) -> Option<ObservedMonitor> {
    let frame = frame?;
    Some(ObservedMonitor {
        name: connector.to_owned(),
        edid: edid.and_then(parse_edid),
        primary,
        geometry: MonitorGeometry::from(frame),
        connectors: vec![connector.to_owned()],
        size_mm,
    })
}

pub fn order_monitors(monitors: &mut [ObservedMonitor]) {
    monitors.sort_by_cached_key(|monitor| {
        OutputOrderKey::new(
            monitor.geometry.x,
            monitor.geometry.y,
            OutputKey::new(&*monitor.name),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn randr_rotation_bitmask_maps_orthogonal_and_reflected_orientations() {
        use x11rb::protocol::randr::Rotation as X11Rotation;

        assert_eq!(map_randr_rotation(X11Rotation::ROTATE0), Rotation::Normal);
        assert_eq!(
            map_randr_rotation(X11Rotation::ROTATE90),
            Rotation::Rotate90
        );
        assert_eq!(
            map_randr_rotation(X11Rotation::ROTATE180),
            Rotation::Rotate180
        );
        assert_eq!(
            map_randr_rotation(X11Rotation::ROTATE270),
            Rotation::Rotate270
        );

        // Reflection flags combined with orthogonal rotations preserve the rotation
        assert_eq!(
            map_randr_rotation(X11Rotation::ROTATE90 | X11Rotation::REFLECT_X),
            Rotation::Rotate90
        );
        assert_eq!(
            map_randr_rotation(X11Rotation::ROTATE180 | X11Rotation::REFLECT_Y),
            Rotation::Rotate180
        );
        assert_eq!(
            map_randr_rotation(
                X11Rotation::ROTATE270 | X11Rotation::REFLECT_X | X11Rotation::REFLECT_Y
            ),
            Rotation::Rotate270
        );

        // Default or zero bitmask defaults to Normal
        assert_eq!(map_randr_rotation(X11Rotation::default()), Rotation::Normal);
    }
}
