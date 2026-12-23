// SPDX-License-Identifier: GPL-3.0-or-later
//! The EDID of a monitor, for tests.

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
