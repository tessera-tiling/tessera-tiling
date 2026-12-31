// SPDX-License-Identifier: GPL-3.0-or-later
//! The row of the licence key, laid out by the resolver with the table of each system.

use rstest::rstest;
use tessera_ui::Design;
use tessera_ui::preferences::pages::rows::{card_at, form_row, stack_form_rows};
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Axis, LayoutSpec, Size, SizeRule, TranslationTable, WindowSpec,
};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::{GnomeHig, XfceGreybird};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::assert_eq;

use crate::layout_invariants::{judged, resolved};

/// What is wrong in a row whose field and long button share a line of controls that wraps (the
/// key of a licence and its answer), in the narrow window and in the wide one.
fn key_row_violations(table: &impl TranslationTable, drawn: &DrawnValues) -> Vec<String> {
    let card = NodeId::root(Surface::Preferences).child("card");
    let row = card.child("row");
    let controls = row.child("controls");
    let words = |id: NodeId, kind, text: &str| {
        TreeNode::new(id, kind).with_text(TextRef::verbatim(text.to_owned()))
    };
    let copy = [
        words(
            row.child("copy").child("title"),
            NodeKind::Info,
            "License key",
        ),
        words(
            row.child("copy").child("note"),
            NodeKind::Note,
            "Activation needs the internet once. Tessera works offline after it.",
        ),
    ];
    let field =
        TreeNode::new(controls.child("field"), NodeKind::TextField).with_layout(LayoutSpec {
            size: SizeRule::AtLeast(Measure::EntryMinWidth),
            ..LayoutSpec::of(NodeKind::TextField)
        });
    let button = words(
        controls.child("button"),
        NodeKind::Button,
        "Yes, make a new installation here",
    );
    let (field_id, button_id) = (field.id.clone(), button.id.clone());
    let line = TreeNode::new(controls, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::OptionColumn),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children([field, button]);
    let page = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Group)
        .with_child(card_at(card, vec![form_row(row.clone(), copy, [line])]));
    let tree = stack_form_rows(Tree::new(page).expect("the row builds"), drawn);
    let mut wrong = Vec::new();
    for width in [430, 1120] {
        let viewport = WindowSpec::PREFERENCES.viewport(Size { width, height: 800 });
        wrong.extend(judged(&tree, table, viewport, drawn, &width.to_string()));
        let solved = resolved(&tree, table, viewport, drawn, "en");
        let [row, copy, field, button] =
            [&row, &row.child("copy"), &field_id, &button_id].map(|id| solved.rects[id]);
        let whole = field.width >= table.metric(Measure::EntryMinWidth) && button.width >= 33 * 7;
        let inside = [copy, field, button]
            .iter()
            .all(|part| part.x >= row.x && part.x + part.width <= row.x + row.width);
        let under = button.y >= field.y + field.height;
        let beside = button.x >= field.x + field.width;
        if !(whole && inside && copy.width > 0 && (under || beside)) {
            wrong.push(format!(
                "{width}: row {row:?}, words {copy:?}, field {field:?}, button {button:?}"
            ));
        }
    }
    wrong
}

/// The key field and the button beside it stay whole and in their row: where the line
/// is too short, the button goes under the field.
#[rstest]
#[case::gnome_hig(|| key_row_violations(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| key_row_violations(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| key_row_violations(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::qt(|| key_row_violations(&tessera_ui_tables::qt::QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde)))]
#[case::appkit(|| key_row_violations(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| key_row_violations(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| key_row_violations(&IcedTable, &DrawnValues::DEFAULT))]
fn a_field_and_its_button_stay_whole_beside_or_under_each_other(
    #[case] wrong: fn() -> Vec<String>,
) {
    assert_eq!(wrong(), Vec::<String>::new());
}
