// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitor cases: the same monitor has the same key on every backend.

use tessera_backend::facets::OutputInfo;
use tessera_backend::registry::SessionDriver;
use tessera_backend::{OutputHandle, output_storage_keys};

/// A monitor as the lowest source of a platform gives it: the bytes of its EDID, or the three
/// numbers of a platform that hides the bytes.
#[derive(Clone, Debug)]
pub struct NativeMonitor {
    pub port: &'static str,
    /// `None`: the monitor has no EDID.
    pub edid: Option<Vec<u8>>,
    /// Maker, product and serial number, as such a platform reports them for this monitor.
    pub numbers: [u32; 3],
}

/// The monitors that are connected at once, and the key that each of them must have.
#[derive(Clone, Debug)]
pub struct MonitorCase {
    pub name: &'static str,
    pub monitors: Vec<NativeMonitor>,
    pub key: ExpectedKey,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExpectedKey {
    /// This key on every backend.
    Is(&'static str),
    /// This text, `-` and the handle of the output.
    WithHandle(&'static str),
}

impl super::fakes::ReferenceInputs {
    /// The reference platform reads the EDID of each monitor and keeps no other key.
    pub fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        let mut snapshot = super::fakes::snapshot();
        let output = snapshot.outputs.remove(0);
        snapshot.outputs = (1..)
            .zip(connected)
            .map(|(id, monitor)| OutputInfo {
                output: tessera_backend::OutputId::new(id),
                connector: Some(monitor.port.to_owned()),
                identity: monitor
                    .edid
                    .as_deref()
                    .and_then(tessera_backend::parse_edid),
                ..output.clone()
            })
            .collect();
        listed_monitors(&super::fakes::RemovableDriver::new(snapshot))
    }
}

/// The first block of an EDID with these numbers, and no other data.
pub fn edid(maker: &str, product: u16, serial: u32) -> Vec<u8> {
    let mut block = vec![0; 128];
    block[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
    block[8..10].copy_from_slice(&packed(maker).to_be_bytes());
    block[10..12].copy_from_slice(&product.to_le_bytes());
    block[12..16].copy_from_slice(&serial.to_le_bytes());
    block
}

/// `block` with the text descriptor `tag` (`0xfc`: model name, `0xff`: serial number as text).
#[must_use]
pub fn with_descriptor(mut block: Vec<u8>, tag: u8, text: &[u8]) -> Vec<u8> {
    let at = if tag == 0xfc { 54 } else { 72 };
    block[at..at + 18].fill(b' ');
    block[at..at + 5].copy_from_slice(&[0, 0, 0, tag, 0]);
    block[at + 5..at + 5 + text.len()].copy_from_slice(text);
    block
}

fn packed(maker: &str) -> u16 {
    maker.bytes().fold(0, |packed, letter| {
        packed << 5 | u16::from(letter - b'A' + 1)
    })
}

fn monitor(port: &'static str, maker: &str, product: u16, serial: u32) -> NativeMonitor {
    NativeMonitor {
        port,
        edid: Some(edid(maker, product, serial)),
        numbers: [packed(maker).into(), product.into(), serial],
    }
}

/// Makes `folder` list `connected` as the Linux kernel lists its ports in `/sys/class/drm`.
pub fn write_kernel_ports(folder: &std::path::Path, connected: &[NativeMonitor]) {
    use std::fs;
    for entry in fs::read_dir(folder).expect("the folder").flatten() {
        fs::remove_dir_all(entry.path()).expect("an old port");
    }
    for monitor in connected {
        let entry = folder.join(format!("card0-{}", monitor.port));
        fs::create_dir(&entry).expect("a port");
        fs::write(entry.join("status"), "connected\n").expect("status");
        fs::write(
            entry.join("edid"),
            monitor.edid.as_deref().unwrap_or_default(),
        )
        .expect("edid");
    }
}

/// What macOS reports for a display without a usable EDID: the maker `unkn`.
const UNKNOWN: [u32; 3] = [0x756e_6b6e, 0x717, 0];

/// Every monitor a backend must name alike.
pub fn monitor_cases() -> Vec<MonitorCase> {
    let dell = |port| monitor(port, "DEL", 0xa0b1, 0x0012_ab34);
    let edit = |mut monitor: NativeMonitor, change: fn(Vec<u8>) -> Vec<u8>| {
        monitor.edid = monitor.edid.map(change);
        monitor
    };
    let case = |name, monitors, key| MonitorCase {
        name,
        monitors,
        key,
    };
    let unknown = |edid| NativeMonitor {
        port: "DP-1",
        edid,
        numbers: UNKNOWN,
    };
    vec![
        case(
            "serial number",
            vec![dell("DP-1")],
            ExpectedKey::Is("del-a0b1-0012ab34"),
        ),
        case(
            "more blocks announced than delivered",
            vec![edit(dell("DP-1"), |mut block| {
                block[126] = 3;
                block
            })],
            ExpectedKey::Is("del-a0b1-0012ab34"),
        ),
        case(
            "another port",
            vec![dell("DP-2")],
            ExpectedKey::Is("del-a0b1-0012ab34"),
        ),
        case(
            "serial number only as text",
            vec![edit(monitor("eDP-1", "BOE", 0x0a1b, 0), |block| {
                with_descriptor(block, 0xff, b"TEXT-1\n")
            })],
            ExpectedKey::Is("boe-0a1b"),
        ),
        case(
            "serial number with all bits set",
            vec![monitor("DP-1", "DEL", 0xa0b1, u32::MAX)],
            ExpectedKey::Is("del-a0b1"),
        ),
        case(
            "VirtualBox screen, with its size as serial number",
            vec![monitor("DP-1", "VBX", 0, 0x0438_0780)],
            ExpectedKey::Is("vbx-0000"),
        ),
        case(
            "two equal monitors",
            vec![dell("DP-1"), dell("DP-2")],
            ExpectedKey::WithHandle("del-a0b1-0012ab34"),
        ),
        case(
            "two equal monitors without a serial number",
            vec![
                monitor("DP-1", "BOE", 0x0a1b, 0),
                monitor("DP-2", "BOE", 0x0a1b, 0),
            ],
            ExpectedKey::WithHandle("boe-0a1b"),
        ),
        case(
            "two equal monitors with the serial number that some makers give to all",
            vec![
                monitor("DP-1", "GSM", 0x5b09, 0x0101_0101),
                monitor("DP-2", "GSM", 0x5b09, 0x0101_0101),
            ],
            ExpectedKey::WithHandle("gsm-5b09-01010101"),
        ),
        case(
            "no EDID",
            vec![unknown(None)],
            ExpectedKey::WithHandle("port"),
        ),
        case(
            "EDID with a broken header",
            vec![unknown(
                edit(dell("DP-1"), |mut block| {
                    block[0] = 1;
                    block
                })
                .edid,
            )],
            ExpectedKey::WithHandle("port"),
        ),
    ]
}

/// The outputs that `driver` lists, each with its handle.
pub fn listed_monitors(driver: &dyn SessionDriver) -> Vec<(OutputInfo, OutputHandle)> {
    let outputs = driver.snapshot().expect("a snapshot").outputs;
    outputs
        .into_iter()
        .map(|output| {
            let handle = driver
                .output_handle(output.output)
                .unwrap_or_else(|| OutputHandle::of(&output));
            (output, handle)
        })
        .collect()
}

/// `connect` lists the outputs of the backend once these monitors are the connected ones.
///
/// The composed keys must be the ones of [`monitor_cases`]: an adapter that reports other facts,
/// or none, gives a monitor another key than the other backends.
pub fn monitor_key_violations(
    connect: impl Fn(&[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)>,
) -> Vec<String> {
    let mut found = Vec::new();
    for case in monitor_cases() {
        let listed = connect(&case.monitors);
        if listed.len() != case.monitors.len() {
            found.push(format!(
                "outputs.monitor-lost: {}: {} connected, {} listed",
                case.name,
                case.monitors.len(),
                listed.len()
            ));
            continue;
        }
        let outputs: Vec<_> = listed
            .iter()
            .map(|(output, handle)| (output, handle.clone()))
            .collect();
        for ((_, handle), key) in outputs.iter().zip(output_storage_keys(&outputs)) {
            let expected = match case.key {
                ExpectedKey::Is(key) => key.to_owned(),
                ExpectedKey::WithHandle(text) => format!("{text}-{}", folded(&handle.handle)),
            };
            if key.key != expected {
                found.push(format!(
                    "outputs.monitor-key: {}: {expected} expected, {} given",
                    case.name, key.key
                ));
            }
        }
    }
    found
}

/// `handle` as a key spells it.
fn folded(handle: &str) -> String {
    let spaced = handle.replace(|c: char| !c.is_ascii_alphanumeric(), " ");
    spaced
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}
