// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{LayoutsGallery, PreferencesModel};
use tessera_ui_qt::preferences::pictures::{layout_detail_preview_url, layout_preview_url};

fn english() -> Localizer {
    Localizer::with_locale("en")
}

crate::support::qt_tests! {
    fn the_preview_follows_the_main_pane_controls() {
        let localizer = english();
        let mut model = PreferencesModel::new(&localizer);
        model.main_pane_ratio_percent = 30;
        let narrow = layout_preview_url(
            &LayoutsGallery::new(&model, &localizer),
            LayoutId::Tall,
            4,
            false,
        );
        model.main_pane_ratio_percent = 70;
        let wide = layout_preview_url(
            &LayoutsGallery::new(&model, &localizer),
            LayoutId::Tall,
            4,
            false,
        );
        assert_ne!(narrow, wide, "the preview is drawn again");
    }

    fn the_sample_windows_change_the_picture() {
        let localizer = english();
        let model = PreferencesModel::new(&localizer);
        let gallery = LayoutsGallery::new(&model, &localizer);
        let two = layout_preview_url(&gallery, LayoutId::Tall, 2, false);
        let five = layout_preview_url(&gallery, LayoutId::Tall, 5, false);
        assert_ne!(two, five, "another number of windows is another picture");
        assert!(two.starts_with("data:image/svg+xml;utf8,"), "{two}");
    }

    fn the_detail_picture_keeps_the_gap_the_user_set() {
        let localizer = english();
        let mut model = PreferencesModel::new(&localizer);
        model.general.window_margins = true;
        let gap = |model: &PreferencesModel| {
            layout_detail_preview_url(&LayoutsGallery::new(model, &localizer), LayoutId::Tall, 4, false)
        };
        let small = gap(&model);
        model.general.window_margin_size = 30;
        assert_ne!(small, gap(&model), "a wider gap is another picture");
        let list = layout_preview_url(&LayoutsGallery::new(&model, &localizer), LayoutId::Tall, 4, false);
        assert_ne!(list, gap(&model), "the thumbnails keep their own look");
    }
}
