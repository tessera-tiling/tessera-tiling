// SPDX-License-Identifier: GPL-3.0-or-later
//! The row that asks for one entry (the licence key), laid out by the resolver with the table of
//! each system.

use rstest::rstest;
use tessera_ui::Design;
use tessera_ui::preferences::pages::rows::{card_at, entry_row, stack_form_rows};
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, Size, TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::{GnomeHig, XfceGreybird};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::assert_eq;

use crate::layout_invariants::{judged, resolved};

/// What is wrong in the row at both widths, with a short button and with one that has no room
/// beside the field in the narrow window.
fn entry_row_violations(table: &impl TranslationTable, drawn: &DrawnValues) -> Vec<String> {
    let mut wrong = Vec::new();
    for button_text in ["Activate", "Yes, make a new installation on this computer"] {
        let card = NodeId::root(Surface::Preferences).child("card");
        let row = card.child("row");
        let copy = row.child("copy");
        let line = copy.child("controls");
        let words = |id: NodeId, kind, text: &str| {
            TreeNode::new(id, kind).with_text(TextRef::verbatim(text.to_owned()))
        };
        let title = words(copy.child("title"), NodeKind::Info, "License key");
        let field = TreeNode::new(line.child("field"), NodeKind::TextField);
        let button = words(line.child("button"), NodeKind::Button, button_text);
        let note = words(
            copy.child("note"),
            NodeKind::Note,
            "Activation needs the internet once. Tessera works offline after it.",
        );
        let ids = [
            copy.clone(),
            field.id.clone(),
            button.id.clone(),
            note.id.clone(),
        ];
        let asking = entry_row(row, title, field, button, [note]);
        // A row across would take the columns of a form on KDE Plasma.
        assert_eq!(asking.layout.axis, Axis::Vertical);
        let page = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Group)
            .with_child(card_at(card, vec![asking]));
        let tree = stack_form_rows(Tree::new(page).expect("the row builds"), drawn);
        for width in [430, 1120] {
            let viewport = WindowSpec::PREFERENCES.viewport(Size { width, height: 800 });
            wrong.extend(judged(&tree, table, viewport, drawn, &width.to_string()));
            let solved = resolved(&tree, table, viewport, drawn, "en");
            let [row, field, button, note] = ids.each_ref().map(|id| solved.rects[id]);
            let gap = table.spacing(Spacing::OptionColumn);
            let line = row.width;
            let beside = field.width + gap + button.width == line
                && button.x == field.x + field.width + gap
                && button.y < field.y + field.height;
            let under = field.width == line && button.y >= field.y + field.height;
            let fits = table.metric(Measure::EntryMinWidth) + gap + button.width <= line;
            let in_order = [field, note].iter().all(|part| part.x == row.x)
                && field.y > row.y
                && note.y >= button.y + button.height;
            if !(in_order && if fits { beside } else { under }) {
                wrong.push(format!(
                    "{width}, {button_text}: row {row:?}, field {field:?}, button {button:?}, note {note:?}"
                ));
            }
        }
    }
    wrong
}

/// `.pro-activation`: the label, then the field with the button at the end of its line, then the
/// texts. The button goes under the field only where the two do not fit.
#[rstest]
#[case::gnome_hig(|| entry_row_violations(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| entry_row_violations(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| entry_row_violations(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::qt(|| entry_row_violations(&tessera_ui_tables::qt::QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde)))]
#[case::appkit(|| entry_row_violations(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| entry_row_violations(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| entry_row_violations(&IcedTable, &DrawnValues::DEFAULT))]
fn an_entry_row_stacks_its_label_its_line_and_its_texts(#[case] wrong: fn() -> Vec<String>) {
    assert_eq!(wrong(), Vec::<String>::new());
}
