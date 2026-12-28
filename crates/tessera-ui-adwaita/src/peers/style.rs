// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita style of the peers: the CSS overrides from the core's table and the one-line chosen text.

use super::*;

pub(super) struct Style {
    pub(super) display: Option<gtk4::gdk::Display>,
    pub(super) provider: gtk4::CssProvider,
    pub(super) overrides: gtk4::CssProvider,
}

/// The chosen text of a card's layout drop-down on one line at its natural width, and no wider
/// than its longest word asks when the card is narrower: the card then keeps the least width of
/// the core instead of the width of the whole name (de "Hauptbereich links" held two cards past
/// the 400 px of the narrow window).
pub(super) fn one_line_chosen_text(dropdown: &gtk4::DropDown) {
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk4::ListItem>() {
            let label = gtk4::Label::builder()
                .wrap(true)
                .wrap_mode(gtk4::pango::WrapMode::WordChar)
                .xalign(0.0)
                .halign(gtk4::Align::Start)
                .build();
            item.set_child(Some(&label));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        if let (Some(label), Some(text)) = (
            item.child().and_downcast::<gtk4::Label>(),
            item.item().and_downcast::<gtk4::StringObject>(),
        ) {
            label.set_text(&text.string());
        }
    });
    dropdown.set_factory(Some(&factory));
}

impl Style {
    pub(super) fn install() -> Self {
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&tessera_ui_tables::adwaita::Libadwaita.stylesheet());
        // GTK 4 CSS has no maximums, so the field's own width is cut in the factory; these
        // are the floors under it. Row-wrapped group cards stack the frame-row, card and
        // holder paddings around one 69px row; the row stays bare. The
        // overrides ride a higher priority than the chrome's parity stylesheet, whose equal
        // priority would otherwise take the last word on the card padding.
        let overrides = gtk4::CssProvider::new();
        overrides.load_from_string(&overrides_css(
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        ));
        let display = gtk4::gdk::Display::default();
        if let Some(display) = &display {
            gtk4::style_context_add_provider_for_display(
                display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
            gtk4::style_context_add_provider_for_display(
                display,
                &overrides,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
            );
            // After the overrides, so the user accent wins where both paint the accent.
            tessera_ui_gtk_toolkit::preferences::install_user_accent();
        }
        Self {
            display,
            provider,
            overrides,
        }
    }

    pub(super) fn apply_drawn(&self, drawn: &tessera_ui::toolkit::drawn::DrawnValues) {
        self.overrides.load_from_string(&overrides_css(drawn));
    }
}

impl Drop for Style {
    fn drop(&mut self) {
        if let Some(display) = &self.display {
            gtk4::style_context_remove_provider_for_display(display, &self.provider);
            gtk4::style_context_remove_provider_for_display(display, &self.overrides);
        }
    }
}

/// The libadwaita override sheet, its colours and header height drawn from the translation table.
pub(super) fn overrides_css(drawn: &tessera_ui::toolkit::drawn::DrawnValues) -> String {
    let table = tessera_ui_tables::adwaita::Libadwaita;
    let css = "window.tessera-adw spinbutton > button \
             { min-width: %SPIN_STEP_WIDTH%; min-height: %NONE%; padding: 0; margin: 0; border: none; }\n\
             window.tessera-adw spinbutton > button image { margin: 0; padding: 0; }\n\
             window.tessera-adw spinbutton > text { min-width: %NONE%; }\n\
             window.tessera-adw dropdown.tessera-card-select > button \
             { font-size: %CARD_SELECT_FONT%; padding-left: %CARD_SELECT_PAD%; padding-right: %CARD_SELECT_PAD%; }\n\
             window.tessera-adw dropdown.tessera-card-select > button arrow { margin-left: %CARD_SELECT_ARROW_GAP%; }\n\
             window.tessera-adw spinbutton { background-color: alpha(currentColor, {FIELD_TINT}); \
             border: none; box-shadow: none; border-radius: %CONTROL_RADIUS%; }\n\
             window.tessera-adw spinbutton > text { padding: 0 %SPIN_TEXT_PAD%; }\n\
             window.tessera-adw colorbutton > button.color { padding-left: 0; padding-right: 0; }\n\
             window.tessera-adw row.tessera-stacked > box.header > box.suffixes { margin-top: %STACKED_SUFFIX_GAP%; }\n\
             window.tessera-adw scale > trough > slider \
             { border: none; box-shadow: none; \
             min-width: %KNOB_SIZE%; min-height: %KNOB_SIZE%; margin: %KNOB_MARGIN%; }\n\
             window.tessera-adw scale > trough \
             { background-color: alpha(currentColor, {TRACK_TINT}); min-height: %TRACK_HEIGHT%; border-radius: %PILL_RADIUS%; }\n\
             window.tessera-adw scale > trough > highlight \
             { border-radius: %PILL_RADIUS%; }\n\
            window.tessera-adw frame.tessera-group-frame list row.tessera-row, \
            window.tessera-adw preferencesgroup list row.tessera-row \
            { padding: 0; margin: 0; border-bottom: none; }\n\
            window.tessera-adw row.tessera-row .tessera-drawn-card, \
            window.tessera-adw row.tessera-row .tessera-drawn-card > box:first-child, \
            window.tessera-adw .tessera-drawn-card.tessera-row-card, \
            window.tessera-adw .tessera-drawn-card.tessera-row-card > box:first-child \
            { padding: 0; margin: 0; }\n\
            window.tessera-adw \
            row.tessera-row .tessera-drawn-card > box > box > box, \
            window.tessera-adw \
            row.tessera-row .tessera-drawn-card > box > box > box > box, \
            window.tessera-adw \
            row.tessera-row .tessera-drawn-card list, \
            window.tessera-adw \
            .tessera-drawn-card.tessera-row-card > box > box > box, \
            window.tessera-adw \
            .tessera-drawn-card.tessera-row-card > box > box > box > box, \
            window.tessera-adw \
            .tessera-drawn-card.tessera-row-card list \
            { padding: 0; }\n\
            window.tessera-adw row.tessera-row .tessera-drawn-card list, \
            window.tessera-adw row.tessera-row .tessera-drawn-card list > row, \
            window.tessera-adw row.tessera-row .tessera-drawn-card row, \
            window.tessera-adw .tessera-drawn-card.tessera-row-card list, \
            window.tessera-adw .tessera-drawn-card.tessera-row-card list > row, \
            window.tessera-adw .tessera-drawn-card.tessera-row-card row \
            { background-color: transparent; background-image: none; box-shadow: none; }\n\
            window.tessera-adw row.tessera-row .tessera-drawn-card row, \
            window.tessera-adw .tessera-drawn-card.tessera-row-card row \
            { margin: 0; padding: 0; }\n\
            window.tessera-adw .tessera-drawn-card row.combo popover listview > row \
            { padding: %MENU_ITEM_PAD_V% %MENU_ITEM_PAD_H%; }\n\
            window.tessera-adw .tessera-drawn-card row.combo popover listview > row:hover \
            { background-color: {HOVER}; }\n\
            window.tessera-adw row .subtitle { font-size: %ROW_SUBTITLE_FONT%; }\n\
            window.tessera-adw row.tessera-row:disabled label, \
            window.tessera-adw .tessera-form-row:disabled label \
            { opacity: 1; color: alpha(@theme_fg_color, %TINT_DISABLED_INK%); }\n\
            window.tessera-adw .tessera-row-card list > row { min-height: %NONE%; }\n\
            window.tessera-adw list > row > .header \
            { padding-top: {ROW_BLOCK}; padding-bottom: {ROW_BLOCK}; }\n\
            window.tessera-adw row:not(.entry) > box.header { border-spacing: {ROW_GAP}; }\n\
            window.tessera-adw.{COMPACT} row:not(.entry) > box.header { border-spacing: {ROW_GAP_COMPACT}; }\n\
            window.tessera-adw .tessera-form-row box.header \
            { min-height: %NONE%; padding-top: {FORM_ROW_BLOCK}; padding-bottom: {FORM_ROW_BLOCK}; }\n\
            window.tessera-adw .tessera-form-row list > row:not(.entry) > box.header \
            { margin-left: 0; margin-right: 0; }\n\
            window.tessera-adw .tessera-form-row list.tessera-pinned-fill > row:not(.entry) > box.header \
            { margin-left: {CARD_INLINE}; margin-right: {CARD_INLINE}; }\n\
            window.tessera-adw .tessera-form-row box.header > box.prefixes \
            { margin: 0; }\n\
            window.tessera-adw .tessera-form-row box.header > box.title \
            { margin: 0; padding: 0; }\n\
            window.tessera-adw .tessera-row-card row > box.header \
            { min-height: %NONE%; padding-top: {ROW_BLOCK}; padding-bottom: {ROW_BLOCK}; }\n\
            window.tessera-adw .tessera-row-card row > box.header > box.title \
            { margin: 0; padding: 0; }\n\
             window.tessera-adw button.tessera-add-row \
             { border-radius: %NONE%; padding: %ADD_ROW_PAD_V% %ADD_ROW_PAD_H%; font-weight: {ACTION_WEIGHT}; }\n\
             window.tessera-adw .tessera-shortcut-row button.flat \
             { padding-left: %NONE%; padding-right: %NONE%; }\n\
             window.tessera-adw scrolledwindow.tessera-boxed.tessera-cycle-scroller \
             { border: none; padding: {BOXED_INSET}; }\n\
             window.tessera-adw list.tessera-cycle-list \
             { border-radius: %CARD_RADIUS%; box-shadow: none; \
             border: %HAIRLINE% solid {SEPARATOR}; }\n\
             window.tessera-adw list.boxed-list > row.tessera-cycle-row.tessera-divided:not(:first-child) \
             { border-top: %HAIRLINE% solid {SEPARATOR}; }\n\
             window.tessera-adw list.boxed-list > row.tessera-cycle-row.tessera-area-current \
             { background-color: alpha(currentColor, {ACTIVE_TINT}); }\n\
             window.tessera-adw list.boxed-list > row.tessera-cycle-row.tessera-area-current\
             :not(.tessera-drop-above):not(.tessera-drop-below) { box-shadow: none; }\n\
             window.tessera-adw list.boxed-list, \
             window.tessera-adw list.boxed-list > row.tessera-cycle-row:focus:not(:focus-visible) \
             { outline: none; }\n\
            window.tessera-adw button.tessera-drawn-chip \
            { min-height: %NONE%; min-width: %NONE%; padding: {CHIP_PAD_V} {CHIP_PAD_H}; border-radius: {CHIP_RADIUS}; border-width: {CHIP_BORDER}; \
            font-size: %CHIP_FONT%; font-weight: {LABEL_WEIGHT}; }\n\
            window.tessera-adw .tessera-mon-nodes button.tessera-drawn-chip \
            { border-radius: {CONTROL_RADIUS}; }\n\
             window.tessera-adw flowbox > flowboxchild.tessera-flow-child \
             { padding: 0; margin: 0; }\n\
             window.tessera-adw flowbox > flowboxchild.tessera-flow-child > checkbutton \
             { padding: 0; }\n\
            window.tessera-adw .tessera-stepper \
            { border: %HAIRLINE% solid {SEPARATOR}; border-radius: %CONTROL_RADIUS%; \
            background-color: alpha(currentColor, {FIELD_TINT}); }\n\
            window.tessera-adw .tessera-stepper > button.tessera-stepper-button \
            { min-width: %BUTTON_SIDE%; min-height: %BUTTON_SIDE%; padding: 0; margin: 0; border: none; \
            border-radius: %NONE%; background: none; box-shadow: none; font-size: %STEPPER_FONT%; }\n\
            window.tessera-adw .tessera-stepper > button.tessera-stepper-button:hover:not(:disabled) \
            { background-color: alpha(currentColor, {ACTIVE_TINT}); }\n\
            window.tessera-adw .tessera-stepper > entry.tessera-stepper-value \
            { min-height: 0; padding: 0; font-weight: {VALUE_WEIGHT}; border-radius: %NONE%; background: none; \
            box-shadow: none; outline: none; }\n\
            window.tessera-adw .tessera-stepper > entry.tessera-stepper-value > text \
            { min-width: %STEPPER_VALUE_WIDTH%; }\n\
            window.tessera-adw {SEG} \
            { padding: %SEGMENT_PAD%; background-color: alpha(currentColor, {FIELD_TINT}); \
            border: %HAIRLINE% solid {SEPARATOR}; border-radius: %CONTROL_RADIUS%; }\n\
            window.tessera-adw {SEG} flowboxchild { padding: 0; margin: 0; }\n\
            window.tessera-adw {SEG} .tessera-drawn-chip \
            { min-height: %SEGMENT_CHIP_MIN%; padding: {CHIP_PAD_V} {CHIP_PAD_H}; border: none; border-radius: {CONTROL_RADIUS}; \
            background: none; box-shadow: none; font-size: %BODY_FONT%; font-weight: {VALUE_WEIGHT}; }\n\
            window.tessera-adw {SEG} .tessera-drawn-chip:checked \
            { background-color: {CARD}; box-shadow: %NONE% %HAIRLINE% %SHADOW_BLUR% {SEPARATOR}; \
            font-weight: {ACTION_WEIGHT}; outline: none; }\n\
            window.tessera-adw list.tessera-window-list \
            { background-color: {CARD}; border: %HAIRLINE% solid {SEPARATOR}; \
            border-radius: %CARD_RADIUS%; }\n\
            window.tessera-adw row label.title { font-weight: {LABEL_WEIGHT}; }\n\
            window.tessera-adw row label.subtitle { font-weight: {VALUE_WEIGHT}; }\n\
            window.tessera-adw headerbar { min-height: {TITLEBAR_HEIGHT}px; padding: 0 %HEADERBAR_PAD%; margin: 0; border-width: %NONE%; }\n\
            window.tessera-adw headerbar windowcontrols button { min-height: %WINDOW_CONTROL%; min-width: %WINDOW_CONTROL%; padding: 0; margin: 0; }\n\
            window.tessera-adw headerbar switch { margin: 0; }\n\
            window.tessera-adw preferencespage clamp > box { margin-top: %PAGE_TOP_GAP%; margin-bottom: {PAGE_BOTTOM}px; margin-left: {PAGE_PAD}px; margin-right: {PAGE_PAD}px; }\n\
            window.tessera-adw preferencespage.{BARE_END} clamp > box { margin-bottom: {PAGE_TAIL}px; }\n\
            window.tessera-adw preferencesgroup > box > box.header { min-height: %NONE%; padding: 0; margin: 0; }\n\
            window.tessera-adw preferencesgroup > box > box > label.heading { padding: 0; margin: 0; min-height: %HEADING_LINE%; line-height: %HEADING_LINE%; }\n\
            window.tessera-adw label.heading { color: {TEXT}; }\n";
    let mut css = table
        .fill_drawn_lengths(css, drawn)
        .replace(
            "{FIELD_TINT}",
            &DesignValues::ADWAITA_FIELD_TINT.to_string(),
        )
        .replace(
            "{TRACK_TINT}",
            &DesignValues::ADWAITA_TRACK_TINT.to_string(),
        )
        .replace(
            "{ACTIVE_TINT}",
            &DesignValues::ADWAITA_ACTIVE_TINT.to_string(),
        )
        .replace(
            "{ACTION_WEIGHT}",
            &DesignValues::ADWAITA_ACTION_WEIGHT.css().to_string(),
        )
        .replace(
            "{LABEL_WEIGHT}",
            &DesignValues::ADWAITA_LABEL_WEIGHT.css().to_string(),
        )
        .replace(
            "{VALUE_WEIGHT}",
            &DesignValues::ADWAITA_VALUE_WEIGHT.css().to_string(),
        )
        .replace(
            "{TITLEBAR_HEIGHT}",
            &table.metric(Measure::TitlebarHeight).to_string(),
        )
        // The last group's margin and the page's tail (`.page` bottom padding): 22 + 90; a page
        // that ends in a bare list keeps the tail alone.
        .replace(
            "{PAGE_BOTTOM}",
            &DrawnValues::page_bottom_margin(table.spacing(Spacing::Group), false).to_string(),
        )
        .replace("{PAGE_PAD}", &drawn.page_padding_compact.to_string())
        .replace(
            "{PAGE_TAIL}",
            &DrawnValues::page_bottom_margin(table.spacing(Spacing::Group), true).to_string(),
        )
        .replace(
            "{BARE_END}",
            tessera_ui_gtk_toolkit::preferences::BARE_END_CLASS,
        )
        .replace("{SEPARATOR}", &table.color(Color::Separator))
        .replace("{HOVER}", &table.color(Color::Hover))
        .replace("{TEXT}", &table.color(Color::Text))
        .replace("{CARD}", &table.color(Color::Card))
        // Preserve the shared boxed scroller's allocation while the list draws the border.
        .replace("{BOXED_INSET}", &format!("{}px", drawn.card.border_width))
        .replace("{CARD_INLINE}", &format!("{}px", drawn.card.padding_inline))
        // The block pad the core gives a row (`container_hints`): the row stands it above and
        // below its words, so a title or description that wraps grows the row, not into its edge.
        .replace(
            "{ROW_BLOCK}",
            &format!(
                "{}px",
                tessera_ui::toolkit::drawn::DrawnValues::list_row()
                    .padding
                    .block
            ),
        )
        .replace(
            "{FORM_ROW_BLOCK}",
            &format!(
                "{}px",
                drawn
                    .look_box(Look::FormRow)
                    .map_or(0, |pad| pad.padding_block)
            ),
        )
        // Between the text of a row and its control: a libadwaita row spaces its header itself.
        .replace("{COMPACT}", tessera_ui_gtk_toolkit::peers::COMPACT_CLASS)
        .replace("{ROW_GAP}", &format!("{}px", table.spacing(Spacing::Row)))
        .replace(
            "{ROW_GAP_COMPACT}",
            &format!("{}px", table.spacing(Spacing::RowCompact)),
        )
        .replace("{CHIP_PAD_V}", &format!("{}px", drawn.chip.padding_block))
        .replace("{CHIP_PAD_H}", &format!("{}px", drawn.chip.padding_inline))
        .replace("{CHIP_RADIUS}", &format!("{}px", drawn.chip.radius))
        .replace("{CONTROL_RADIUS}", &format!("{}px", drawn.control_radius))
        .replace("{CHIP_BORDER}", &format!("{}px", drawn.chip.border_width))
        .replace("{SEG}", AREA_SEGMENT_STYLE);
    css.push_str(&table.toast_css());
    css.push_str(&tessera_ui_gtk_toolkit::preferences::style::level_rules(
        drawn,
    ));
    css
}
