// SPDX-License-Identifier: GPL-3.0-or-later
//! What the EDID says about a monitor, and the names of a monitor in files.
//!
//! An adapter reports numbers and the name of the port. Only [`output_storage_keys`] makes a key
//! from them, because only it sees all connected monitors.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use crate::facets::{OutputId, OutputInfo, OutputStorageKey, WorkAreaSource};
use tessera_core::geometry::{RationalScale, Rect, Rotation};

/// Compositor-side primary-output selection, rendered into scripts that need it.
pub const PRIMARY_OUTPUT_SCRIPT: &str = include_str!("monitor_primary.js");
/// What a system gives about the EDID of a monitor. It can hold a serial number, so a log line
/// shows only that there is a value.
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub struct Redacted<T>(pub T);

impl<T> std::fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

/// What the EDID says about a monitor. The numbers are equal on every system, so the key has no
/// text of the system in it.
#[derive(Clone, Eq, PartialEq)]
pub struct EdidIdentity {
    /// Three ASCII capitals.
    maker: [u8; 3],
    product: u16,
    serial: Option<NonZeroU32>,
    model: Option<String>,
}

impl std::fmt::Debug for EdidIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EdidIdentity([redacted])")
    }
}

impl EdidIdentity {
    /// The identity from the three EDID numbers: the packed maker letters, the product code and
    /// the serial number. `None` when they are not the numbers of an EDID.
    pub fn from_numbers(maker: u32, product: u32, serial: u32) -> Option<Self> {
        let maker = u16::try_from(maker).ok().filter(|bits| bits >> 15 == 0)?;
        let letter = |shift: u32| {
            let number = u8::try_from(maker >> shift & 0x1f).ok()?;
            (1..=26).contains(&number).then(|| b'A' + number - 1)
        };
        let maker = [letter(10)?, letter(5)?, letter(0)?];
        let product = u16::try_from(product).ok()?;
        // The VirtualBox driver writes the size of the screen in place of a serial number.
        let screen_size = maker == *b"VBX" && product == 0;
        let serial =
            NonZeroU32::new(serial).filter(|serial| *serial != NonZeroU32::MAX && !screen_size);
        Some(Self {
            maker,
            product,
            serial,
            model: None,
        })
    }

    /// The key of the monitor without its port: `del-a0b1-0012ab34`, or `boe-0a1b` when the
    /// monitor has no serial number.
    pub fn key(&self) -> String {
        let model = format!("{}-{:04x}", self.maker_text().to_lowercase(), self.product);
        match self.serial {
            Some(serial) => format!("{model}-{serial:08x}"),
            None => model,
        }
    }

    /// The name of the monitor on the screen: its model name, or `BOE 0A1B` when it has none.
    pub fn label(&self) -> String {
        self.model
            .clone()
            .unwrap_or_else(|| format!("{} {:04X}", self.maker_text(), self.product))
    }

    /// The name on the screen of the monitor on `port`: its label, or the port when no EDID
    /// describes it.
    pub fn name_on_screen(identity: Option<&Self>, port: &str) -> String {
        identity.map_or_else(|| port.to_owned(), Self::label)
    }

    fn maker_text(&self) -> String {
        self.maker.iter().copied().map(char::from).collect()
    }
}

/// The identity in the first block of an EDID. The other blocks do not matter: some systems
/// deliver fewer of them than the first block announces.
pub fn parse_edid(bytes: &[u8]) -> Option<EdidIdentity> {
    const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
    let block: &[u8; 128] = bytes.first_chunk()?;
    if !block.starts_with(&HEADER) {
        return None;
    }
    let identity = EdidIdentity::from_numbers(
        u16::from_be_bytes([block[8], block[9]]).into(),
        u16::from_le_bytes([block[10], block[11]]).into(),
        u32::from_le_bytes([block[12], block[13], block[14], block[15]]),
    )?;
    Some(EdidIdentity {
        model: model_name(block),
        ..identity
    })
}

/// The text of the model name descriptor, when it is printable ASCII.
fn model_name(block: &[u8; 128]) -> Option<String> {
    let descriptor = block[54..126]
        .as_chunks::<18>()
        .0
        .iter()
        .find(|descriptor| descriptor.starts_with(&[0, 0, 0, 0xfc]))?;
    let text = descriptor[5..].split(|byte| *byte == b'\n').next()?;
    let text = std::str::from_utf8(text).ok()?.trim();
    let printable = |c: char| c.is_ascii_graphic() || c == ' ';
    (!text.is_empty() && text.chars().all(printable)).then(|| text.to_owned())
}

/// What the system calls an output, and the keys that earlier builds wrote for it. Never a
/// finished key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputHandle {
    /// The port, the device or the display id.
    pub handle: String,
    /// Earlier keys other than the handle, which can also name another monitor.
    pub older_keys: Vec<String>,
}

impl OutputHandle {
    /// The handle of an output whose adapter gives none: its connector, or its name when it has
    /// no connector.
    pub fn of(output: &OutputInfo) -> Self {
        Self {
            handle: output.connector.as_ref().unwrap_or(&output.name).clone(),
            older_keys: Vec::new(),
        }
    }

    /// Keeps the preferred handle when present, otherwise the display name.
    pub fn from_identity(preferred: Option<&str>, fallback: Option<&str>) -> Option<Self> {
        Some(Self {
            handle: preferred.or(fallback)?.to_owned(),
            older_keys: Vec::new(),
        })
    }
}

/// Derives the output ID from the preferred identity or a nonempty display name.
#[must_use]
pub fn output_id_from_identity(primary: Option<&str>, fallback: Option<&str>) -> Option<OutputId> {
    primary
        .or(fallback.filter(|name| !name.is_empty()))
        .map(OutputId::from_stable_key)
}

/// Chooses the output containing the center of a fullscreen frame, or `None` when its center
/// falls outside every output.
#[must_use]
pub fn fullscreen_output_for_frame(frame: Rect, outputs: &[OutputInfo]) -> Option<OutputId> {
    let center = tessera_core::geometry::Point::new(
        frame.x().saturating_add_unsigned(frame.width() / 2),
        frame.y().saturating_add_unsigned(frame.height() / 2),
    );
    outputs
        .iter()
        .find(|output| {
            output
                .frame
                .is_some_and(|bounds| bounds.contains_point(center))
        })
        .map(|output| output.output)
}

/// Uses the first output's EDID identity and never substitutes an identity from a later output.
pub fn first_output_identity<E>(
    identities: impl IntoIterator<Item = Result<Option<EdidIdentity>, E>>,
) -> Result<Option<EdidIdentity>, E> {
    match identities.into_iter().next() {
        Some(identity) => identity,
        None => Ok(None),
    }
}

/// Uses the first active CRTC's rotation, or normal rotation when no connector has an active CRTC.
pub fn first_active_rotation<E>(
    rotations: impl IntoIterator<Item = Result<Option<Rotation>, E>>,
) -> Result<Rotation, E> {
    for rotation in rotations {
        if let Some(rotation) = rotation? {
            return Ok(rotation);
        }
    }
    Ok(Rotation::Normal)
}

/// Work-area source for a platform that lets windows cover reserved edges.
pub const TESSERA_COMPUTED_WORK_AREA_SOURCE: WorkAreaSource =
    WorkAreaSource::TesseraComputedFromReservations;

/// Output scale when the platform exposes device pixels without a per-output scale factor.
pub const X11_PIXEL_SCALE: RationalScale = RationalScale::ONE;

/// The names of all connected monitors in files, in the order of `outputs`.
///
/// The key is the one of the EDID. The port joins it only when another connected monitor has the
/// same key. A monitor without an EDID has the key of its port. No two monitors get the same key,
/// and the order of `outputs` changes no key.
pub fn output_storage_keys(outputs: &[(&OutputInfo, OutputHandle)]) -> Vec<OutputStorageKey> {
    let monitors: Vec<Option<String>> = outputs
        .iter()
        .map(|(output, _)| output.identity.as_ref().map(EdidIdentity::key))
        .collect();
    let with_port = |at: usize| {
        let port = handle_text(&outputs[at].1.handle);
        format!("{}-{port}", monitors[at].as_deref().unwrap_or("port"))
    };
    let mut keys: Vec<String> = (0..outputs.len())
        .map(|at| match &monitors[at] {
            Some(key) if monitors.iter().flatten().filter(|k| *k == key).count() == 1 => {
                key.clone()
            }
            _ => with_port(at),
        })
        .collect();
    let mut by_handle: Vec<usize> = (0..outputs.len()).collect();
    by_handle.sort_by_key(|&at| (&outputs[at].1.handle, outputs[at].0.output));
    let mut taken = BTreeSet::new();
    for at in by_handle {
        let base = keys[at].clone();
        let mut number = 1;
        while !taken.insert(keys[at].clone()) {
            number += 1;
            keys[at] = format!("{base}-{number}");
        }
    }
    (0..outputs.len())
        .map(|at| {
            let handle = &outputs[at].1;
            let alone = monitors[at].as_ref() == Some(&keys[at]);
            let own = [
                with_port(at),
                format!("port-{}", handle_text(&handle.handle)),
                handle.handle.clone(),
            ];
            // The numbers name both twins, so a twin reads them after the names of its port.
            let numbers = monitors[at].iter().cloned();
            let mut read: Vec<String> = if alone {
                numbers.chain(own).collect()
            } else {
                own.into_iter().chain(numbers).collect()
            };
            read.extend(handle.older_keys.iter().cloned());
            let mut names = vec![keys[at].clone()];
            for name in read {
                // A name that is the key of a connected monitor belongs to that monitor.
                if !name.is_empty() && !taken.contains(&name) && !names.contains(&name) {
                    names.push(name);
                }
            }
            OutputStorageKey {
                key: keys[at].clone(),
                names,
                with_handle: alone
                    .then(|| with_port(at))
                    .filter(|name| !taken.contains(name)),
            }
        })
        .collect()
}

/// `text` for a log line: each key with a serial number in it loses the number.
pub fn hide_serial_numbers(text: &str) -> String {
    let is_key = |part: &[u8]| {
        part[..3].iter().all(u8::is_ascii_lowercase)
            && (part[3], part[8]) == (b'-', b'-')
            && part[4..8]
                .iter()
                .chain(&part[9..])
                .all(u8::is_ascii_hexdigit)
    };
    let mut hidden = text.as_bytes().to_vec();
    for at in 0..hidden.len().saturating_sub(16) {
        if is_key(&hidden[at..at + 17]) {
            hidden[at + 9..at + 17].fill(b'*');
        }
    }
    String::from_utf8(hidden).unwrap_or_default()
}

/// `handle` in the letters of a key: lower case, with one `-` for each run of other characters.
fn handle_text(handle: &str) -> String {
    let text = handle
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase();
    if text.is_empty() {
        "unnamed".to_owned()
    } else {
        text
    }
}
