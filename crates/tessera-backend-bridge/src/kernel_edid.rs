// SPDX-License-Identifier: GPL-3.0-or-later
//! The EDID that the Linux kernel publishes for a port, because no compositor gives its numbers.

use std::fs;
use std::path::Path;

use tessera_backend::{EdidIdentity, parse_edid};

/// The folder in which the kernel lists the ports of every graphics card.
pub const KERNEL_PORTS: &str = "/sys/class/drm";

/// What the EDID says about the monitor on `port`, a name the kernel uses (`HDMI-A-1`).
///
/// `folder` is [`KERNEL_PORTS`], or a folder like it. `None` unless exactly one connected port has
/// this name: with two, nothing says which of them the compositor means. Nothing is remembered,
/// so a new monitor never gets the numbers of the one before it on the same port.
pub fn kernel_edid(folder: &Path, port: &str) -> Option<EdidIdentity> {
    let mut connected = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|entry| port_of(&entry.file_name().to_string_lossy()) == Some(port))
        .map(|entry| entry.path())
        .filter(|entry| {
            fs::read_to_string(entry.join("status"))
                .is_ok_and(|status| status.trim() == "connected")
        });
    let entry = connected.next()?;
    if connected.next().is_some() {
        return None;
    }
    parse_edid(&fs::read(entry.join("edid")).ok()?)
}

/// The port in the name of an entry: `DP-1` in `card0-DP-1`.
fn port_of(entry: &str) -> Option<&str> {
    let (card, port) = entry.strip_prefix("card")?.split_once('-')?;
    (!card.is_empty() && card.bytes().all(|digit| digit.is_ascii_digit())).then_some(port)
}
