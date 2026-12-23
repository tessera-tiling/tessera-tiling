// SPDX-License-Identifier: GPL-3.0-or-later
//! The CSS of the GTK peers: the classes the factory sets and the rules it loads from the core's drawn values.

use super::*;
use tessera_ui_tables::gtk::SMALL_MUTED_LIGHT;

/// The class of the tinted column of the sidebar (`style.rs`).
pub(super) const SIDEBAR_CLASS: &str = "tessera-sidebar";

/// The class of the slider of a number row (a look that builds its own scale is reached by the
/// window selector): the theme's padding around a scale would make its
/// line taller than the box beside it, which sets the height of the row.
pub(super) const KNOB_CLASS: &str = "tessera-knob";

/// The class of the board of area cards. Its cards keep the inner margin of the drawn card on
/// every side, as the resolver does: a card's slot is its frame plus that margin.
pub(in crate::peers) const BOARD_CLASS: &str = "tessera-board";

/// The class of a row with the rule above it the core declares (`.list > .row + .row`).
pub(in crate::peers) const DIVIDED_CLASS: &str = "tessera-divided";
/// The title of a group that is a row of a card: it stands inside the pad of the row.
pub(in crate::peers) const ROW_TITLE_CLASS: &str = "tessera-row-title";

/// The reason line of a dialog footer. A sentence wraps to two lines in the width the buttons
/// leave, so the line keeps room for both and the card keeps its height as the reason comes and
/// goes (`FOOTER_REASON_MIN_HEIGHT`).
pub(super) const FOOTER_REASON_CLASS: &str = "tessera-footer-reason";

/// The rules of the peers themselves, after the stylesheet of the look's table: a row GTK wraps
/// around a widget has no padding of its own, and the board of cards is laid out as the
/// resolver says: a card keeps the margin the core gives it (`margin_of`: the drawn card's
/// margin, none for a flush card such as an area card), no padding of the
/// theme's `flowboxchild` around a slot, and inside a card's frame the padding of the drawn
/// card. The resolver counts no border, so the frame is an inner outline: it takes no room.
/// The group frame draws the one border and radius of a framed list: its cards (the rows) are bare,
/// and the selector matches the specificity of the card fill in the stylesheet of the look, which
/// the two providers (same priority) would otherwise leave on top.
pub(super) fn peer_rules(drawn: &DrawnValues) -> String {
    let row_padding = frame_row_padding();
    // A health card holds the box of its look: the padding and, between its glyph and its
    // text, the gap the core reserves (`Solver::pad`).
    let status = drawn.look_box(Look::StatusBanner).map_or_else(String::new, |status| {
        format!(
            "window.tessera-preferences .{CARD_CLASS}.tessera-health-card {{ padding: {}px {}px; \
             border-spacing: {}px; }}\n",
            status.padding_block,
            status.padding_inline,
            status.gap.unwrap_or_default(),
        )
    });
    format!(
        ".{ROW_CLASS} {{ padding: {NO_PADDING}; }}\n\
         frame.tessera-group-frame {{ border: {NO_BORDER}; outline: {width}px solid {border}; outline-offset: -{width}px; }}\n\
         window.tessera-preferences.{COMPACT_CLASS} frame.tessera-group-frame list row.{ROW_CLASS} {{ padding: {row_padding}; }}\n\
         window.tessera-preferences:not(.tessera-adw) frame.tessera-group-frame .{CARD_CLASS} {{ background-color: transparent; border: none; \
         border-radius: {SQUARE_RADIUS}; padding: {NO_PADDING}; margin: {NO_MARGIN}; box-shadow: none; }}\n\
         window.tessera-preferences .{CARD_CLASS}.tessera-flush {{ margin: {NO_MARGIN}; }}\n\
         window.tessera-preferences .{CARD_CLASS}.tessera-detail {{ padding: {detail}px; border: {width}px solid {border}; }}\n\
         window.tessera-preferences .{CARD_CLASS}.tessera-identity {{ padding: {identity_block}px {identity_inline}px; }}\n\
         window.tessera-preferences .tessera-boxed {{ border: {width}px solid {border}; }}\n\
         window.tessera-preferences .{DIVIDED_CLASS} {{ border-top: {width}px solid {border}; }}
         window.tessera-preferences .tessera-knobs-divided {{ border-top: {width}px solid {border}; padding-top: {knobs_top}px; }}\n\
         window.tessera-preferences .tessera-actions-divided {{ border-top: {width}px solid {border}; padding-top: {actions_top}px; }}\n\
         window.tessera-preferences .tessera-actions-divided button.flat {{ padding-left: {action_inline}px; padding-right: {action_inline}px; font-weight: {WEIGHT_MEDIUM}; }}\n\
         scale.{KNOB_CLASS}, window.tessera-preferences scale {{ padding: {NO_PADDING}; margin: {NO_MARGIN}; }}\n\
         .{BOARD_CLASS} {{ padding: {NO_PADDING}; }}\n\
         window.tessera-preferences button.tessera-icon-button {{ padding: {NO_PADDING}; }}\n\
         .tessera-shortcut-row, window.tessera-preferences .tessera-shortcut-row {{ min-height: {row_least}px; }}\n\
         window.tessera-preferences .{CARD_CLASS}.tessera-card-bare {{ padding: {NO_PADDING}; }}\n\
         .tessera-flow-child {{ padding: {NO_PADDING}; margin: {NO_MARGIN}; }}\n\
         .{FOOTER_REASON_CLASS} {{ min-height: {FOOTER_REASON_MIN_HEIGHT}; }}\n\
         .{BOARD_CLASS} .{CARD_CLASS} {{ border-width: {NO_BORDER}; \
         outline: {width}px solid {border}; outline-offset: -{width}px; }}\n\
         .{BOARD_CLASS} .{CARD_CLASS}.tessera-flush {{ margin: {NO_MARGIN}; }}\n\
         .{SIDEBAR_CLASS} entry, .{SIDEBAR_CLASS} entry text {{ min-width: {NO_MIN_SIZE}; }}\n",
        width = drawn.card.border_width,
        border = GnomeHig.color(Color::Separator),
        detail = drawn.layouts.detail_padding,
        knobs_top = drawn.layouts.knobs_padding_top,
        actions_top = drawn.layouts.actions_padding_top,
        action_inline = drawn.layouts.action_padding_inline,
        identity_block = drawn.identity.padding_block,
        identity_inline = drawn.identity.padding_inline,
        row_least = drawn.shortcut_row.min_height.unwrap_or(0),
    ) + &status
        + &pill_rules(drawn)
}

/// The class a pill look is drawn in (`None` for a look that is no pill).
/// The least width of a pop-up that shows its words, not a choice.
pub(super) const MOVE_TO_CHOOSER_MIN_WIDTH: i32 = 130;

pub(in crate::peers) fn pill_class(look: Look) -> Option<&'static str> {
    Some(match look {
        Look::Tag(TagTone::Muted) => "tessera-pill-muted",
        Look::Tag(TagTone::Brand) => "tessera-pill-brand",
        Look::Here => "tessera-pill-here",
        Look::Effect => "tessera-pill-effect",
        Look::Code => "tessera-pill-code",
        Look::Command => "tessera-pill-command",
        Look::NavBadge(level) => nav_badge_class(level),
        // A key cap is drawn as the recorder draws its caps.
        Look::Keycap => "keycap",
        _ => return None,
    })
}

/// Every level a sidebar badge is drawn in.
const NAV_BADGE_LEVELS: [Level; 4] = [Level::Info, Level::Success, Level::Warning, Level::Failure];

/// The class of the sidebar badge (`.nav-badge`) of `level`: the pill of `DrawnValues::nav_badge`
/// filled and inked in the colour of the level.
pub(crate) const fn nav_badge_class(level: Level) -> &'static str {
    match level {
        Level::Info => "tessera-nav-badge-info",
        Level::Success => "tessera-nav-badge-success",
        Level::Warning => "tessera-nav-badge-warning",
        Level::Failure => "tessera-nav-badge-failure",
    }
}

/// Every class `nav_badge_class` gives, so a badge that changes level drops the one it had.
pub(crate) fn nav_badge_classes() -> impl Iterator<Item = &'static str> {
    NAV_BADGE_LEVELS.into_iter().map(nav_badge_class)
}

/// The pills the core declares (`.tag`, `.here`, `.fx`, `code`, `.codeline code`): the shape,
/// padding, weight and size of each from its drawn values, the colours from the scheme of the
/// brand and of the field, light first and dark under the dark class.
pub(super) fn pill_rules(drawn: &DrawnValues) -> String {
    let shape = |class: &str, values: &TagValues, mono: bool| {
        format!(
            ".{class} {{ border-style: solid; border-width: {}px; border-radius: {}px; \
             padding: {}px {}px; min-height: {NO_MIN_SIZE}; min-width: {NO_MIN_SIZE}; background-image: none; \
             box-shadow: none; font-size: {}%; font-weight: {};{} }}\n",
            values.border_width,
            values.radius,
            values.padding_block,
            values.padding_inline,
            values.text_percent,
            values.text_weight.css(),
            if mono { " font-family: monospace;" } else { "" },
        )
    };
    let ink = |class: &str, outline: &str, fill: &str, color: &str| {
        format!(
            ".{class} {{ border-color: {outline}; background-color: {fill}; color: {color}; }}\n"
        )
    };
    let separator = GnomeHig.color(Color::Separator);
    let secondary = GnomeHig.color(Color::SecondaryText);
    let text = GnomeHig.color(Color::Text);
    let mut css = String::new();
    let (track, chosen, ink_role) = drawn.levels();
    css += &format!(
        "button.permission-level.permission-level.permission-level.permission-level {{background-image:none;background-color:{};}} button.permission-level.permission-level.permission-level.permission-level:checked {{background-image:none;background-color:{};color:{};}}",
        GnomeHig.color(track),
        GnomeHig.color(chosen),
        GnomeHig.color(ink_role)
    );
    let tile = drawn.icon_tile();
    css += &format!(
        ".tessera-icon-tile {{ border-radius: {}px; background-color: {}; color: {}; }}\n",
        tile.radius,
        GnomeHig::spec_theme_css(tile.fill),
        GnomeHig::spec_theme_css(tile.ink)
    );
    css += &shape("tessera-pill-muted", &drawn.areas.tag, false);
    css += &shape("tessera-pill-brand", &drawn.areas.tag, false);
    css += &shape("tessera-pill-here", &drawn.areas.here, false);
    css += &shape("tessera-pill-effect", &drawn.rules.effect, false);
    css += &shape("tessera-pill-code", &drawn.rules.code, true);
    css += &shape("tessera-pill-command", &drawn.well.code, true);
    // The theme's named colours, so the warning and the failure follow the theme in force.
    for level in NAV_BADGE_LEVELS {
        let class = nav_badge_class(level);
        css += &shape(class, &drawn.nav_badge.pill, false);
        for (prefix, dark) in [("", false), ("tessera-dark .", true)] {
            let (fill, text) = drawn.nav_badge.colors(level, dark);
            let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
            css += &ink(
                &format!("{prefix}{class}"),
                "transparent",
                &hex(fill),
                &hex(text),
            );
        }
    }
    for (scope, dark) in [("", false), ("tessera-dark .", true)] {
        let accent = ColorSpec::role(Color::Accent);
        let brand = GnomeHig::spec_css(accent, dark);
        let scheme = if dark { &drawn.dark } else { &drawn.light };
        let soft = GnomeHig::spec_css(scheme.accent_soft, dark);
        let field = GnomeHig::spec_css(scheme.field, dark);
        let line = |class: &str| format!("{scope}{class}");
        css += &ink(
            &line("tessera-pill-muted"),
            &separator,
            "transparent",
            if dark { &secondary } else { SMALL_MUTED_LIGHT },
        );
        css += &format!(".{} {{ color: {text}; }}\n", line("tessera-pill-ink"));
        css += &ink(&line("tessera-pill-brand"), &brand, "transparent", &brand);
        css += &ink(&line("tessera-pill-here"), &brand, "transparent", &brand);
        css += &ink(&line("tessera-pill-effect"), &brand, &soft, &brand);
        css += &ink(&line("tessera-pill-code"), &separator, &field, &text);
        css += &ink(&line("tessera-pill-command"), &separator, &field, &text);
        css += &format!(".{scope}tessera-info-success {{ color: {brand}; }}\n");
    }
    css
}

/// The stylesheet of the drawn content, on the display for as long as the factory lives and
/// loaded again when the drawn values change.
pub(in crate::peers) struct Style {
    pub(super) display: Option<gtk4::gdk::Display>,
    pub(super) provider: gtk4::CssProvider,
    pub(super) loaded: Cell<Option<DrawnValues>>,
}

impl Style {
    pub(super) fn install() -> Rc<Self> {
        let provider = gtk4::CssProvider::new();
        let display = gtk4::gdk::Display::default();
        if let Some(display) = &display {
            let fallback = gtk4::CssProvider::new();
            fallback.load_from_string(&crate::preferences::style::fallback_theme_colors());
            gtk4::style_context_add_provider_for_display(
                display,
                &fallback,
                gtk4::STYLE_PROVIDER_PRIORITY_FALLBACK,
            );
            gtk4::style_context_add_provider_for_display(
                display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            crate::preferences::style::install_user_accent();
        }
        Rc::new(Self {
            display,
            provider,
            loaded: Cell::new(None),
        })
    }

    pub(in crate::peers) fn sync(&self, drawn: &DrawnValues) {
        if self.loaded.get().as_ref() == Some(drawn) {
            return;
        }
        let css = GnomeHig.stylesheet(drawn) + &peer_rules(drawn);
        self.provider.load_from_string(&css);
        self.loaded.set(Some(*drawn));
    }
}

impl Drop for Style {
    fn drop(&mut self) {
        if let Some(display) = &self.display {
            gtk4::style_context_remove_provider_for_display(display, &self.provider);
        }
    }
}
