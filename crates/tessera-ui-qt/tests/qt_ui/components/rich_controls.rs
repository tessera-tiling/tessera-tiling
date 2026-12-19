// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the Qt binding of the rich controls: the `data:` URL of the previews. The
//! gallery, rules and diagnostics state, and the announcements of the shortcut rows, are
//! neutral and tested in `tessera-ui/tests/rich_page_state.rs` and
//! `tessera-ui/tests/shortcut_announcements.rs`.

use crate::support::fixtures::{OpenWindow, Probe};
use tessera_core::geometry::Insets;
use tessera_core::layout::LayoutOptions;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preview::{build_scene, render_svg};

crate::support::qt_tests! {
    /// The picture of the margins takes the colors of the scheme the window is in: the window
    /// the layout puts first and the one beside it are of one scheme, never of two. The screen
    /// behind them is `.screen` gradient, which keeps no palette fill.
    fn the_spacing_picture_takes_the_colors_of_one_scheme() {
        // The palettes the window draws: the core's, with the accent of the platform theme.
        let drawn = crate::support::fixtures::themed_drawn();
        let (palette_dark, palette_light) = (drawn.dark.preview, drawn.light.preview);

        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Spacing);
        let accent = open.text("appearance-spacing-window-0", "color");
        let plain = open.text("appearance-spacing-window-1", "color");
        let light = (palette_light.accent.fill.hex(), palette_light.window.fill.hex());
        let dark = (palette_dark.accent.fill.hex(), palette_dark.window.fill.hex());
        let got = (accent.clone(), plain.clone());
        assert!(
            got == light || got == dark,
            "the picture takes one scheme: {accent} and {plain}"
        );
    }

    fn the_preview_in_the_dark_scheme_uses_the_dark_palette_and_the_light_scheme_stays_light() {
        use tessera_ui::preview::SAMPLE_WINDOWS;
        use tessera_ui_qt::preferences::pictures::{LayoutsGallery, layout_preview_url};

        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let gallery = LayoutsGallery::new(&model, &localizer);
        let id = gallery.entries()[0].id;

        let dark = layout_preview_url(&gallery, id, SAMPLE_WINDOWS, true);
        let light = layout_preview_url(&gallery, id, SAMPLE_WINDOWS, false);

        assert_ne!(dark, light, "the two schemes paint different colors");
    }

    /// The preview travels as a `data:` URL that carries the whole SVG. Every byte outside the
    /// unreserved set is escaped, so the `#` of the colors cannot end the URL.
    fn a_preview_travels_as_a_data_url_that_decodes_back_to_the_svg_and_hides_its_colors() {
        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let options = LayoutOptions {
            main_pane_count: model.main_pane_count as usize,
            main_pane_ratio: tessera_ui::preferences::pages::previews::spacing_of(&model).main_pane_ratio(),
            margins: Insets::default(),
        };
        let svg = render_svg(
            &build_scene(model.selected_layout, &options).expect("the layout builds a scene"),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        assert!(
            svg.contains('#'),
            "the preview paints with # colors, which a URL would read as a fragment"
        );

        let url = tessera_ui_qt::preferences::pictures::svg_data_url(&svg);

        let body = url
            .strip_prefix("data:image/svg+xml;utf8,")
            .unwrap_or_else(|| panic!("not an svg data url: {url}"));
        assert!(
            body.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-._~%".contains(&byte)),
            "only unreserved bytes and escapes remain: {body}"
        );
        assert!(
            !body.contains(['#', '<', ' ', '"', '\n']),
            "the body is one URL-safe piece: {body}"
        );
        assert_eq!(
            percent_encoding::percent_decode_str(body)
                .decode_utf8()
                .expect("utf-8"),
            svg,
            "the data URL carries the whole SVG"
        );
        assert_eq!(
            tessera_ui_qt::preferences::pictures::svg_data_url(""),
            "",
            "no scene, no image"
        );
        // A character outside ASCII is escaped per UTF-8 byte.
        assert_eq!(
            tessera_ui_qt::preferences::pictures::svg_data_url("<text>é€ 😀</text>"),
            "data:image/svg+xml;utf8,%3Ctext%3E%C3%A9%E2%82%AC%20%F0%9F%98%80%3C%2Ftext%3E",
            "a multibyte character is escaped per byte"
        );
    }
}
