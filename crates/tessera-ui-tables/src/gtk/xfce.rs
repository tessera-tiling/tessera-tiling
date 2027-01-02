// SPDX-License-Identifier: GPL-3.0-or-later
//! The CSS values of the XFCE (Greybird) design: the sizes, the paddings and the shadows its
//! rules use, named once so the rules of the design hold no literal of their own.

/// The font of the body text of a window.
pub const XFCE_BODY_FONT: &str = "13.33px";
/// The font of a caption and of the title of a group.
pub const XFCE_CAPTION_FONT: &str = "10.4px";
/// The font of the title of a detail card: the body text at 1.15 em (`.detail h3`).
pub const XFCE_CARD_TITLE_FONT: &str = "15.33px";
/// The font of the label of the toolbar.
pub const XFCE_TOOLBAR_FONT: &str = "11px";
/// The padding of the search bar.
pub const XFCE_SEARCH_BAR_PADDING: &str = "6px";
/// The margin of a row of the sidebar.
pub const XFCE_NAV_ROW_MARGIN: &str = "1px 4px";
/// The padding of a button.
pub const XFCE_BUTTON_PADDING: &str = "0 10px";
/// The padding of the button of a dropdown.
pub const XFCE_DROPDOWN_PADDING: &str = "1px 8px";
/// The side of the arrow of a dropdown.
pub const XFCE_ARROW_SIZE: &str = "10px";
/// The room between the chosen text of a dropdown and its arrow.
pub const XFCE_DROPDOWN_GAP: &str = "8px";
/// The width of a switch.
pub const XFCE_SWITCH_WIDTH: &str = "40px";
/// The height of a switch.
pub const XFCE_SWITCH_HEIGHT: &str = "20px";
/// The side of the slider of a switch.
pub const XFCE_SWITCH_SLIDER_SIZE: &str = "16px";
/// The height of the trough of a scale.
pub const XFCE_TROUGH_HEIGHT: &str = "4px";
/// The side of the knob of a scale.
pub const XFCE_KNOB_SIZE: &str = "14px";
/// The margin the knob of a scale takes to sit over its trough.
pub const XFCE_KNOB_MARGIN: &str = "-5px";
/// The height of a scale.
pub const XFCE_SCALE_HEIGHT: &str = "16px";
/// The block margin of the pad of a row.
pub const XFCE_ROW_PAD_BLOCK: u32 =
    tessera_ui::toolkit::design_values::DesignValues::LIST_ROW_PAD_BLOCK;
/// The block margin of the pad of a compact rule line.
pub const XFCE_COMPACT_ROW_PAD_BLOCK: u32 = 3;
/// The height of the toolbar.
pub const XFCE_TOOLBAR_HEIGHT: &str = "28px";
/// The padding of the toolbar.
pub const XFCE_TOOLBAR_PADDING: &str = "4px 10px";
/// The radius of the boxes of the design.
pub const XFCE_RADIUS: &str = "3px";
/// The height of the search entry.
pub const XFCE_SEARCH_ENTRY_HEIGHT: &str = "26px";
/// The padding of a field.
pub const XFCE_FIELD_PADDING: &str = "0 4px";
/// The padding of a keycap.
pub const XFCE_KEYCAP_PADDING: &str = "0 7px";
/// The padding of the title of a group.
pub const XFCE_GROUP_TITLE_PADDING: &str = "10px 10px 3px";
/// The inset of a row of the sidebar.
pub const XFCE_ROW_INSET: &str = "10px";
/// The radius of a toast.
pub const XFCE_TOAST_RADIUS: &str = "5px";
/// The shadow of a toast.
pub const XFCE_SHADOW_TOAST: &str = "0 4px 14px";
/// The tint of the surface of a button.
pub const XFCE_TINT_SURFACE: &str = "0.15";
/// The outline of a focused row of the sidebar.
pub const XFCE_NAV_OUTLINE: &str = "1px dotted";
/// The offset of the outline of a focused row of the sidebar.
pub const XFCE_NAV_OUTLINE_OFFSET: &str = "-3px";
/// The width of the button of a spin button.
pub const XFCE_SPIN_BUTTON_WIDTH: &str = "20px";
/// The room the text of a spin button keeps for its digits when the box is narrower than its
/// buttons: two digits at the body size, less the field padding. The core has no digit-width
/// measure, so the XFCE look fixes it.
pub const XFCE_SPIN_TEXT_MIN_WIDTH: &str = "20px";
/// The padding of a flat button.
pub const XFCE_FLAT_BUTTON_PADDING: &str = "0 6px";
