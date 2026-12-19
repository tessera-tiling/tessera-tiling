// SPDX-License-Identifier: GPL-3.0-or-later
//! The real Tessera icon the executable embeds (`tessera.ico`): the frames the About card, the
//! title bar and the tray draw, never a drawn stand-in.

/// The icon file the exe's resource (`tessera-app/build.rs`) is made from.
pub const ICO: &[u8] = include_bytes!("../../tessera-ui/assets/icons/tessera.ico");

/// The PNG frame of the icon that is the smallest one at least `side` px across, or the largest
/// frame when none is. `None` only for an icon file that has no PNG frame.
#[must_use]
pub fn frame_for(side: u32) -> Option<&'static [u8]> {
    let count = usize::from(u16::from_le_bytes([*ICO.get(4)?, *ICO.get(5)?]));
    let mut best: Option<(u32, &'static [u8])> = None;
    for index in 0..count {
        let entry = ICO.get(6 + 16 * index..22 + 16 * index)?;
        // A width byte of 0 means 256 px.
        let width = if entry[0] == 0 {
            256
        } else {
            u32::from(entry[0])
        };
        let size = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        let data = ICO.get(offset..offset + size)?;
        let better = match best {
            None => true,
            Some((have, _)) if have < side => width > have,
            Some((have, _)) => width >= side && width < have,
        };
        if better {
            best = Some((width, data));
        }
    }
    best.map(|(_, data)| data)
}
