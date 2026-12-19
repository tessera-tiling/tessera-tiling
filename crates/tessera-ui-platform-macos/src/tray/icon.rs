// SPDX-License-Identifier: GPL-3.0-or-later
//! Which menu-bar image the status item shows for each tiling state.
//!
//! Pure data, no AppKit: `status_item` builds the `NSImage` from the Tessera mark
//! ([`StatusIcon::png`], rasterized by `scripts/render/tray-icons.sh`) and marks it
//! as a coloured image: one mark per state reads on light and dark menu bars.

use tessera_ui::tray::TrayIcon;

/// The tiling state shown by the status item button.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StatusIcon {
    /// Tiling is on.
    TilingOn,
    /// Tiling is off.
    TilingOff,
}

impl From<TrayIcon> for StatusIcon {
    /// The mark of the tray icon the core names.
    fn from(icon: TrayIcon) -> Self {
        match icon {
            TrayIcon::Enabled => Self::TilingOn,
            TrayIcon::Disabled => Self::TilingOff,
        }
    }
}

impl StatusIcon {
    /// The asset name, for the error that names an image that cannot be read.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::TilingOn => "tessera-menubar",
            Self::TilingOff => "tessera-menubar-off",
        }
    }

    /// The PNG of the mark at `scale` (1 or 2): `Measure::StatusItemSide` pixels, times the scale, a side.
    pub(crate) const fn png(self, scale: u8) -> &'static [u8] {
        match (self, scale) {
            (Self::TilingOn, 1) => {
                include_bytes!("../../../tessera-ui/assets/menubar/tessera-menubar-18.png")
            }
            (Self::TilingOn, _) => {
                include_bytes!("../../../tessera-ui/assets/menubar/tessera-menubar-36.png")
            }
            (Self::TilingOff, 1) => {
                include_bytes!("../../../tessera-ui/assets/menubar/tessera-menubar-disabled-18.png")
            }
            (Self::TilingOff, _) => {
                include_bytes!("../../../tessera-ui/assets/menubar/tessera-menubar-disabled-36.png")
            }
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_tables::macos::AppKitTable;

    /// Pixel width and height of a PNG, read from its IHDR chunk.
    fn size_of(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (side(16), side(20))
    }

    #[test]
    fn each_state_has_its_own_mark_sharp_at_1x_and_2x() {
        let points = AppKitTable.metric(Measure::StatusItemSide);
        for icon in [StatusIcon::TilingOn, StatusIcon::TilingOff] {
            assert_eq!(size_of(icon.png(1)), (points, points), "{}", icon.name());
            assert_eq!(
                size_of(icon.png(2)),
                (points * 2, points * 2),
                "{}",
                icon.name()
            );
        }
        assert_ne!(
            StatusIcon::TilingOn.png(2),
            StatusIcon::TilingOff.png(2),
            "the off state looks different"
        );
    }
}
