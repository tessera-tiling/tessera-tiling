// SPDX-License-Identifier: GPL-3.0-or-later
//! The parity stylesheet of the libadwaita chrome: the rules that give the sidebar, the compact
//! band and the cards the values the core solves, installed on the window.

use gtk4::prelude::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Color, Measure};
use tessera_ui_tables::adwaita::Libadwaita;

/// The sidebar focus ring: the system accent in both schemes, so a GNOME accent change recolours it.
/// In the dark scheme the accent is lightened with white so the ring keeps 3:1 on the dark row.
pub(super) fn sidebar_focus_rule(window: &str) -> String {
    let dark = tessera_ui_tables::gtk::chrome::FOCUS_DARK;
    format!(
        "{window} .tessera-sidebar .navigation-sidebar row:focus-visible {{ outline-color: @accent_color; }}\n\
         {window}.tessera-provider-dark .tessera-sidebar .navigation-sidebar row:focus-visible, \
         {window}.tessera-provider-dark .tessera-sidebar .navigation-results button:focus-visible \
         {{ outline-color: {dark}; }}",
    )
}

/// The libadwaita parity stylesheet: card radius/padding, window list selection tint, rule row & criteria chips, spinner/scale
/// sizing, AI status banner accent border, flat disclosure rows, and compact nav/header rules.
/// A card pads by the core's `drawn.card`, the box the layout solver reads: sheet and solved tree cannot disagree.
pub(super) fn parity_css(drawn: &DrawnValues) -> String {
    let w = "window.tessera-adw";
    let focus = sidebar_focus_rule(w);
    let secondary = Libadwaita.color(Color::SecondaryText);
    let selection = Libadwaita.color(Color::Selection);
    let separator = Libadwaita.color(Color::Separator);
    let sidebar = Libadwaita.color(Color::Sidebar);
    let rule_row = Libadwaita.metric(Measure::RuleRowMinHeight);
    let fold_height = Libadwaita.metric(Measure::ControlHeight);
    let fold_inline = drawn
        .card
        .padding_inline
        .saturating_sub(Libadwaita.metric(Measure::Hairline));
    let control_radius = format!("{}px", drawn.control_radius);
    let card_block = drawn.card.padding_block;
    let card_inline = drawn.card.padding_inline;
    Libadwaita.fill_lengths(&format!(
        "{w} .tessera-sidebar .navigation-sidebar row {{ min-height: %NAV_ROW%; }}\n\
         /* Greybird paints the selected label white: under 4.5:1 on its blue and on a light wash. */\n\
         {w} .tessera-sidebar .navigation-sidebar row:selected {{ \
          background-color: %SIDEBAR_SELECTED_TINT%; background-image: none; \
          color: @window_fg_color; }}\n\
         {w} .tessera-sidebar .navigation-sidebar row:selected label:not(.tessera-nav-badge) {{ \
          color: @window_fg_color; font-weight: {selected_weight}; }}\n\
         {focus}\n\
         {w} .tessera-compact-nav, {w} .tessera-sidebar .tessera-search-bar \
         {{ background-color: {sidebar}; }}\n\
         {w} .tessera-sidebar entry.search {{ min-height: %NAV_ROW%; font-size: %BODY_FONT%; }}\n\
         {w} .tessera-sidebar list > label.tessera-group-title \
         {{ color: {secondary}; font-size: {caption_em}em; letter-spacing: {tracking}em; font-weight: {caption_weight}; padding: %GROUP_PAD_TOP% %GROUP_PAD_SIDE% %GROUP_PAD_BOTTOM%; }}\n\
         {w} .tessera-drawn-card, {w} .tessera-area-card, {w} .tessera-catalog-card, \
         {w} .tessera-catalog, {w} .tessera-identity, {w} .tessera-area-bulk, \
         {w} list.boxed-list {{ border-radius: %CARD_RADIUS%; border-color: {separator}; box-shadow: none; }}\n\
         {w} .tessera-drawn-card:not(.tessera-card-bare):not(.tessera-identity):not(.tessera-health-card) {{ padding: {card_block}px {card_inline}px; }}\n\
         {w} .tessera-area-card {{ padding: %AREA_CARD_PAD%; }}\n\
         {w} .tessera-area-card dropdown > button \
         {{ font-size: %BODY_FONT%; font-weight: normal; min-height: %BUTTON_SIDE%; }}\n\
         {w} .tessera-area-card .tessera-area-card-name {{ font-size: %ROW_TITLE_FONT%; font-weight: {area_name_weight}; }}\n\
         {w} list.tessera-window-list > row {{ min-height: %NAV_ROW%; padding: 0; border: none; }}\n\
         {w} list.tessera-window-list > row.tessera-area-selected, \
         {w} .tessera-area-selected {{ background-color: {selection}; }}\n\
        {w} headerbar {{ min-height: %HEADER_HEIGHT%; }}\n\
        {w} headerbar.tessera-sidebar-header windowhandle, {w} headerbar.tessera-sidebar-header \
        {{ background-image: none; box-shadow: none; border: none; margin: 0; padding: 0; }}\n\
        {w} headerbar.tessera-sidebar-header windowhandle > box {{ padding: 0; }}\n\
        {w} headerbar.tessera-sidebar-header windowtitle {{ margin: 0 %SIDEBAR_INSET%; }}\n\
        {w} .tessera-compact-nav {{ border-bottom: %HAIRLINE% solid {separator}; }}\n\
         {w} row.tessera-rule-row, {w} .tessera-rule-row {{ min-height: {rule_row}px; }}\n\
         {w} .tessera-drawn-chip, {w} .tessera-check-chip, \
         {w} .tessera-rule-row .tessera-tag {{ border-radius: {control_radius}; }}\n\
         {w} spinbutton {{ min-width: %NUMBER_WIDTH%; min-height: %ENTRY_HEIGHT%; border-radius: %ENTRY_RADIUS%; }}\n\
         {w} scale {{ min-width: %SLIDER_WIDTH%; min-height: %SLIDER_HEIGHT%; }}\n\
         {w} .tessera-strip, {w} .tessera-status-banner \
         {{ border-left: %BANNER_BAR% solid {status_edge}; border-radius: %CARD_RADIUS%; }}\n\
         {w} .tessera-strip.on {{ border-left-color: {status_on_edge}; }}\n\
         {w} button.toggle.tessera-fold \
         {{ min-height: {fold_height}px; padding: 0 {fold_inline}px; background: none; border: none; box-shadow: none; }}\n\
        {w} .tessera-compact-nav {{ padding: %COMPACT_NAV_PAD_V% %SIDEBAR_INSET%; }}\n\
         {w} .tessera-drawn-card row > box.header {{ margin-left: 0; margin-right: 0; }}\n\
         {w} .tessera-drawn-card > box > box:first-child > separator:first-child \
         {{ min-height: %NONE%; background: none; margin: 0; }}\n\
         {w} .tessera-drawn-card:not(.tessera-row-card) > box > box > separator + box \
         {{ margin-top: %FORM_ROW_GAP%; }}\n",
        selected_weight = DesignValues::NAV_SELECTED_WEIGHT.css(),
        caption_em = DesignValues::ADWAITA_NAV_CAPTION_EM,
        tracking = DesignValues::NAV_CAPTION_TRACKING_EM,
        caption_weight = DesignValues::NAV_CAPTION_WEIGHT.css(),
        area_name_weight = DesignValues::ADWAITA_AREA_NAME_WEIGHT.css(),
        status_edge = Libadwaita.color(DrawnValues::status_banner_edge(false)),
        status_on_edge = Libadwaita.color(DrawnValues::status_banner_edge(true)),
    ))
}

pub(super) fn install_parity_style(window: &gtk4::ApplicationWindow, drawn: &DrawnValues) {
    let css = parity_css(drawn);
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&css);
    gtk4::style_context_add_provider_for_display(
        &WidgetExt::display(window),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );
    // The shared sheet adds its search-bar padding at this same priority, later: only a higher
    // one lets the libadwaita field sit where the prototype puts it.
    let search = gtk4::CssProvider::new();
    search.load_from_string(&Libadwaita.fill_lengths(
        "window.tessera-adw .tessera-sidebar .tessera-search-bar { padding: %SEARCH_PAD_TOP% %SIDEBAR_INSET% %SEARCH_PAD_BOTTOM%; }",
    ));
    gtk4::style_context_add_provider_for_display(
        &WidgetExt::display(window),
        &search,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 3,
    );
    window.connect_destroy(move |window| {
        gtk4::style_context_remove_provider_for_display(&WidgetExt::display(window), &provider);
        gtk4::style_context_remove_provider_for_display(&WidgetExt::display(window), &search);
    });
}

#[cfg(test)]
mod band_tests {
    use super::*;

    #[test]
    fn the_compact_band_takes_the_sidebar_role_in_both_schemes() {
        let rule = format!(
            "window.tessera-adw .tessera-compact-nav, window.tessera-adw .tessera-sidebar .tessera-search-bar \
         {{ background-color: {}; }}",
            Libadwaita.color(Color::Sidebar)
        );
        assert!(
            parity_css(&DrawnValues::DEFAULT).contains(&rule),
            "the band has no sidebar role rule"
        );
    }

    /// The sheet pads a card by the box the core solves it with, for every design's values
    /// and for values nobody declared: a literal in the sheet would diverge from one of them.
    #[test]
    fn the_sheet_pads_a_card_by_the_cores_card_box() {
        use tessera_ui::provider::Design;
        let mut custom = DrawnValues::DEFAULT;
        custom.card.padding_block = 7;
        custom.card.padding_inline = 23;
        let designs = [
            Design::MacOs,
            Design::Windows,
            Design::Gnome,
            Design::Kde,
            Design::Xfce,
        ]
        .map(DrawnValues::for_design);
        for drawn in designs.into_iter().chain([DrawnValues::DEFAULT, custom]) {
            let rule = format!(
                ".tessera-drawn-card:not(.tessera-card-bare):not(.tessera-identity):not(.tessera-health-card) {{ padding: {}px {}px; }}",
                drawn.card.padding_block, drawn.card.padding_inline
            );
            assert!(parity_css(&drawn).contains(&rule), "{rule}");
        }
    }

    /// Dark hover is the native libadwaita row behavior (raised fill, ink text): the
    /// parity sheet pins no `:hover` text color of its own that would leave rows muted.
    #[test]
    fn the_hover_raises_the_text_from_muted_to_ink() {
        use tessera_ui::provider::Design;
        for drawn in [DrawnValues::DEFAULT, DrawnValues::for_design(Design::Gnome)] {
            let css = parity_css(&drawn);
            assert!(
                !css.contains(".navigation-sidebar row:hover"),
                "hover text stays native ink, never a pinned muted"
            );
        }
    }
}
