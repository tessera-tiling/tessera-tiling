// SPDX-License-Identifier: GPL-3.0-or-later
//! The conflict badge of the selected row of the sidebar (`qml/Sidebar.qml`) while another window
//! has the focus: the values of the core and the contrast of what the row paints.

use super::shell::assert_badge_is_the_core_pill;
use crate::support;
use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe, QmlProbe};
use tessera_ui::toolkit::component::Level;
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};
use tessera_ui::{SectionId, ShortcutAction, ShortcutCollisionRow};
use tessera_ui_qt::platform::shim;

/// What the row `name` paints over the window colour, read by a place in the row.
fn painted(open: &OpenWindow, name: &str) -> impl Fn(f64, f64) -> [f64; 3] {
    let width = open.number(name, "width").round() as u32;
    let height = open.number(name, "height").round() as u32;
    let pixels = open
        .root
        .item_rgba(name, width, height)
        .expect("the row paints");
    let (red, green, blue) = shim::window_background();
    let ground = [red, green, blue].map(f64::from);
    move |x, y| {
        let at = (y as usize * width as usize + x as usize) * 4;
        let alpha = f64::from(pixels[at + 3]) / 255.0;
        std::array::from_fn(|channel| {
            f64::from(pixels[at + channel]) * alpha + ground[channel] * (1.0 - alpha)
        })
    }
}

/// The painted fill is the one of the core, and the count and the outline read on it.
fn assert_painted(open: &OpenWindow, index: usize, dark: bool) {
    let row = format!("section-{index}");
    let rect = |name: &str| {
        open.root
            .item_rect(name)
            .expect("the item is in the window")
    };
    let [row_x, row_y, ..] = rect(&row);
    let [x, y, width, height] = rect(&format!("{row}-badge-fill"));
    let (left, top) = (x - row_x, y - row_y);
    let middle = top + height / 2.0;
    let at = painted(open, &row);

    let values = open.app().drawn().nav_badge;
    let (inline, block) = (
        f64::from(values.pill.padding_inline),
        f64::from(values.pill.padding_block),
    );
    let fill = at(left + inline / 2.0, middle);
    let wanted = values.colors(Level::Failure, dark).0.map(f64::from);
    assert!(
        fill.iter()
            .zip(wanted)
            .all(|(got, want)| (got - want).abs() <= 1.0),
        "dark={dark}: the row paints {fill:?}, the core says {wanted:?}"
    );

    let mut text = 1.0_f64;
    for down in (top + block) as usize..(top + height - block) as usize {
        for along in (left + inline) as usize..(left + width - inline) as usize {
            text = text.max(contrast_ratio(at(along as f64, down as f64), fill));
        }
    }
    assert!(
        text >= AA_NORMAL_TEXT_RATIO,
        "dark={dark}, the count: {text:.2}:1"
    );

    let line = f64::from(
        values
            .outline(Level::Failure)
            .expect("the core draws an outline"),
    );
    let beside = at(left - line - 2.0, middle);
    let outline = ((left - line) as usize..left as usize)
        .map(|along| contrast_ratio(at(along as f64, middle), beside))
        .fold(1.0, f64::max);
    assert!(outline >= 3.0, "dark={dark}, the outline: {outline:.2}:1");
}

crate::support::qt_tests! {
    fn the_conflict_badge_of_the_selected_row_holds_in_a_window_without_focus() {
        let open = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                model.shortcuts.collisions.push(ShortcutCollisionRow {
                    command: ShortcutAction::CycleLayoutForward.action_id().into(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                });
            })
            .open();
        let index = open.show(SectionId::Shortcuts);
        let other = QmlProbe::write_file(
            "OtherWindow.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nQQC2.ApplicationWindow { width: 200; height: 100; visible: true }",
        );
        support::load(&other.url).expect("the other window loads");
        assert!(
            support::until(|| open.root.is_active() == Some(false)),
            "the other window takes the focus"
        );
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            assert!(support::until(|| open.text("preferences", "dark") == dark.to_string()));
            support::settle();
            assert_eq!(open.text(&format!("section-{index}"), "highlighted"), "true");
            assert_eq!(open.text(&format!("section-{index}-badge-outline"), "visible"), "true");
            assert_badge_is_the_core_pill(&open, index);
            assert_painted(&open, index, dark);
            assert_eq!(open.root.is_active(), Some(false), "the window took the focus back");
        }
    }
}
