// SPDX-License-Identifier: GPL-3.0-or-later
//! What the EDID says about a monitor.

use std::num::NonZeroU32;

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
