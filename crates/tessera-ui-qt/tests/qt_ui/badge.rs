// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge on the top edge of the HUD card and of the shortcuts panel: the core's rectangle, in
//! a window that does not cut it.
use crate::support::fixtures::Probe;
use crate::support::show_card;
use crate::support::{self, badge, fixtures};
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::HudHost;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::hud::{HUD_CARD, HudNotice};
use tessera_ui::panel::Panel;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::hud;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::hud::{HUD_URL, card_content, load};
use tessera_ui_qt::platform::shim::{self, Root};

fn keep_picture(root: Root, name: &str) {
    if let Some(dir) = fixtures::kept_screenshot_dir() {
        let path = dir.join(name);
        assert!(root.grab_png(&path), "the card renders to {path:?}");
    }
}

crate::support::qt_tests! {
    /// The place mirrors with the language, and only the core says where it is.
    fn the_badge_of_the_card_stands_where_the_core_puts_it() {
        let en = Localizer::with_locale("en");
        let drawn = DrawnValues::DEFAULT;
        let notice = hud(&HudNotice::layout_card(LayoutId::Tall, Some("DP-1"), Some(3), &en));
        let content = card_content(&notice, &en, &drawn);
        let root = crate::qml_diagnostics::without_qml_diagnostics(
            &[("HudWindow.qml:", "depends on non-NOTIFYable properties")],
            || support::track(load(HUD_URL, &drawn)).expect("the HUD window loads"),
        );
        for direction in [TextDirection::Ltr, TextDirection::Rtl] {
            show_card(root, &content, &drawn, direction, Rect::new(0, 0, 1280, 800), 5000);
            support::settle();
            let shown = badge::drawn(root);
            assert_eq!(Some(shown.badge), drawn.hud.badge(shown.card, direction), "{direction:?}");
            assert_eq!(shown.window.intersection(shown.badge), Some(shown.badge), "cut");
            keep_picture(root, &format!("hud-qt-badge-{direction:?}.png"));
        }
        assert!(support::until(|| root.text_of("badge", "status").as_deref() == Some("Ready")), "the image is not ready");
    }

    fn a_notice_with_only_a_title_still_draws_the_badge() {
        let drawn = DrawnValues::DEFAULT;
        let content = tessera_ui_qt::hud::CardContent {
            title: "Could not place Files".into(),
            ..Default::default()
        };
        let root = support::track(load(HUD_URL, &drawn)).expect("the HUD window loads");
        show_card(root, &content, &drawn, TextDirection::Ltr, Rect::new(0, 0, 1280, 800), 5000);
        support::settle();
        let shown = badge::drawn(root);
        assert_eq!(Some(shown.badge), drawn.hud.badge(shown.card, TextDirection::Ltr));
    }

    /// The panel keeps the frame of the core, and its badge does not move with what scrolls.
    fn the_badge_of_the_shortcuts_panel_stays_on_its_top_edge() {
        let Ok(runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("guide", "Qt could not start offscreen");
            return;
        };
        let en = Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&en);
        let panel = Panel::build(&model, &en, 2, 3, "tall", [10, 132, 255]);
        let mut guide = runtime.create_panel().expect("the guide loads");
        let root = shim::top_window("guide").expect("the guide loads");
        // Lower than the panel, so it scrolls.
        let area = Rect::new(0, 0, 780, 300).expect("a work area");
        guide.place_within(area);
        guide.show(&panel);
        support::settle();
        let frame = panel.scene(&[]).within(area).expect("the panel has a frame");
        let shown = badge::place(root, "guide-canvas");
        assert_eq!((shown.width(), shown.height()), (frame.width(), frame.height()));
        assert_eq!(root.number("guide", "x") as i32 + shown.x(), frame.x());
        assert_eq!(root.number("guide", "y") as i32 + shown.y(), frame.y());
        let window = Rect::new(
            0,
            0,
            root.number("guide", "width") as u32,
            root.number("guide", "height") as u32,
        )
        .expect("the window has a size");
        let image = badge::place(root, "guide-badge");
        assert_eq!(Some(image), HUD_CARD.badge(shown, TextDirection::Ltr));
        assert_eq!(window.intersection(image), Some(image), "the window cuts the badge");
        keep_picture(root, "guide-qt-badge.png");

        root.press_key("", fixtures::KEY_DOWN, 0, "");
        support::settle();
        assert!(root.number("guide-canvas", "contentY") > 0.0, "the panel scrolls");
        assert_eq!(badge::place(root, "guide-badge"), image, "the badge scrolled");
        guide.close();
    }
}
