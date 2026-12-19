// SPDX-License-Identifier: GPL-3.0-or-later
//! The notification-area tray: icon encoding, menu planning, thumbnails, WinUI flyout, and host.

#[cfg(windows)]
pub(crate) mod flyout;
#[cfg(windows)]
mod host;
pub mod menu;
pub(crate) mod thumbnail;

#[cfg(windows)]
pub use host::Win32TrayHost;
#[cfg(windows)]
pub(crate) use host::system_key_name;

// What the notification icon is made of, decided without Win32: the tooltip it can show and
// the `.ico` file the reactor loads.

/// The longest tooltip the shell takes, in UTF-16 units, without its terminating NUL.
const TOOLTIP_UNITS: usize = 127;

/// `text` cut to what the notification area shows: no interior NUL and no more than
/// [`TOOLTIP_UNITS`] UTF-16 units, never splitting a surrogate pair.
pub(crate) fn fit_tooltip(text: &str) -> String {
    let mut fitted = String::new();
    let mut units = 0;
    for ch in text.chars().filter(|ch| *ch != '\0') {
        units += ch.len_utf16();
        if units > TOOLTIP_UNITS {
            break;
        }
        fitted.push(ch);
    }
    fitted
}

/// The `.ico` bytes of PNG images, one directory entry each. A PNG in an ICO is stored whole.
pub(crate) fn ico_from_pngs(images: &[(u8, &[u8])]) -> Vec<u8> {
    let count = u16::try_from(images.len()).expect("a handful of icon sizes");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&[0, 0, 1, 0]);
    bytes.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * u32::from(count);
    for (side, png) in images {
        let size = u32::try_from(png.len()).expect("a small icon image");
        bytes.extend_from_slice(&[*side, *side, 0, 0]);
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&32u16.to_le_bytes());
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&offset.to_le_bytes());
        offset += size;
    }
    for (_, png) in images {
        bytes.extend_from_slice(png);
    }
    bytes
}

/// The PNG file of straight-alpha RGBA8888 `pixels`, `width` by `height`, with stored (not
/// compressed) deflate blocks: a menu thumbnail is a few KiB, and the encoder stays small.
pub(crate) fn png_from_rgba(width: u32, height: u32, pixels: &[u8]) -> Option<Vec<u8>> {
    let row = usize::try_from(width).ok()?.checked_mul(4)?;
    if width == 0
        || height == 0
        || pixels.len() != row.checked_mul(usize::try_from(height).ok()?)?
    {
        return None;
    }
    let mut raw = Vec::with_capacity(pixels.len() + height as usize);
    for line in pixels.chunks_exact(row) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(0xFFFF).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        let len = u16::try_from(block.len()).ok()?;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    Some(png)
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(
        &u32::try_from(data.len())
            .expect("a chunk under 4 GiB")
            .to_be_bytes(),
    );
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let crc = crc32(&png[start..]);
    png.extend_from_slice(&crc.to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tooltip_is_cut_to_the_notification_area_without_splitting_a_pair() {
        let fits = format!("{}\u{1F600}", "a".repeat(125));
        assert_eq!(fit_tooltip(&fits), fits);
        let overflows = format!("{}\u{1F600}", "a".repeat(126));
        assert_eq!(fit_tooltip(&overflows), "a".repeat(126));
        assert_eq!(fit_tooltip("a\0b"), "ab");
    }

    #[test]
    fn an_icon_file_lists_each_png_with_its_offset() {
        let ico = ico_from_pngs(&[(16, b"aa"), (32, b"bbb")]);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        // First entry: 16x16, 32 bits, 2 bytes at offset 6 + 2 * 16.
        assert_eq!(&ico[6..8], &[16, 16]);
        assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 38);
        assert_eq!(u32::from_le_bytes(ico[34..38].try_into().unwrap()), 40);
        assert_eq!(&ico[38..], b"aabbb");
    }

    #[test]
    fn a_png_has_its_signature_header_and_known_checksums() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        let png = png_from_rgba(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]).expect("a 2x1 image");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 1);
        assert_eq!(&png[png.len() - 12..png.len() - 8], &[0, 0, 0, 0]);
        assert!(png_from_rgba(2, 1, &[0; 7]).is_none());
        assert!(png_from_rgba(0, 1, &[]).is_none());
    }
}
