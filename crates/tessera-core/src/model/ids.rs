// SPDX-License-Identifier: GPL-3.0-or-later
//! Output, display and workspace identifiers.

use std::fmt;

/// Opaque, protocol-neutral identifier for one physical output.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OutputId(u32);

impl OutputId {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl fmt::Display for OutputId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "output {}", self.0)
    }
}

/// Stable string key for one physical output across reorders and sessions.
#[derive(
    Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct OutputKey(String);

impl OutputKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// Composes the persistent key from monitor EDID facts, falling back to connector when serial is absent.
    pub fn from_edid(
        monitor_name: &str,
        manufacturer: &str,
        product: u16,
        serial: Option<u32>,
        connector: &str,
    ) -> Self {
        let key = match serial {
            Some(serial) => {
                format!("monitor:{monitor_name}:edid:{manufacturer}:{product:04x}:{serial:08x}")
            }
            None => {
                format!("monitor:{monitor_name}:edid:{manufacturer}:{product:04x}:port:{connector}")
            }
        };
        Self(key)
    }

    pub fn from_connector(connector: &str) -> Self {
        Self(format!("connector:{connector}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Sort key for observed outputs: horizontal position, vertical position, then stable identity.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct OutputOrderKey {
    x: i32,
    y: i32,
    key: OutputKey,
}

impl OutputOrderKey {
    pub fn new(x: i32, y: i32, key: OutputKey) -> Self {
        Self { x, y, key }
    }
}

#[cfg(test)]
mod output_key_tests {
    use super::{OutputKey, OutputOrderKey};

    #[test]
    fn output_keys_encode_edid_and_connector_fallback() {
        assert_eq!(
            OutputKey::from_edid("Panel", "DEL", 0x4123, Some(77), "DP-1").as_str(),
            "monitor:Panel:edid:DEL:4123:0000004d"
        );
        assert_eq!(
            OutputKey::from_edid("Panel", "DEL", 0x4123, None, "DP-1").as_str(),
            "monitor:Panel:edid:DEL:4123:port:DP-1"
        );
        assert_eq!(OutputKey::from_connector("DP-1").as_str(), "connector:DP-1");
    }

    #[test]
    fn output_order_uses_position_then_stable_identity() {
        assert!(
            OutputOrderKey::new(0, 0, OutputKey::new("a"))
                < OutputOrderKey::new(0, 0, OutputKey::new("b"))
        );
        assert!(
            OutputOrderKey::new(0, 0, OutputKey::new("z"))
                < OutputOrderKey::new(0, 1, OutputKey::new("a"))
        );
        assert!(
            OutputOrderKey::new(0, 1, OutputKey::new("z"))
                < OutputOrderKey::new(1, 0, OutputKey::new("a"))
        );
    }
}

impl fmt::Display for OutputKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Opaque, protocol-neutral identifier for one display context.
///
/// A display is the desktop session context a window manager serves, not a
/// physical output: reconnecting or restarting the window manager starts a
/// new session epoch and invalidates the previous display identity. The id is
/// never inferred from an ordered index.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DisplayId(u32);

impl DisplayId {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl fmt::Display for DisplayId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "display {}", self.0)
    }
}

/// Identifier of one workspace.
///
/// The canonical workspace index is 0-based: [`WorkspaceId::raw`] is that
/// index, and an adapter converts whatever its window system numbers
/// workspaces with to it.
///
/// For example, on XFCE virtual desktops span every output: switching to another
/// workspace switches all outputs at once. Tessera therefore never creates
/// per-output workspaces and stores a single active `WorkspaceId`.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct WorkspaceId(u32);

impl WorkspaceId {
    /// First id of a backend that numbers its own workspaces from 1 (Windows virtual
    /// desktops). A backend with no workspaces uses `SINGLE`; never mix the two.
    pub const FIRST: Self = Self(1);
    /// The only workspace of a backend that has no workspaces of its own.
    pub const SINGLE: Self = Self(0);

    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "workspace {}", self.0)
    }
}
