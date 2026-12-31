// SPDX-License-Identifier: GPL-3.0-or-later
//! The conflict badge of the selected sidebar row, as a window without the focus paints it.

use tessera_ui::ShortcutCollisionRow;
use tessera_ui::preferences::pages::{nav, shell::section_badges};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio, minimum_contrast};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{BadgeDrawn, assert_badge_is_core};

use super::*;

/// Pixels to the point: the outline and the strokes of the text have whole pixels of their own.
const SCALE: f32 = 4.0;

fn ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    contrast_ratio(a.map(f64::from), b.map(f64::from))
}

#[test]
fn a_window_without_the_focus_paints_the_badge_of_the_core() {
    let words = tessera_i18n::Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&words);
    let command = "swap-screen-cw";
    model.shortcuts.collisions = vec![ShortcutCollisionRow {
        command: command.to_owned(),
        accelerator: model.shortcuts.command_accelerators[command].clone(),
        owner: "Other".to_owned(),
    }];
    let spoken = section_badges(&model)[&SectionId::Shortcuts]
        .spoken
        .resolve(&words);
    let mut page = Page::open(
        &Rc::new(RefCell::new(model)),
        Rc::new(|_| Ok(())),
        SectionId::Shortcuts,
        iced::Size::new(1120.0, 780.0),
    );
    let _ = page.tell(Message::Focused(page.id));
    let _ = page.tell(Message::Blur(page.id));
    let values = DrawnValues::DEFAULT;
    for dark in [false, true] {
        let _ = page.tell(Message::Dark(dark));
        let painted = page.paint(SCALE);
        let scene = page.scene();
        assert_eq!(scene.dark, dark);
        let row = nav::item_id(SectionId::Shortcuts);
        let of = |wanted: &dyn Fn(&Item) -> bool| scene.items.iter().find(|item| wanted(item));
        let row_item = of(&|item| item.id == row).expect("the row");
        assert!(matches!(
            row_item.widget,
            surface_draw::Widget::Tab { open: true, .. }
        ));
        let badge = of(&|item| item.id.is_under(&row) && item.style.badge.is_some());
        let badge = badge.expect("the badge of the row");
        let (width, role) = badge.style.outline.expect("the outline of a selected row");

        // The outline is the edge of the frame, and the pill stands inside it.
        let (x, y, w, h) = badge.frame;
        let [x, y, w, h, edge] = [x, y, w, h, width].map(|side| side as f32);
        let padding = values.nav_badge.pill.padding_inline as f32;
        let (across, middle) = (x + w / 2.0, y + h / 2.0);
        let fill = painted.at(x + edge + padding / 2.0, middle);
        let outline = painted.at(across, y + edge / 2.0);
        let [r, g, b, _] = surface_draw::role(role, dark).into_rgba8();
        assert!(near(outline, [r, g, b]), "dark {dark}: {outline:?}");
        let steps = |from: f32, to: f32| {
            let count = ((to - from) * SCALE) as u16;
            (0..count).map(move |n| from + (f32::from(n) + 0.5) / SCALE)
        };
        let ring = steps(y, middle)
            .take_while(|y| near(painted.at(across, *y), outline))
            .count();

        // The pixel of the text that differs most from the fill is inside a stroke.
        let apart = |ink: &[u8; 3]| -> u32 {
            let parts = ink.iter().zip(fill);
            parts.map(|(a, b)| u32::from(a.abs_diff(b))).sum()
        };
        let text = steps(y + 2.0 * edge, y + h - 2.0 * edge).flat_map(|y| {
            let painted = &painted;
            steps(x + edge + padding, x + w - edge - padding).map(move |x| painted.at(x, y))
        });
        let ink = text.max_by_key(apart).expect("the badge has a text");
        let (core_fill, core_ink) = values.nav_badge.colors(Level::Failure, dark);
        let rounded = |got, core| if near(got, core) { core } else { got };

        assert_badge_is_core(
            &values,
            dark,
            &spoken,
            &BadgeDrawn {
                fill: rounded(fill, core_fill),
                ink: rounded(ink, core_ink),
                outline: Some(((ring as f32 / SCALE).round() as u32, role)),
                spoken: row_item.semantics.description.clone().unwrap_or_default(),
                emphasized: false,
            },
        );
        assert!(
            ratio(fill, ink) >= AA_NORMAL_TEXT_RATIO,
            "dark {dark}: {ink:?} on {fill:?}"
        );
        // The mark of a state, on the row around it.
        let ground = painted.at(across, y - 2.0 * edge);
        let least = minimum_contrast(Color::Focus, false).expect("a state mark has a floor");
        assert!(
            ratio(outline, ground) >= least,
            "dark {dark}: the outline {outline:?} on {ground:?}"
        );
    }
}
