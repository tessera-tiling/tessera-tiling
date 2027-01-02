// SPDX-License-Identifier: Elastic-2.0
// The preview already links the pure tables on macOS. This test opens no window.
#![cfg(target_os = "macos")]

// The licence key row in every language and every state without a licence.

use tessera_i18n::{Localizer, shipped_locales};
use tessera_pro::preferences::pro;
use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Rect, Size, TranslationTable, Viewport, solve};
use tessera_ui_tables::{
    adwaita::Libadwaita,
    gtk::{GnomeHig, XfceGreybird},
    iced::IcedTable,
    macos::AppKitTable,
    qt::QtTable,
    windows::Win32Translation,
};
use tessera_ui_test_support::assert_eq;

#[path = "../../features/tests/common/licence_pages.rs"]
mod cases;
use cases::pages;

/// `.pro-activation`: no text stands beside the field, which takes the whole line but for the
/// button, at both widths.
fn check(table: &impl TranslationTable, drawn: &DrawnValues) {
    let page = pro::page_id(&NodeId::root(Surface::Preferences).child("content"));
    let field_id = pro::key_field_id(&page);
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (state, tree) in pages(&localizer) {
            let copy = tree
                .nodes()
                .find(|node| {
                    node.children
                        .iter()
                        .any(|part| field_id.is_child_of(&part.id))
                })
                .expect("the parts of the row");
            let [label, controls, texts @ ..] = copy.children.as_slice() else {
                panic!("{locale}: the row has a label, a line and texts: {copy:?}");
            };
            let button = &controls.children[1];
            assert!(!texts.is_empty(), "{locale}: the note about the activation");
            for width in [430, 1120] {
                let size = Size {
                    width,
                    height: 3000,
                };
                let viewport = Viewport {
                    size,
                    compact: width == 430,
                };
                let frames = solve(
                    &tree,
                    table,
                    viewport,
                    Direction::Ltr,
                    drawn,
                    |node, room| {
                        let run = node.text.as_ref().map_or(0, |text| {
                            7 * text.resolve(&localizer).chars().count() as u32
                        });
                        Size {
                            width: run.min(room),
                            height: 20 * run.div_ceil(room.max(1)).max(1),
                        }
                    },
                );
                let rect = |id: &NodeId| {
                    let frame = frames.iter().find(|frame| frame.id == *id);
                    frame.expect("the part is laid out").rect
                };
                let right = |part: Rect| part.x + part.width;
                let bottom = |part: Rect| part.y + part.height;
                let [row, label, field, button] =
                    [&copy.id, &label.id, &field_id, &button.id].map(rect);
                let place =
                    format!("{locale} {state} {width}: {row:?}, {label:?}, {field:?}, {button:?}");
                assert!(field.y >= bottom(label), "{place}");
                assert_eq!((field.x, right(button)), (row.x, right(row)), "{place}");
                assert!(
                    button.x >= right(field) && button.y < bottom(field),
                    "{place}"
                );
                let mut above = bottom(field).max(bottom(button));
                for text in texts {
                    let text = rect(&text.id);
                    assert_eq!(text.x, row.x, "{place}: {text:?}");
                    assert!(text.y >= above, "{place}: {text:?}");
                    above = bottom(text);
                }
            }
        }
    }
}

#[test]
fn the_licence_row_fits_every_table_width_language_and_activation_state() {
    tessera_pro::i18n::register();
    check(&GnomeHig, &DrawnValues::for_design(Design::Gnome));
    check(&Libadwaita, &DrawnValues::for_design(Design::Gnome));
    check(&XfceGreybird, &DrawnValues::for_design(Design::Xfce));
    check(&QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde));
    check(&AppKitTable, &DrawnValues::for_design(Design::MacOs));
    check(&Win32Translation, &DrawnValues::for_design(Design::Windows));
    check(&IcedTable, &DrawnValues::DEFAULT);
}
