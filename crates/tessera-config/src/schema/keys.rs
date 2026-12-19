// SPDX-License-Identifier: GPL-3.0-or-later
//! The static configuration key table.

/// Decimal text of `value`, left-aligned in a 10-byte buffer.
const fn decimal(mut value: u32) -> ([u8; 10], usize) {
    let mut reversed = [0u8; 10];
    let mut len = 0;
    loop {
        reversed[len] = b'0' + (value % 10) as u8;
        len += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let mut out = [0u8; 10];
    let mut i = 0;
    while i < len {
        out[i] = reversed[len - 1 - i];
        i += 1;
    }
    (out, len)
}

/// A `&'static str` with the decimal text of a `u32` constant.
macro_rules! decimal_text {
    ($value:expr) => {{
        const RENDERED: ([u8; 10], usize) = decimal($value);
        match std::str::from_utf8(RENDERED.0.split_at(RENDERED.1).0) {
            Ok(text) => text,
            Err(_) => panic!("decimal text is ASCII"),
        }
    }};
}
mod bindings;
mod numbered;
mod preferences;
mod settings;

use super::ConfigKey;

const TOTAL: usize = settings::SETTINGS.len()
    + preferences::PREFERENCES.len()
    + bindings::BINDINGS.len()
    + numbered::NUMBERED.len();

/// Every table, in document order.
const ALL: [ConfigKey; TOTAL] = {
    let parts = [
        settings::SETTINGS,
        preferences::PREFERENCES,
        bindings::BINDINGS,
        numbered::NUMBERED,
    ];
    let mut keys = [settings::SETTINGS[0]; TOTAL];
    let (mut out, mut part) = (0, 0);
    while part < parts.len() {
        let mut index = 0;
        while index < parts[part].len() {
            keys[out] = parts[part][index];
            out += 1;
            index += 1;
        }
        part += 1;
    }
    keys
};

/// Single source of truth for all Tessera configuration keys.
pub const CONFIG_KEYS: &[ConfigKey] = &ALL;
