// SPDX-License-Identifier: GPL-3.0-or-later
//! Physical identity is independent of the connector used for preferences.
#[derive(Clone, Eq, PartialEq)]
pub struct MonitorIdentity {
    pub maker: String,
    pub model: String,
    pub serial: Option<String>,
}
impl std::fmt::Debug for MonitorIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MonitorIdentity([redacted])")
    }
}
impl MonitorIdentity {
    pub fn new(maker: &str, model: &str, serial: &str) -> Option<Self> {
        let [maker, model, serial] = [maker, model, serial].map(str::trim);
        if maker.is_empty()
            || model.is_empty()
            || [maker, model, serial]
                .iter()
                .any(|v| v.len() > 128 || v.chars().any(char::is_control))
        {
            return None;
        }
        Some(Self {
            maker: maker.into(),
            model: model.into(),
            serial: (!serial.is_empty()).then(|| serial.into()),
        })
    }
    pub fn from_parts(parts: &[String; 3]) -> Option<Self> {
        Self::new(&parts[0], &parts[1], &parts[2])
    }
}
impl From<EdidIdentity> for MonitorIdentity {
    fn from(v: EdidIdentity) -> Self {
        Self {
            maker: v.manufacturer,
            model: v.product.to_string(),
            serial: v.serial.map(|n| n.to_string()),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EdidIdentity {
    pub manufacturer: String,
    pub product: u16,
    pub serial: Option<u32>,
}

pub fn parse_edid(bytes: &[u8]) -> Option<EdidIdentity> {
    const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
    if !(128..=32768).contains(&bytes.len())
        || !bytes.len().is_multiple_of(128)
        || bytes[8] & 0x80 != 0
        || usize::from(bytes[126]) + 1 != bytes.len() / 128
        || bytes[..8] != HEADER
    {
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
    fn edid_rejects_bad_letters_and_lengths() {
        let mut bytes = edid("DEL", 10, 11);
        bytes[8] = 0;
        assert!(parse_edid(&bytes).is_none());
        bytes.push(0);
        assert!(parse_edid(&bytes).is_none());
    }
}
