// SPDX-License-Identifier: GPL-3.0-or-later
//! The lengths, radii, weights, text sizes, shadows and tints of the chrome the plain GTK look
//! draws itself, one name for each native value. A value the shared names of `tessera-ui`
//! ([`Spacing`], [`ControlSize`], [`Measure`]) already carry is read from [`GnomeHig`] instead.
//!
//! Lengths are the CSS spelling (unit included), so a rule reads `{RADIUS_BOX}` and no number
//! of design is left in the rule.
//!
//! [`Spacing`]: tessera_ui::toolkit::names::Spacing
//! [`ControlSize`]: tessera_ui::toolkit::names::ControlSize

use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;

use super::GnomeHig;

// Lines and rings.
/// The core's hairline, as a CSS length.
pub fn hairline() -> String {
    format!("{}px", GnomeHig.metric(Measure::Hairline))
}
/// A ring of one hairline around a box.
pub fn ring_hairline() -> String {
    format!("0 0 0 {}", hairline())
}
/// A corner left square.
pub const SQUARE_RADIUS: &str = "0";
/// A box with no padding.
pub const NO_PADDING: &str = "0";
/// A box with no margin.
pub const NO_MARGIN: &str = "0";
/// A box with no border.
pub const NO_BORDER: &str = "0";
/// A box that asks for no least size.
pub const NO_MIN_SIZE: &str = "0";
/// The margin on each side of the compact section selector, in pixels.
pub const COMPACT_SELECTOR_MARGIN: i32 = 14;
/// The least height of a dialog footer's reason line: two lines of the tallest caption line
/// height the themes draw (1.4).
pub const FOOTER_REASON_MIN_HEIGHT: &str = "2.9em";
/// The side of a button that shows an icon only, in pixels.
pub const ICON_BUTTON_SIDE: i32 = 24;
/// The shadow of a hairline above a box, as the rule between two rows.
pub const RULE_ABOVE: &str = "0 -1px 0 0";
/// The shadow of the light edge inside the top of a button.
pub const INSET_HIGHLIGHT: &str = "inset 0 1px";
/// The shadow inside the top of a pressed button.
pub const PRESSED_INSET: &str = "inset 0 2px 1px -2px";
pub const BULK_SHADOW_DEFAULT: &str = "0 10px 28px alpha(rgb(0, 0, 0), 0.27)";
pub const TOAST_SHADOW_DEFAULT: &str = "0 10px 30px alpha(rgb(0, 0, 0), 0.4)";
pub const OUTLINE_WIDTH: &str = "2px";
/// The focus ring in the dark scheme: the system accent lightened with white, so it keeps
/// the accent hue and still clears 3:1 on the dark row (the bare accent is ~1.9:1 there).
pub const FOCUS_DARK: &str = "mix(@accent_color, white, 0.55)";
pub const FOCUS_OFFSET: &str = "2px";
/// The room for the digits in the box of a stepper.
pub const STEPPER_VALUE_WIDTH: &str = "34px";
pub const ACCENT_BAR: &str = "4px";
pub const RING_OUTLINE: &str = "0 0 0 2px";
pub const RECORDING_BORDER: &str = "1.5px";
pub const KEYCAP_BASE: &str = "2px";

// Radii.
/// The padding of a button that shows an icon only.
pub const ICON_BUTTON_PADDING: &str = "2px 6px";
/// The side of a button that shows an icon only.
pub const CONTROL_ICON_SIZE: &str = "24px";
/// The padding of the verdict of the rules test (the prototype `.verdict`: 10px 12px).
pub const VERDICT_PADDING: &str = "10px 12px";
pub const RADIUS_KEY: &str = "5px";
pub const RADIUS_CONTROL: &str = "6px";
pub const RADIUS_BOX: &str = "8px";
pub const RADIUS_LAYOUT: &str = "10px";
pub const RADIUS_MARK: &str = "14px";
pub const RADIUS_PILL: &str = "999px";

// Paddings and margins, one per role.
pub const SEARCH_BAR_PADDING: &str = "12px 12px 4px";
pub const SEARCH_TEXT_END: &str = "3.5em";
pub const POPOVER_PADDING: &str = "4px";
pub const BLOCK_PADDING: &str = "10px 12px";
pub const NAV_ROW_MARGIN: &str = "1px 6px";
pub const GROUP_TITLE_PADDING: &str = "12px 10px 4px";
/// The padding of a row inside a group frame (`row.tessera-row`).
pub fn frame_row_padding() -> String {
    use tessera_ui::toolkit::design_values::DesignValues;
    format!(
        "{}px {}px",
        DesignValues::LIST_ROW_PAD_BLOCK,
        DesignValues::LIST_ROW_PAD_INLINE
    )
}
pub const KBD_PADDING: &str = "1px 5px";
pub const BANNER_PADDING: &str = "12px 14px";
pub const BANNER_MARGIN: &str = "0";
pub const BANNER_INSET_MARGIN: &str = "0 20px 20px 20px";
pub const BADGE_PADDING: &str = "1px 10px";
pub const AREA_ICON_SIZE: &str = "32px";
pub const BULK_PADDING: &str = "10px 12px 10px 16px";
/// The monitors of the Areas page: the padding around the row, a box and its size, its
/// border, and the padding of the line under them.
pub const MON_NODES_PADDING: &str = "12px";
pub const MON_NODE_WIDTH: &str = "53px";
pub const MON_NODE_HEIGHT: &str = "41px";
pub const MON_NODE_PADDING: &str = "6px 10px";
pub const MON_NODE_BORDER: &str = "1.5px";
pub const MON_HEAD_PADDING: &str = "8px 14px";
pub const SEGMENT_PADDING: &str = "2px";
pub const COMPACT_BUTTON_HEIGHT: &str = "28px";
pub const COMPACT_BUTTON_PADDING: &str = "4px 12px";
pub const TOAST_PADDING: &str = "9px 10px 9px 16px";
pub const KEYCAP_PADDING: &str = "2px 7px";
pub const CHECK_CHIP_PADDING: &str = "3px 9px";
pub const CODE_PADDING: &str = "7px 10px";

// Text.
pub const TEXT_BADGE: &str = "11px";
pub const TEXT_KBD: &str = "0.72em";
pub const TEXT_GROUP_TITLE: &str = "0.78em";
/// The line under the title of a banner (`.banner p`: `.92em`).
pub const TEXT_BANNER_NOTE: &str = "0.92em";
pub const TEXT_LABEL: &str = "0.8em";
pub const TEXT_SMALL: &str = "0.85em";
pub const WEIGHT_REGULAR: u32 = 400;
pub const WEIGHT_MEDIUM: u32 = 500;
pub const WEIGHT_SEMIBOLD: u32 = 600;
pub const WEIGHT_BOLD: u32 = 650;

// Shadows.
pub const SHADOW_RAISED: &str = "0 1px 2px alpha(black, 0.2)";
pub const SHADOW_POPOVER: &str = "0 12px 30px rgba(0, 0, 0, 0.27)";

// How much of the text colour (or black) a tint keeps.
pub const TINT: f64 = 0.06;
pub const TINT_SIDEBAR: f64 = 0.03;
pub const TINT_INSET: f64 = 0.05;
pub const TINT_LINE: &str = "0.12";
pub const TINT_KEY: &str = "0.3";
pub const TINT_STRIP: &str = "0.45";
pub const TINT_RECORDING: &str = "0.09";
/// The softening of a disabled plain button's ink.
pub const TINT_DISABLED_INK: &str = "0.9";
