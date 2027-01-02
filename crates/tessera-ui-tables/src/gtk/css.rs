// SPDX-License-Identifier: GPL-3.0-or-later
//! The CSS rules of the classes the GNOME HIG table draws: cards, the shortcut
//! controls, the status strip, chips, the toast and the overlay colours.

use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::{CardValues, DrawnValues, SmallValues};
use tessera_ui::toolkit::names::{Color, Text};

use super::chrome::*;
use super::{
    CHIP_CLASS, DARK_CLASS, GnomeHig, LINE_OPACITY_HIGH, SECONDARY_OPACITY, SECONDARY_OPACITY_HIGH,
    SEPARATOR_OPACITY, SMALL_MUTED_OPACITY, TOAST_CLASS,
};

/// The outline of a layout card, which the selection draws in the accent.
pub(super) fn layout_card() -> String {
    format!(
        "flowboxchild.layout-card {{ border-radius: {RADIUS_LAYOUT}; \
         outline: {OUTLINE_WIDTH} solid transparent; outline-offset: -{OUTLINE_WIDTH}; }}\n\
         flowboxchild.layout-card:selected {{ background: transparent; \
         outline-color: @theme_selected_bg_color; }}\n"
    )
}

/// The key cap, the recording look of a row, the segmented filter strip and the boxes of a base
/// combination. A theme may give every key cap a margin (Greybird: 2 px above), which would push
/// the cap below the words beside it.
pub(super) fn shortcut_controls() -> String {
    let hairline = hairline();
    format!(
        ".keycap {{\
    margin: {NO_MARGIN};\
    padding: {KEYCAP_PADDING};\
    border: {hairline} solid alpha(currentColor, {TINT_KEY});\
    border-bottom-width: {KEYCAP_BASE};\
    border-radius: {RADIUS_KEY};\
    background-color: alpha(currentColor, {TINT});\
    font-size: {TEXT_SMALL};\
    font-weight: {WEIGHT_MEDIUM};\
}}\
button.recording {{\
    box-shadow: none;\
    border: {RECORDING_BORDER} dashed @theme_selected_bg_color;\
    border-radius: {RADIUS_BOX};\
    color: @theme_selected_bg_color;\
    font-weight: {WEIGHT_SEMIBOLD};\
}}\
.tessera-recording-row {{\
    background-color: alpha(@theme_selected_bg_color, {TINT_RECORDING});\
}}\
.tessera-segments {{\
    padding: {SEGMENT_PADDING};\
    border: {hairline} solid alpha(currentColor, {TINT_LINE});\
    border-radius: {RADIUS_BOX};\
    background-color: alpha(currentColor, {TINT});\
}}\
.tessera-segments flowboxchild {{\
    padding: 0;\
}}\
.tessera-segments button {{\
    min-height: {COMPACT_BUTTON_HEIGHT};\
    padding: {COMPACT_BUTTON_PADDING};\
    border-radius: {RADIUS_CONTROL};\
    font-weight: {WEIGHT_REGULAR};\
}}\
.tessera-segments button:checked {{\
    background-color: @theme_base_color;\
    box-shadow: {SHADOW_RAISED};\
    font-weight: {WEIGHT_SEMIBOLD};\
}}\
.tessera-segments-idle button:checked {{\
    background: none;\
    box-shadow: none;\
    font-weight: {WEIGHT_REGULAR};\
}}\
.tessera-check-chip {{\
    padding: {CHECK_CHIP_PADDING};\
    border: {hairline} solid alpha(currentColor, {TINT_LINE});\
    border-radius: {RADIUS_BOX};\
    background-color: alpha(currentColor, {TINT});\
}}\
row.tessera-conflict .subtitle {{\
    color: @error_color;\
    opacity: 1;\
}}"
    )
}

/// The mark of the About card is the real Tessera icon, which brings its own colours: the
/// rule only rounds it, with no fill behind it.
pub(super) fn about_mark() -> String {
    format!(".tessera-about-mark {{ background: none; border-radius: {RADIUS_MARK}; }}\n")
}

/// The box of the rule editor that says which windows a rule reaches.
pub(super) fn reach_box() -> String {
    format!(
        ".tessera-reach {{\
    background-color: alpha(currentColor, {TINT});\
    border-radius: {RADIUS_BOX};\
    padding: {BLOCK_PADDING};\
}}"
    )
}

/// The status strip, a card whose left bar is green while the thing it reports is on, and the
/// command box.
pub(super) fn status_strip() -> String {
    format!(
        ".tessera-strip {{ box-shadow: inset {ACCENT_BAR} 0 alpha(currentColor, {TINT_STRIP}); }}\
.tessera-strip.on {{ box-shadow: inset {ACCENT_BAR} 0 @success_color; }}\
.tessera-code {{ background-color: alpha(currentColor, {TINT}); border-radius: {RADIUS_BOX}; \
padding: {CODE_PADDING}; }}\n"
    )
}

/// A bordered, rounded block of padded content.
pub(super) fn framed(class: &str, card: &CardValues, fill: &str, border: &str) -> String {
    format!(
        ".{class} {{ background-color: {fill}; border: {}px solid {border}; \
         border-radius: {}px; padding: {}px {}px; margin: {}px; }}\n",
        card.border_width, card.radius, card.padding_block, card.padding_inline, card.margin,
    )
}

pub(super) fn chip(values: &SmallValues, border: &str) -> String {
    format!(
        ".{CHIP_CLASS} {{ border: {}px solid {border}; border-radius: {}px; \
         padding: {}px {}px; }}\n",
        values.border_width, values.radius, values.padding_block, values.padding_inline,
    )
}

/// The toast: its fill and its ink come from the scheme of the core's drawn values, the
/// failure toast from the fill of the failure level.
pub(super) fn toast(drawn: &DrawnValues) -> String {
    let toast = &drawn.toast;
    let light = &drawn.light;
    let dark = &drawn.dark;
    format!(
        ".{TOAST_CLASS} {{ color: {text}; background-color: {fill}; border-radius: {}px; \
         padding: {}px {}px {}px {}px; \
         box-shadow: 0 {}px {}px rgba({}, {}, {}, {}); }}\n\
         .{TOAST_CLASS} label {{ color: inherit; font-size: {}%; min-height: {}em; }}\n\
         .{TOAST_CLASS}.error {{ background-color: {error}; }}\n\
         .{DARK_CLASS} .{TOAST_CLASS} {{ color: {dark_text}; background-color: {dark_fill}; }}\n\
         .{DARK_CLASS} .{TOAST_CLASS}.error {{ background-color: {dark_error}; }}\n",
        toast.pill_radius,
        toast.padding_block,
        toast.padding_end,
        toast.padding_block,
        toast.padding_start,
        toast.shadow_offset_y,
        toast.shadow_blur,
        toast.shadow_color.0,
        toast.shadow_color.1,
        toast.shadow_color.2,
        f64::from(toast.shadow_alpha_percent) / 100.0,
        // `.toast { font-size: .93em }`: the size of the note text.
        f64::from(Text::Note.em_permille()) / 10.0,
        f64::from(Text::Note.line_height_permille()) / 1000.0,
        text = GnomeHig::spec_theme_css(light.toast.text),
        fill = GnomeHig::spec_theme_css(light.toast_fill(Level::Info)),
        error = GnomeHig::spec_theme_css(light.toast_fill(Level::Failure)),
        dark_text = GnomeHig::spec_theme_css(dark.toast.text),
        dark_fill = GnomeHig::spec_theme_css(dark.toast_fill(Level::Info)),
        dark_error = GnomeHig::spec_theme_css(dark.toast_fill(Level::Failure)),
    )
}

/// The named colours of the HUD pair: no theme has them, and they are the same in both schemes.
pub(super) fn overlay_colors() -> String {
    format!(
        "@define-color tessera_overlay {};\n@define-color tessera_on_overlay {};\n@define-color tessera_overlay_accent {};\n@define-color tessera_toast_fill {};\n@define-color tessera_toast_error_fill {};\n@define-color tessera_toast_osd_fill {};\n",
        hex(Color::Overlay),
        hex(Color::OnOverlay),
        hex(Color::OverlayAccent),
        hex(Color::ToastFill),
        hex(Color::ToastErrorFill),
        hex(Color::ToastOsdFill)
    )
}

fn emphasis(secondary: &str, small: &str, separator: &str, outline: &str) -> String {
    [
        ("tessera_secondary_text", secondary),
        ("tessera_small_muted", small),
        ("tessera_separator", separator),
        ("tessera_outline", outline),
    ]
    .map(|(name, share)| format!("@define-color {name} alpha(@window_fg_color, {share});\n"))
    .concat()
}

/// The named colours of the secondary text and the lines, as shares of the text colour. Every
/// stylesheet of the GNOME family that uses them defines them.
#[must_use]
pub fn emphasis_colors() -> String {
    emphasis(
        SECONDARY_OPACITY,
        SMALL_MUTED_OPACITY,
        SEPARATOR_OPACITY,
        &TINT_LINE.to_string(),
    )
}

/// The same colours while the system asks for more contrast, and the lines that take a share of
/// their own ink. Loaded above the stylesheets that hold [`emphasis_colors`].
#[must_use]
pub fn high_contrast_rules() -> String {
    emphasis(
        SECONDARY_OPACITY_HIGH,
        SECONDARY_OPACITY_HIGH,
        LINE_OPACITY_HIGH,
        LINE_OPACITY_HIGH,
    ) + &format!(
        "window.tessera-preferences.tessera-xfce .tessera-sidebar label.tessera-group-title, \
         window.tessera-preferences.tessera-xfce label.tessera-tiling-state \
         {{ color: @theme_fg_color; opacity: 1; }}\n\
         .tessera-icon-tile {{ box-shadow: inset 0 0 0 {}px currentColor; }}\n\
         .keycap, .tessera-segments, .tessera-check-chip {{ border-color: alpha(currentColor, {LINE_OPACITY_HIGH}); }}\n\
         window.tessera-preferences label.tessera-secondary, window.tessera-preferences label.dim-label \
         {{ color: alpha(currentColor, {SECONDARY_OPACITY_HIGH}); }}\n",
        tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
            .icon_tile()
            .edge
    )
}

pub(super) fn hex(role: Color) -> String {
    let [r, g, b] = role.srgb(false);
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_xfce_headings_and_state_use_full_theme_text() {
        let css = high_contrast_rules();
        for target in ["label.tessera-group-title", "label.tessera-tiling-state"] {
            assert!(css.split('}').any(|rule| rule.contains(target)
                && rule.contains("color: @theme_fg_color")
                && rule.contains("opacity: 1")));
        }
        // Full foreground, sidebar and header sampled from the two Xfce themes.
        for (text, sidebar, header) in [
            ([39., 44., 46.], [255.; 3], [253., 253., 252.]),
            ([243., 243., 241.], [51.; 3], [48.; 3]),
        ] {
            for background in [sidebar, header] {
                assert!(tessera_ui::wcag::contrast_ratio(text, background) >= 7.);
            }
        }
    }
}
