// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD stylesheet and colours from the core's drawn values, and the display style of the card.

use super::*;
use tessera_ui::hud::HUD_SCHEME;

/// Reads the theme of the HUD's window from now on.
pub(super) fn set_hud_context(window: &gtk4::Window) {
    let weak = window.downgrade();
    HUD_WINDOW.with(|slot| *slot.borrow_mut() = Some(weak));
}

/// Stops reading the theme: the window whose theme it was is gone.
pub(super) fn clear_hud_context() {
    HUD_WINDOW.with(|slot| *slot.borrow_mut() = None);
}

/// The sRGB value of a HUD colour role: the theme's when a window is up, the core's table
/// otherwise.
pub(super) fn hud_color(spec: ColorSpec) -> HudColor {
    let live = HUD_WINDOW.with(|slot| slot.borrow().as_ref().and_then(glib::WeakRef::upgrade));
    live.map_or_else(
        || spec.resolve(HUD_SCHEME == ColorScheme::Dark),
        |_| GtkThemePalette::resolve_live(spec, HUD_SCHEME),
    )
}

/// CSS colour of `spec`: the theme's role by name when it names one (it stays live with the
/// theme), else hex when opaque and `rgba()` when it blends.
pub(super) fn css_color(spec: ColorSpec) -> String {
    GtkThemePalette::native_css(spec).unwrap_or_else(|| css_rgba(hud_color(spec)))
}

/// CSS colour of `color`: hex when opaque, `rgba()` when it blends.
pub(super) fn css_rgba(color: HudColor) -> String {
    if color.alpha_percent == 100 {
        return format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
    }
    format!(
        "rgba({}, {}, {}, {})",
        color.red,
        color.green,
        color.blue,
        f32::from(color.alpha_percent) / 100.0
    )
}

/// The see-through room around `card`, in logical pixels: the larger of the reach of its shadow
/// (its blur radius plus its vertical offset) and of the badge, the same on all four sides so the
/// card stays centred in its window.
pub fn hud_shadow_margin(card: HudCard) -> u32 {
    card.symmetric_shadow_room()
}

/// Renders the HUD stylesheet from `card`, the one source of its look.
///
/// A display whose compositor can blend translucent surfaces gets the card as
/// specified, shadow included. Without a compositor the X server never blends
/// alpha against the desktop, so a transparent window renders as an opaque
/// black bar. The solid card has no blended shadow. The X11 bounding shape
/// preserves the badge room on displays that can cut the window.
///
/// GTK paints a shadow only inside the window, so the composited card sits in
/// a transparent margin of [`hud_shadow_margin`] pixels that the shadow fades
/// out in. A window as large as the card clipped the shadow at its edge and
/// what was left of it filled the transparent corners of the round card with
/// a grey square (measured under xfwm4 4.20 with its compositor on,
/// `tests/hud_card_wm_shadow.rs`). The margin is the card's CSS margin, so
/// the window measures it with the card.
pub fn hud_stylesheet(card: HudCard, composited: bool) -> String {
    stylesheet(card, composited, false)
}

fn stylesheet(card: HudCard, composited: bool, cut: bool) -> String {
    let card = card.gtk_surface(composited, cut);
    // A CSS border would take room from the content; an inner shadow draws the same line without.
    let edge = (card.border_width > 0).then(|| {
        format!(
            "inset 0 0 0 {}px {}",
            card.border_width,
            css_color(card.border_ink())
        )
    });
    let button_edge = edge.clone().unwrap_or_else(|| "none".to_owned());
    let (window_background, card_background, card_shadow, card_radius, card_margin) = if composited
    {
        (
            "transparent".to_owned(),
            css_color(card.background),
            format!(
                "{}0 {}px {}px {}",
                edge.map_or(String::new(), |edge| edge + ", "),
                card.shadow_offset_y,
                card.shadow_blur,
                css_rgba(card.shadow)
            ),
            card.radius,
            hud_shadow_margin(card),
        )
    } else {
        let solid = css_color(card.background);
        let edge = edge.unwrap_or_else(|| "none".to_owned());
        (
            solid.clone(),
            solid,
            edge,
            card.radius,
            if cut { hud_shadow_margin(card) } else { 0 },
        )
    };
    let [x1, y1, x2, y2] = card.fade_in_points();
    format!(
        "window.tessera-hud-window {{
        background-color: {window_background};
        box-shadow: none;
        border: none;
        padding: 0;
        margin: 0;
    }}
    .tessera-hud-card {{
        background-color: {card_background};
        border-radius: {card_radius}px;
        border: none;
        box-shadow: {card_shadow};
        padding: {top}px {right}px {bottom}px {left}px;
        margin: {card_margin}px;
    }}
    .tessera-hud-card.tessera-hud-comparison {{
        padding: {swap_top}px {swap_x}px {swap_bottom}px;
    }}
    .tessera-hud-title {{
        color: {text};
        font-size: {title_size};
        font-weight: {title_weight};
        margin: 0;
        padding: 0;
    }}
    .tessera-hud-detail {{
        color: {detail};
        font-size: {detail_size};
        font-weight: {detail_weight};
        margin: 0;
        padding: 0;
    }}
    .tessera-hud-name {{
        color: {text};
        font-size: {detail_size};
        font-weight: {title_weight};
        margin: 0;
        padding: 0;
    }}
    .tessera-hud-card button {{
        min-height: {button_height}px;
        padding: 0 {button_padding}px;
        border: none;
        border-radius: {button_radius}px;
        box-shadow: {button_edge};
        text-shadow: none;
        background: {button_fill};
        color: {button_text};
        font-size: {button_size};
        font-weight: {button_weight};
    }}
    .tessera-hud-card button:hover, .tessera-hud-card button:active {{
        background: {button_hover};
    }}
    .tessera-hud-window .tessera-card-badge {{
        {shadow}
    }}
    {entrance}",
        swap_top = tessera_ui::hud::SWAP_CARD_PADDING_TOP,
        swap_bottom = tessera_ui::hud::SWAP_CARD_PADDING_BOTTOM,
        swap_x = tessera_ui::hud::SWAP_CARD_PADDING_X,
        shadow = badge_shadow(),
        button_height = HUD_BUTTON.height,
        button_padding = HUD_BUTTON.padding,
        button_radius = HUD_BUTTON.radius,
        button_fill = css_color(HUD_BUTTON.fill),
        button_hover = css_color(HUD_BUTTON.hover),
        button_text = css_color(HUD_BUTTON.text),
        button_size = points(HUD_BUTTON.font_size),
        button_weight = HUD_BUTTON.font_weight.css(),
        top = card.padding_top,
        right = card.padding_right,
        bottom = card.padding_bottom,
        left = card.padding_left,
        text = css_color(card.text),
        title_size = points(card.title_font_size),
        title_weight = card.title_font_weight.css(),
        detail = css_color(card.detail),
        detail_size = points(card.detail_font_size),
        detail_weight = card.detail_font_weight.css(),
        entrance = if HudCard::gtk_composites(composited) {
            ENTRANCE
                .map(|name| format!(
                    ".{name} {{ animation: {name} {ms}ms cubic-bezier({x1}, {y1}, {x2}, {y2}); }}
    @keyframes {name} {{ from {{ opacity: 0; transform: scale({scale}); }} to {{ opacity: 1; transform: none; }} }}",
                    ms = card.fade_in_ms,
                    scale = f64::from(card.fade_in_scale_percent) / 100.0,
                ))
                .join("\n    ")
        } else {
            // The window is as opaque as the card there: fading the card alone
            // would show the empty window colour before the content.
            String::new()
        },
    )
}

/// The font size of the HUD in points, from the card's logical pixels.
///
/// CSS multiplies `pt` by the display's DPI and leaves `px` alone, so a font
/// size in points follows the desktop's text scaling and the HUD grows with
/// the rest of the interface (WCAG 1.4.4). 96 DPI is the reference: a logical
/// pixel is 0.75 points.
pub(super) fn points(pixels: u32) -> String {
    let points = f64::from(pixels) * 0.75;
    if (points.fract()).abs() < f64::EPSILON {
        format!("{}pt", points as u32)
    } else {
        format!("{points}pt")
    }
}

/// What a HUD adds to the display it is shown on: its stylesheet and the
/// listener that keeps the stylesheet in step with compositing.
///
/// Both belong to the display, not to the HUD window, so they outlive it
/// unless taken off again.
pub(super) struct DisplayStyle {
    pub(super) display: gtk4::gdk::Display,
    pub(super) provider: gtk4::CssProvider,
    pub(super) composited: glib::SignalHandlerId,
}

impl DisplayStyle {
    /// Adds the stylesheet of `card` to the default display, if there is one.
    pub(super) fn install(card: HudCard, can_cut: bool) -> Option<Self> {
        let display = gtk4::gdk::Display::default()?;
        let provider = gtk4::CssProvider::new();
        let css = move |display: &gtk4::gdk::Display| {
            let composited = display.is_composited();
            stylesheet(card, composited, can_cut && !composited)
        };
        provider.load_from_string(&css(&display));
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        // Xfwm4 starts or stops compositing between two announcements; a
        // stylesheet picked once would leave a translucent card on an
        // opaque root window, which reads as a black bar.
        let composited = display.connect_composited_notify({
            let provider = provider.clone();
            move |display| {
                provider.load_from_string(&css(display));
            }
        });

        Some(Self {
            display,
            provider,
            composited,
        })
    }

    /// Takes the stylesheet and the listener off the display again.
    pub(super) fn remove(self) {
        self.display.disconnect(self.composited);
        gtk4::style_context_remove_provider_for_display(&self.display, &self.provider);
    }
}
