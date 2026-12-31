// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita value of every semantic name `tessera-ui` gives chrome: the one place of this
//! crate that holds a native design value of the libadwaita look.
//!
//! The values are logical pixels of the Adwaita stylesheet and of the widgets that carry the
//! name: `AdwPreferencesPage` (24 px between its groups), `AdwActionRow` (a row of 50 px),
//! `AdwHeaderBar` and `AdwToolbarView` (a bar of 47 px), `AdwNavigationSplitView` (a sidebar of
//! at least 180 px). A name no libadwaita widget carries takes the value of the GNOME HIG the
//! stylesheet follows.

use super::gtk::{DARK_CLASS, GnomeHig, emphasis_colors};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{Level, Look};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::{DrawnValues, SchemeValues};
use tessera_ui::toolkit::focus_ring::{self, Ringed};
use tessera_ui::toolkit::layout::{ShellFrame, TranslationTable, Weight};
use tessera_ui::toolkit::names::{Color, ControlSize, Measure, Spacing, Text};

/// The prototype's dark card (`--card` of the GNOME block, 52,52,55), opaque. The theme's own dark
/// card is white at 0.08, which GTK composites to 51,51,55 over the window, or to 52,52,56 at
/// any higher alpha; no theme colour reaches 52,52,55. The light card is the theme's opaque white.
const DARK_CARD: &str = "#343437";

/// The libadwaita translation of the semantic names.
#[derive(Clone, Copy, Debug, Default)]
pub struct Libadwaita;

impl TranslationTable for Libadwaita {
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            Spacing::RowPadV => DesignValues::LIST_ROW_PAD_BLOCK,
            _ => DesignValues::spacing(name),
        }
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        DesignValues::control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        DesignValues::text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::HeaderGap => 0,
            Measure::SliderNarrowWidth => 96,
            Measure::EntryMinWidth => GnomeHig.metric(Measure::EntryMinWidth),
            // The width of the spin button in an AdwSpinRow.
            Measure::NumberBoxWidth => 76,
            Measure::GroupTitleBand => 22,
            Measure::NavRowHeight | Measure::SearchHeight => 34,
            Measure::NavIconSize => 16,
            Measure::TitlebarHeight => 47,
            Measure::SearchResultRows => 8,
            Measure::CompactInset => GnomeHig.metric(Measure::CompactInset),
            _ => DesignValues::metric(name).expect("remaining measures are core-owned"),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
    }

    fn one_control(&self, _look: Look) -> bool {
        false
    }

    fn row_cards(&self) -> bool {
        false
    }

    fn page_head_in_list(&self) -> bool {
        true
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        match role {
            // The `.page` block padding of the prototype: the page space names the wider
            // side padding, so the block padding says its own value.
            ShellFrame::PageBlock => 22,
            ShellFrame::TreeGap => self.spacing(Spacing::Tight),
            ShellFrame::SelectorMargin | ShellFrame::SelectorHeight => 0,
        }
    }
}

impl Libadwaita {
    /// The Adwaita stylesheet matching the GNOME palette and widget metrics.
    #[must_use]
    pub fn stylesheet(&self) -> String {
        let drawn = DrawnValues::for_design(Design::Gnome);
        let button_padding_inline = drawn.button_padding_inline;
        let group_heading_weight = drawn.group_heading_weight.css();
        let sidebar_caption_weight = drawn.sidebar_caption_weight.css();
        let sidebar_caption_size = f64::from(drawn.sidebar_caption_percent) / 100.0;
        let control_radius = drawn.control_radius;
        let sidebar_width = self.metric(Measure::SidebarWidth);
        let nav_row_height = self.metric(Measure::NavRowHeight);
        let card_radius = self.metric(Measure::CardRadius);
        // A `.btn` is `min-height: 32px` border-box with `padding: 5px 13px`; a GTK
        // CSS min-height is the content box, so the vertical padding comes off it.
        let button_height =
            self.control_size(ControlSize::Regular) - 2 * drawn.button_padding_block;
        let number_width = self.metric(Measure::NumberBoxWidth);
        let slider_width = self.metric(Measure::SliderWidth);
        // Sizes and weight are the core's: caption share, body share, the weight of a row title.
        let caption_size = f64::from(Text::Caption.em_permille()) / 10.0;
        let body_size = f64::from(Text::Body.em_permille()) / 10.0;
        let title_weight = Weight::Medium.css();
        let window = self.color(Color::WindowBackground);
        let text = self.color(Color::Text);
        let secondary = self.color(Color::SecondaryText);
        let sidebar = self.color(Color::Sidebar);
        let card = self.color(Color::Card);
        format!(
            "\
{emphasis}window.tessera-adw {{ background-color: {window}; color: {text}; }}
window.tessera-adw .tessera-sidebar, window.tessera-adw headerbar.tessera-sidebar-header {{ background-color: {sidebar}; }}
window.tessera-adw .tessera-sidebar {{ min-width: {sidebar_width}px; }}
window.tessera-adw .tessera-sidebar .navigation-sidebar row {{ min-height: {nav_row_height}px; font-size: {nav_font_size}px; }}
window.tessera-adw .tessera-group-title,
window.tessera-adw preferencesgroup > box > box > label.heading {{ color: {text}; font-size: {group_heading_font_size}px; font-weight: {group_heading_weight}; line-height: {group_heading_line_height}px; min-height: {group_heading_line_height}px; }}
window.tessera-adw .tessera-sidebar .tessera-group-title {{ color: {secondary}; font-size: {sidebar_caption_size}em; font-weight: {sidebar_caption_weight}; line-height: normal; min-height: 0; }}
window.tessera-adw .tessera-drawn-card,
window.tessera-adw list.boxed-list {{ background-color: {card}; border-radius: {card_radius}px; }}
window.tessera-adw.tessera-dark .tessera-drawn-card,
window.tessera-adw.tessera-dark list.boxed-list {{ background-color: {DARK_CARD}; }}
window.tessera-adw list.boxed-list > row > .tessera-drawn-card {{ background-color: transparent; }}
window.tessera-adw .dim-label,
window.tessera-adw .caption {{ color: {secondary}; opacity: 1; }}
window.tessera-adw .tessera-verdict label.caption:not(.error) {{ color: inherit; }}
window.tessera-adw button:not(.circular):not(.up):not(.down):not(.flat) {{ min-height: {button_height}px; padding: {button_padding_block}px {button_padding_inline}px; border-radius: {button_radius}px; font-size: {button_font_size}px; }}
window.tessera-adw spinbutton {{ min-width: {number_width}px; min-height: {spin_min_height}px; border-radius: {control_radius}px; }}
window.tessera-adw scale {{ min-width: {slider_width}px; min-height: {scale_min_height}px; }}
window.tessera-adw label.tessera-secondary {{ color: {secondary}; opacity: 1; }}
window.tessera-adw label.error {{ color: @error_color; }}
window.tessera-adw label.tessera-secondary.caption {{ font-size: {caption_size}%; }}
window.tessera-adw row .title,
window.tessera-adw label.tessera-form-title {{ font-size: {body_size}%; font-weight: {title_weight}; }}
window.tessera-adw .tessera-banner > box > label:first-child {{ font-size: {body_size}%; }}
",
            emphasis = emphasis_colors(),
            nav_font_size = drawn.nav_font_size,
            group_heading_font_size = drawn.group_heading_font_size,
            group_heading_line_height = drawn.group_heading_line_height,
            button_padding_block = drawn.button_padding_block,
            button_radius = drawn.button_radius,
            button_font_size = drawn.button_font_size,
            spin_min_height = drawn.spin_min_height,
            scale_min_height = drawn.scale_min_height,
        )
    }

    /// The CSS value of a colour role: a named colour of libadwaita. The one table of this
    /// crate; a role without an entry does not compile.
    #[must_use]
    pub fn color(&self, name: Color) -> String {
        match name {
            Color::WindowBackground => "@window_bg_color".to_owned(),
            Color::Text => "@window_fg_color".to_owned(),
            Color::SecondaryText | Color::Separator => GnomeHig.color(name),
            Color::Outline => "@tessera_outline".to_owned(),
            Color::Inset | Color::Hover | Color::DisabledText => {
                let percent = name.emphasis_percent().unwrap_or(100);
                format!("alpha(@window_fg_color, 0.{percent:02})")
            }
            Color::Accent => "@accent_bg_color".to_owned(),
            Color::Danger => "@error_color".to_owned(),
            Color::OnAccent => "@accent_fg_color".to_owned(),
            Color::Field => "@view_bg_color".to_owned(),
            Color::Card => "@card_bg_color".to_owned(),
            Color::Sidebar => "@sidebar_bg_color".to_owned(),
            Color::Selection => {
                let percent = name.accent_wash_percent().unwrap_or(100);
                format!("alpha(@accent_bg_color, 0.{percent:02})")
            }
            Color::OnSelection => "@accent_fg_color".to_owned(),
            Color::Surface => "@view_bg_color".to_owned(),
            Color::Focus => "@accent_color".to_owned(),
            Color::Success => "@success_color".to_owned(),
            Color::Warning => "@warning_color".to_owned(),
            Color::OnDanger => "@destructive_fg_color".to_owned(),
            // The overlay is drawn content, not a theme colour: the GNOME family's table has it.
            Color::Overlay
            | Color::OnOverlay
            | Color::OverlayAccent
            | Color::ToastFill
            | Color::ToastErrorFill
            | Color::ToastOsdFill => GnomeHig.color(name),
        }
    }
}

/// Native libadwaita override lengths: sizes of the stock widgets the override sheets restyle,
/// named by what they size. A `%NAME%` token in a sheet takes the value here.
const NATIVE_LENGTHS: &[(&str, &str)] = &[
    ("NONE", "0"),
    ("SPIN_STEP_WIDTH", "16px"),
    ("CARD_SELECT_FONT", "13px"),
    ("CARD_SELECT_PAD", "6px"),
    ("CARD_SELECT_ARROW_GAP", "2px"),
    ("SPIN_TEXT_PAD", "12px"),
    ("TINT_DISABLED_INK", "0.9"),
    ("KNOB_SIZE", "14px"),
    // Half the knob: the margin of libadwaita is for a larger one and gives this one a negative size.
    ("KNOB_MARGIN", "-7px"),
    ("TRACK_HEIGHT", "6px"),
    ("PILL_RADIUS", "99px"),
    // fg-relative so the tint flips with the theme like the stock dropdown field fill
    ("COMBO_PILL_TINT", "alpha(@window_fg_color, 0.075)"),
    ("COMBO_PILL_RADIUS", "9px"),
    ("COMBO_PILL_PAD", "9px"),
    // the prototype's menu item (`.menu button { padding: 6px 10px }`)
    ("MENU_ITEM_PAD_V", "6px"),
    ("MENU_ITEM_PAD_H", "10px"),
    ("SIDEBAR_SELECTED_TINT", "alpha(@window_fg_color, 0.15)"),
    ("ROW_TITLE_FONT", "15px"),
    ("ROW_SUBTITLE_FONT", "13.5px"),
    ("ADD_ROW_PAD_V", "11px"),
    ("ADD_ROW_PAD_H", "14px"),
    // Around a text line of 20 px it leaves the 24 px of `Measure::MinTarget`; libadwaita has 4.
    ("OPTION_PAD", "2px"),
    ("CHIP_FONT", "12px"),
    ("BUTTON_SIDE", "30px"),
    ("STEPPER_FONT", "16px"),
    ("STEPPER_VALUE_WIDTH", "34px"),
    ("SEGMENT_PAD", "2px"),
    ("SEGMENT_CHIP_MIN", "20px"),
    ("BODY_FONT", "14px"),
    ("HEADERBAR_PAD", "6px"),
    ("WINDOW_CONTROL", "32px"),
    ("HEADING_LINE", "21.75px"),
    ("SHADOW_BLUR", "2px"),
    ("GROUP_PAD_TOP", "12px"),
    ("GROUP_PAD_SIDE", "10px"),
    ("GROUP_PAD_BOTTOM", "4px"),
    ("AREA_CARD_PAD", "10px"),
    ("ENTRY_HEIGHT", "33.75px"),
    ("SLIDER_HEIGHT", "16px"),
    ("COMPACT_NAV_PAD_V", "10px"),
    ("FORM_ROW_GAP", "14px"),
    ("SEARCH_PAD_TOP", "9px"),
    ("SEARCH_PAD_BOTTOM", "4px"),
];

impl Libadwaita {
    /// A form-row ancestor carries no margin of its own.
    pub const NO_MARGIN: i32 = 0;
    /// A form row's box stacks its lines with no gap.
    pub const NO_SPACING: i32 = 0;
    /// The gap between a form line's label and its content.
    pub const FORM_LINE_SPACING: i32 = 10;

    /// `css` with every `%NAME%` length token replaced: native lengths from the table above,
    /// the rest from the core measures this table passes through.
    pub fn fill_lengths(&self, css: &str) -> String {
        self.fill_drawn_lengths(
            css,
            &DrawnValues::for_design(tessera_ui::provider::Design::Gnome),
        )
    }
    /// Resolve the controls in the active design, including custom radii.
    pub fn fill_drawn_lengths(&self, css: &str, drawn: &DrawnValues) -> String {
        let px = |name| format!("{}px", self.metric(name));
        let mut css = css
            .replace("%CONTROL_RADIUS%", &format!("{}px", drawn.control_radius))
            .replace("%ENTRY_RADIUS%", &format!("{}px", drawn.control_radius))
            .replace("%PAGE_TOP_GAP%", &format!("{}px", DesignValues::PAGE_TOP))
            .replace("%HEADER_HEIGHT%", &px(Measure::TitlebarHeight))
            .replace("%CARD_RADIUS%", &px(Measure::CardRadius))
            .replace("%HAIRLINE%", &px(Measure::Hairline))
            .replace("%NAV_ROW%", &px(Measure::NavRowHeight))
            .replace("%SIDEBAR_INSET%", &px(Measure::SidebarInset))
            .replace("%NUMBER_WIDTH%", &px(Measure::NumberBoxWidth))
            .replace("%SLIDER_WIDTH%", &px(Measure::SliderWidth))
            .replace("%BANNER_BAR%", &px(Measure::HealthBar))
            .replace(
                "%RING_GAP%",
                &format!("{}px", Ringed::Filled.outset() - focus_ring::WIDTH),
            );
        for (name, value) in NATIVE_LENGTHS {
            css = css.replace(&format!("%{name}%"), value);
        }
        css
    }

    /// The ground of the fields and trays of the libadwaita look, in both schemes.
    pub fn field_css(&self, tray: &str) -> String {
        [(false, String::new()), (true, format!(".{DARK_CLASS}"))]
            .map(|(dark, scope)| {
                let w = format!("window.tessera-adw{scope}");
                let tint = DesignValues::adwaita_field_tint(dark);
                format!(
                    "{w} spinbutton, {w} .tessera-stepper, {w} {tray} {{ background-color: alpha(currentColor, {tint}); }}\n"
                )
            })
            .concat()
    }

    /// The rules of the `AdwToast`: size, fill, ink and shadow of the core's drawn toast, so the
    /// notice reads the same as in the other looks.
    pub fn toast_css(&self) -> String {
        let drawn = DrawnValues::for_design(Design::Gnome);
        let toast = &drawn.toast;
        let scheme = |scope: &str, values: &SchemeValues| {
            format!(
                "{scope} toast {{ color: {}; background-color: {}; }}\n\
                 {scope} toast.tessera-failure {{ background-color: {}; }}\n",
                GnomeHig::spec_theme_css(values.toast.text),
                GnomeHig::spec_theme_css(values.toast_fill(Level::Info)),
                GnomeHig::spec_theme_css(values.toast_fill(Level::Failure)),
            )
        };
        // The title of an `AdwToast` is a `label.heading`: the ink of the headings must not win here.
        // GTK looks up no icon with the size 0, so the hidden close icon has 1px, and the margin takes it back.
        format!(
            "window.tessera-adw toast {{ border-radius: {}px; padding: {}px {}px {}px {}px; \
             margin: 0 0 {}px; min-height: 0; box-shadow: 0 {}px {}px rgba({}, {}, {}, {}); }}\n\
             window.tessera-adw toast label, window.tessera-adw toast label.heading {{ color: inherit; margin: 0; font-size: {}%; min-height: {}em; }}\n\
             window.tessera-adw toast.tessera-failure button:not(.circular) {{ color: inherit; background: none; }}\n\
             window.tessera-adw toast button.circular {{ min-width: 0; min-height: 0; margin: 0 0 0 -1px; \
             padding: 0; opacity: 0; -gtk-icon-size: 1px; }}\n\
             {}{}",
            toast.pill_radius,
            toast.padding_block,
            toast.padding_end,
            toast.padding_block,
            toast.padding_start,
            toast.edge_gap,
            toast.shadow_offset_y,
            toast.shadow_blur,
            toast.shadow_color.0,
            toast.shadow_color.1,
            toast.shadow_color.2,
            f64::from(toast.shadow_alpha_percent) / 100.0,
            f64::from(Text::Note.em_permille()) / 10.0,
            f64::from(Text::Note.line_height_permille()) / 1000.0,
            scheme("window.tessera-adw", &drawn.light),
            scheme(&format!("window.tessera-adw.{DARK_CLASS}"), &drawn.dark),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stylesheet_takes_its_colours_from_the_theme() {
        let css = Libadwaita.stylesheet();
        // The one hex is the prototype's dark card, which no theme colour reaches.
        assert_eq!(css.matches('#').count(), 1, "hex colours in the stylesheet");
        assert!(
            css.contains("tessera-dark list.boxed-list { background-color: #343437; }"),
            "dark card is the prototype's opaque --card"
        );
        for expected in [
            "background-color: @window_bg_color",
            "background-color: @sidebar_bg_color",
            "list.boxed-list { background-color: @card_bg_color;",
            "color: @window_fg_color",
            "label.error { color: @error_color",
        ] {
            assert!(css.contains(expected), "stylesheet missing {expected}");
        }
    }

    /// A switch keeps the intrinsic size of the libadwaita one: a CSS `min-width` or
    /// `min-height` sets its content box, so the padding of the theme would stretch it.
    #[test]
    fn the_stylesheet_leaves_the_switch_at_its_native_size() {
        let css = Libadwaita.stylesheet();
        assert!(
            !css.lines()
                .any(|line| line.contains(" switch ") && line.contains("min-")),
            "a min size on the switch: {css}"
        );
    }

    #[test]
    fn product_values_are_core_owned_but_adwaita_metrics_stay_native() {
        assert_eq!(
            Libadwaita.spacing(Spacing::Page),
            DesignValues::spacing(Spacing::Page)
        );
        assert_eq!(Libadwaita.text(Text::Body), DesignValues::text(Text::Body));
        assert_eq!(Libadwaita.metric(Measure::NavRowHeight), 34);
        assert_eq!(Libadwaita.metric(Measure::RuleRowMinHeight), 58);
    }

    #[test]
    fn every_color_role_has_a_native_entry_in_each_provider_table() {
        for &role in Color::ALL {
            let css = Libadwaita.color(role);
            assert!(
                css.starts_with('@') || css.starts_with("alpha(@"),
                "{role:?} must map to a named Adwaita theme colour, got {css}"
            );
            assert!(
                !css.contains('#'),
                "{role:?} must stay theme-bound without hex literals: {css}"
            );
        }
        assert_eq!(Libadwaita.color(Color::Outline), "@tessera_outline");
        assert_eq!(Libadwaita.color(Color::Separator), "@tessera_separator");
        assert_ne!(
            Libadwaita.color(Color::Outline),
            Libadwaita.color(Color::Separator)
        );
    }

    /// The boxes of the prototype: a number with its arrows, and a field for a name.
    #[test]
    fn a_number_and_a_text_field_have_their_own_least_widths() {
        assert_eq!(Libadwaita.metric(Measure::NumberBoxWidth), 76);
        assert_eq!(Libadwaita.metric(Measure::EntryMinWidth), 160);
        assert!(
            Libadwaita
                .stylesheet()
                .contains("spinbutton { min-width: 76px;")
        );
    }

    #[test]
    fn fill_lengths_leaves_no_token_behind() {
        let css = Libadwaita
            .fill_lengths("a { outline-offset: %RING_GAP%; padding: %NONE% %CARD_RADIUS%; }");
        assert_eq!(css, "a { outline-offset: 2px; padding: 0 12px; }");
    }

    #[test]
    fn toast_levels_use_the_scheme_fills_and_legible_failure_ink() {
        use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

        let drawn = DrawnValues::for_design(Design::Gnome);
        let css = Libadwaita.toast_css();
        for (dark, scope, scheme) in [
            (false, "window.tessera-adw", &drawn.light),
            (true, "window.tessera-adw.tessera-dark", &drawn.dark),
        ] {
            let ink = scheme.toast.text;
            let info = scheme.toast_fill(Level::Info);
            let failure = scheme.toast_fill(Level::Failure);
            assert_ne!(info, failure);
            assert!(css.contains(&format!(
                "{scope} toast {{ color: {}; background-color: {}; }}",
                GnomeHig::spec_theme_css(ink),
                GnomeHig::spec_theme_css(info),
            )));
            assert!(css.contains(&format!(
                "{scope} toast.tessera-failure {{ background-color: {}; }}",
                GnomeHig::spec_theme_css(failure),
            )));
            // Both the title and the action inherit the pill's opaque ink.
            for spec in [ink, failure] {
                assert_eq!(spec.alpha, 100);
                assert!(spec.mix.is_none());
            }
            let ratio = contrast_ratio(
                ink.role.srgb(dark).map(f64::from),
                failure.role.srgb(dark).map(f64::from),
            );
            assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{scope}: {ratio}");
        }
        assert!(css.contains("toast label.heading { color: inherit;"));
        assert!(css.contains(
            "toast.tessera-failure button:not(.circular) { color: inherit; background: none;"
        ));
    }

    #[test]
    fn the_toast_takes_the_drawn_padding_gap_and_a_dark_scope() {
        let css = Libadwaita.toast_css();
        assert!(css.contains("padding: 9px 10px 9px 16px"), "{css}");
        assert!(css.contains("margin: 0 0 18px"), "{css}");
        assert!(
            css.contains("window.tessera-adw.tessera-dark toast"),
            "{css}"
        );
    }

    /// The prototype lays black at 6% behind a field in light, and white at 8% in dark.
    #[test]
    fn a_field_takes_the_ground_of_its_scheme() {
        let css = Libadwaita.field_css(".tray");
        for (scope, tint) in [("", "0.06"), (".tessera-dark", "0.08")] {
            let rule = format!(
                "window.tessera-adw{scope} spinbutton, window.tessera-adw{scope} .tessera-stepper, window.tessera-adw{scope} .tray {{ background-color: alpha(currentColor, {tint}); }}"
            );
            assert!(css.contains(&rule), "{rule} is missing: {css}");
        }
    }
}
