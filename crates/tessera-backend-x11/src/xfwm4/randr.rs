// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure RandR monitor parsing, EDID identity, per-output work areas, and the
//! cache of the monitors read from the server.
//!
//! RandR 1.5 logical monitors are preferred. On 1.2–1.4 servers, synthesize
//! one degraded logical monitor per connected, CRTC-bound output.

use tessera_backend::OutputId;
use tessera_backend::facets::normalize::physical_size_from_report;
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
pub struct EdidIdentity {
    pub manufacturer: String,
    pub product: u16,
    pub serial: Option<u32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutputIdentity {
    Edid {
        monitor_name: String,
        manufacturer: String,
        product: u16,
        serial: u32,
    },
    EdidWithoutSerial {
        monitor_name: String,
        manufacturer: String,
        product: u16,
        connector: String,
    },
    Connector(String),
}

impl OutputIdentity {
    pub fn stable_key(&self) -> OutputKey {
        match self {
            Self::Edid {
                monitor_name,
                manufacturer,
                product,
                serial,
            } => OutputKey::from_edid(monitor_name, manufacturer, *product, Some(*serial), ""),
            Self::EdidWithoutSerial {
                monitor_name,
                manufacturer,
                product,
                connector,
            } => OutputKey::from_edid(monitor_name, manufacturer, *product, None, connector),
            Self::Connector(name) => OutputKey::from_connector(name),
        }
    }

    pub fn id(&self) -> OutputId {
        OutputId::from_stable_key(self.stable_key().as_str())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedMonitor {
    pub identity: OutputIdentity,
    pub name: String,
    pub primary: bool,
    pub geometry: MonitorGeometry,
    pub connectors: Vec<String>,
    /// The width and height in millimetres the server reports; `(0, 0)`
    /// when it reports none.
    pub size_mm: (u32, u32),
}

impl ObservedMonitor {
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
            .map(String::as_str)
            .chain(self.identity_connectors())
            .any(is_builtin_name)
    }

    /// The connectors the identity of this monitor names.
    ///
    /// An identity derived from a serial-bearing EDID names no connector: the
    /// panel is then identified by the EDID alone, and the built-in display
    /// cannot be told apart from an external one.
    pub(crate) fn identity_connectors(&self) -> impl Iterator<Item = &str> {
        let connector = match &self.identity {
            OutputIdentity::Connector(name) => Some(name.as_str()),
            OutputIdentity::EdidWithoutSerial { connector, .. } => Some(connector.as_str()),
            OutputIdentity::Edid { .. } => None,
        };
        connector.into_iter()
    }
}

/// The output that drives the built-in display, when one is connected.
///
/// The answer comes from the RandR identity of the outputs, not from the
/// enumeration index, so it stays the same when the outputs are re-ordered.
pub fn builtin_output(monitors: &[ObservedMonitor]) -> Option<OutputId> {
    monitors
        .iter()
        .find(|monitor| monitor.is_builtin())
        .map(|monitor| monitor.identity.id())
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

/// One RandR 1.5 monitor with its names and EDID identity.
///
/// Any failed sub-read fails the whole read instead of yielding a degraded
/// name or identity: the result is cached until the next output event, so a
/// degraded `OutputId` would otherwise stick. A monitor without outputs takes
/// its own name as the connector, and an output without EDID has none; those
/// are answers, not failures.
pub fn observe_monitor<R: MonitorReads>(
    monitor: &x11rb::protocol::randr::MonitorInfo,
    reads: &R,
    config_timestamp: u32,
) -> Result<ObservedMonitor, R::Error> {
    let name = reads.atom_name(monitor.name)?;
    let connectors = monitor
        .outputs
        .iter()
        .map(|output| reads.output_name(*output, config_timestamp))
        .collect::<Result<Vec<_>, _>>()?;
    let connector = connectors.first().cloned().unwrap_or_else(|| name.clone());
    let edid = match monitor.outputs.first() {
        Some(output) => reads.edid(*output)?,
        None => None,
    };
    let identity = identity_for_output(&name, &connector, edid.as_deref());
    Ok(ObservedMonitor {
        identity,
        name,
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
///
/// Its identity keeps the output's EDID, exactly like the `OutputId` the
/// output was given, so a serial-bearing panel keeps one identity whatever
/// RandR version reports it.
pub fn monitor_for_output(
    connector: &str,
    edid: Option<&[u8]>,
    frame: Option<Rect>,
    primary: bool,
    size_mm: (u32, u32),
) -> Option<ObservedMonitor> {
    let frame = frame?;
    Some(ObservedMonitor {
        identity: identity_for_output(connector, connector, edid),
        name: connector.to_owned(),
        primary,
        geometry: MonitorGeometry::from(frame),
        connectors: vec![],
        size_mm,
    })
}

pub fn parse_edid(bytes: &[u8]) -> Option<EdidIdentity> {
    const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
    if bytes.len() < 128 || bytes[..8] != HEADER {
        return None;
    }
    let manufacturer_bits = u16::from_be_bytes([bytes[8], bytes[9]]);
    let mut manufacturer = String::with_capacity(3);
    for shift in [10, 5, 0] {
        let letter = ((manufacturer_bits >> shift) & 0x1f) as u8;
        if !(1..=26).contains(&letter) {
            return None;
        }
        manufacturer.push(char::from(b'A' + letter - 1));
    }
    let product = u16::from_le_bytes([bytes[10], bytes[11]]);
    let serial = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    Some(EdidIdentity {
        manufacturer,
        product,
        serial: (serial != 0).then_some(serial),
    })
}

pub fn identity_for_output(
    monitor_name: &str,
    connector: &str,
    edid: Option<&[u8]>,
) -> OutputIdentity {
    if let Some(identity) = edid.and_then(parse_edid) {
        return match identity.serial {
            Some(serial) => OutputIdentity::Edid {
                monitor_name: monitor_name.to_owned(),
                manufacturer: identity.manufacturer,
                product: identity.product,
                serial,
            },
            None => OutputIdentity::EdidWithoutSerial {
                monitor_name: monitor_name.to_owned(),
                manufacturer: identity.manufacturer,
                product: identity.product,
                connector: connector.to_owned(),
            },
        };
    }
    OutputIdentity::Connector(connector.to_owned())
}

pub fn order_monitors(monitors: &mut [ObservedMonitor]) {
    monitors.sort_by_cached_key(|monitor| {
        OutputOrderKey::new(
            monitor.geometry.x,
            monitor.geometry.y,
            monitor.identity.stable_key(),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edid(manufacturer: &str, product: u16, serial: u32) -> Vec<u8> {
        let mut result = vec![0; 128];
        result[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
        let bytes = manufacturer.as_bytes();
        let code = (u16::from(bytes[0] - b'A' + 1) << 10)
            | (u16::from(bytes[1] - b'A' + 1) << 5)
            | u16::from(bytes[2] - b'A' + 1);
        result[8..10].copy_from_slice(&code.to_be_bytes());
        result[10..12].copy_from_slice(&product.to_le_bytes());
        result[12..16].copy_from_slice(&serial.to_le_bytes());
        result
    }

    #[test]
    fn edid_identity_validates_header_and_decodes_fields() {
        let identity = parse_edid(&edid("DEL", 0x1234, 0x87654321)).unwrap();
        assert_eq!(identity.manufacturer, "DEL");
        assert_eq!(identity.product, 0x1234);
        assert_eq!(identity.serial, Some(0x87654321));
        assert!(parse_edid(&[]).is_none());
        assert!(parse_edid(&[0; 128]).is_none());
    }

    #[test]
    fn identity_uses_monitor_name_and_edid_and_falls_back_to_connector() {
        let with_serial = edid("DEL", 42, 7);
        let first = identity_for_output("Panel A", "DP-1", Some(&with_serial));
        let renamed = identity_for_output("Panel B", "DP-1", Some(&with_serial));
        assert_ne!(first.stable_key(), renamed.stable_key());
        assert_ne!(
            first.stable_key(),
            identity_for_output("Panel A", "DP-1", Some(&edid("DEL", 43, 7))).stable_key()
        );

        let without_serial = edid("DEL", 42, 0);
        let no_serial = identity_for_output("Panel A", "DP-1", Some(&without_serial));
        assert!(matches!(
            no_serial,
            OutputIdentity::EdidWithoutSerial { .. }
        ));
        assert_ne!(
            no_serial.stable_key(),
            identity_for_output("Panel B", "DP-1", Some(&without_serial)).stable_key()
        );
        assert_eq!(
            identity_for_output("unused", "DP-2", None),
            OutputIdentity::Connector("DP-2".into())
        );
        assert_ne!(
            identity_for_output("unused", "DP-1", None).stable_key(),
            identity_for_output("unused", "DP-2", None).stable_key()
        );
    }

    #[test]
    fn output_ids_follow_edid_identity_across_connector_changes_reordering_and_hotplug() {
        let display_edid = edid("DEL", 42, 7);
        let original = identity_for_output("Panel A", "DP-1", Some(&display_edid));
        let moved = identity_for_output("Panel A", "HDMI-2", Some(&display_edid));

        // A serial-bearing EDID identifies the physical display, not its current port.
        assert_eq!(original.id(), moved.id());

        let other_display = identity_for_output("Panel B", "DP-1", Some(&edid("ACM", 9, 12)));
        let mut initial = [original.clone(), other_display.clone()];
        let mut reordered = [other_display.clone(), moved.clone()];
        initial.sort_by_key(|identity| identity.stable_key());
        reordered.sort_by_key(|identity| identity.stable_key());
        assert_eq!(
            initial.iter().map(OutputIdentity::id).collect::<Vec<_>>(),
            reordered.iter().map(OutputIdentity::id).collect::<Vec<_>>()
        );

        // Removing and reconnecting an output must not mint a different ID.
        let after_hotplug = identity_for_output("Panel A", "DP-3", Some(&display_edid));
        assert_eq!(original.id(), after_hotplug.id());

        // Without a serial, connector is the available discriminator; a hotplug on
        // another connector therefore represents a different identity.
        let no_serial = edid("DEL", 42, 0);
        assert_ne!(
            identity_for_output("Panel A", "DP-1", Some(&no_serial)).id(),
            identity_for_output("Panel A", "DP-2", Some(&no_serial)).id()
        );
    }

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
