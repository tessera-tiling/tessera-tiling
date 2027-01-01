// SPDX-License-Identifier: GPL-3.0-or-later
//! A row with a knob that is narrower than its title, its knob and its box puts the knob under
//! the title, as the prototype's stacked row does, with the table of every system. The rows of
//! the compact window stand their parts the same gap under the text.

use rstest::rstest;
use tessera_ui::Design;
use tessera_ui::toolkit::component::{
    Look, NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Axis, Compact, Direction, LayoutSpec, Rect, Size, SizeRule, TranslationTable, Viewport,
    container_form, row_turns, solve, stack_width,
};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::{GnomeHig, XfceGreybird};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_tables::qt::QtTable;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::assert_eq;

/// The prototype's `.row.stack { gap: 10px }`, and its `.row { gap: 10px }` in a narrow window.
const TURNED_GAP: u32 = 10;

fn knob_row(described: bool) -> TreeNode {
    let row = NodeId::root(Surface::Preferences).child("row");
    let part = |name, kind| TreeNode::new(row.child(name), kind);
    let mut unit = part("unit", NodeKind::Info).with_text(TextRef::verbatim("px"));
    unit.layout.keeps_with_previous = true;
    unit.layout.lead = Some(Spacing::OptionColumn);
    TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_look(Look::FormRow)
        .with_layout(LayoutSpec {
            wrap: true,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_text(TextRef::verbatim("Margin"))
        .with_children(described.then(|| {
            part("description", NodeKind::Note).with_text(TextRef::verbatim("At each edge"))
        }))
        .with_child(
            part("control", NodeKind::Number).with_state(NodeState::Number(NumberState {
                value: 5,
                low: 0,
                high: 10,
                step: 1,
                draft: None,
            })),
        )
        .with_child(unit)
}

/// The frames of `names` under `row`, and of the row itself, in a window `width` wide.
fn solved<const N: usize>(
    row: &TreeNode,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    (width, compact): (u32, bool),
    names: [&'static str; N],
) -> (Rect, [Rect; N]) {
    let window = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Window)
        .with_layout(LayoutSpec {
            gap: None,
            pad: None,
            ..LayoutSpec::of(NodeKind::Window)
        })
        .with_child(row.clone());
    let frames = solve(
        &Tree::of(window),
        table,
        Viewport {
            size: Size { width, height: 600 },
            compact,
        },
        Direction::Ltr,
        drawn,
        |node, limit| Size {
            width: if node.kind == NodeKind::Number {
                200
            } else {
                60
            }
            .min(limit),
            height: 20,
        },
    );
    let at = |id: &NodeId| {
        frames
            .iter()
            .find(|frame| frame.id == *id)
            .expect("the node has a frame")
            .rect
    };
    (at(&row.id), names.map(|name| at(&row.id.child(name))))
}

fn turned_row(table: &impl TranslationTable, drawn: &DrawnValues) {
    let described = knob_row(true);
    let least = stack_width(&described, table).expect("a row with a knob gives its width");

    assert!(!row_turns(&described, table, least) && row_turns(&described, table, least - 1));
    // A field that stands under its label in every form does not turn.
    let mut field = described.clone();
    field.layout.axis = Axis::Vertical;
    assert!(!row_turns(&field, table, 1));
    // Its box fills the width of the row, and no height that the row has to spare.
    field.layout.align = Align::Stretch;
    field.layout.min_height = Some(Measure::FormDialogMinHeight);
    field.children.retain(|part| part.kind == NodeKind::Number);
    field.children[0].layout.size = SizeRule::Fill;
    let (row, [control]) = solved(&field, table, drawn, (least, false), ["control"]);
    assert!(row.height > 100, "the row has height to spare: {row:?}");
    assert_eq!(control.height, 20);

    let (row, [control, unit]) = solved(
        &described,
        table,
        drawn,
        (least, false),
        ["control", "unit"],
    );
    assert_eq!(row.width, least);
    assert!(control.x > row.x + row.width / 4, "one line: {control:?}");
    assert!(unit.x >= control.x + control.width);

    let names = ["description", "control", "unit"];
    let (row, [description, control, unit]) =
        solved(&described, table, drawn, (least - 1, false), names);
    assert_eq!(control.y - (description.y + description.height), TURNED_GAP);
    assert!(
        unit.x >= control.x + control.width && unit.y < control.y + control.height,
        "the unit {unit:?} leaves the line of the knob {control:?}"
    );

    let title_end = description.y - table.spacing(Spacing::RowDescription) - row.y;
    let (row, [control]) = solved(
        &knob_row(false),
        table,
        drawn,
        (least - 1, false),
        ["control"],
    );
    assert_eq!(control.y - row.y - title_end, TURNED_GAP);
}

#[rstest]
#[case::gnome_hig(|| turned_row(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| turned_row(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| turned_row(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::qt(|| turned_row(&QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde)))]
#[case::appkit(|| turned_row(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| turned_row(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| turned_row(&IcedTable, &DrawnValues::DEFAULT))]
fn a_turned_row_keeps_the_gap_of_the_prototype_and_its_unit_beside_the_knob(#[case] check: fn()) {
    check();
}

/// A row stands its control the same gap under its text with and without a help text: the gap of
/// the look that has one of its own (the prototype's `.sc-row { gap: 12px }`), else of the row.
fn compact_row(table: &impl TranslationTable, drawn: &DrawnValues, form_gap: u32) {
    let names = ["description", "control"];
    let window = (400, true);
    for (look, gap) in [(Look::FormRow, form_gap), (Look::ShortcutRow, 12)] {
        let row_of = |described| knob_row(described).with_look(look);
        let (row, [description, control]) = solved(&row_of(true), table, drawn, window, names);
        let under_help = control.y - (description.y + description.height);

        let title_end = description.y - table.spacing(Spacing::RowDescription) - row.y;
        let (row, [control]) = solved(&row_of(false), table, drawn, window, ["control"]);
        let under_title = control.y - row.y - title_end;
        assert_eq!((under_help, under_title), (gap, gap), "{look:?}");
    }
}

#[rstest]
#[case::gnome_hig(|| compact_row(&GnomeHig, &DrawnValues::for_design(Design::Gnome), 10))]
#[case::libadwaita(|| compact_row(&Libadwaita, &DrawnValues::for_design(Design::Gnome), 10))]
#[case::xfce_greybird(|| compact_row(&XfceGreybird, &DrawnValues::for_design(Design::Xfce), 10))]
#[case::qt(|| compact_row(&QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde), 4))]
#[case::appkit(|| compact_row(&AppKitTable, &DrawnValues::for_design(Design::MacOs), 10))]
#[case::win32(|| compact_row(&Win32Translation, &DrawnValues::for_design(Design::Windows), 10))]
#[case::iced(|| compact_row(&IcedTable, &DrawnValues::DEFAULT, 10))]
fn a_compact_row_has_one_gap_under_its_text_with_and_without_help(#[case] check: fn()) {
    check();
}

#[rstest]
#[case::wide(false, Compact::Stack, None, 16)]
#[case::kept(true, Compact::Keep, None, 10)]
#[case::stacked(true, Compact::Stack, None, 4)]
#[case::explicit(true, Compact::Stack, Some(Spacing::Tight), 6)]
fn the_kde_form_gap_changes_only_the_default_compact_stack(
    #[case] compact: bool,
    #[case] form: Compact,
    #[case] line_gap: Option<Spacing>,
    #[case] expected: u32,
) {
    let drawn = DrawnValues::for_design(Design::Kde);
    let layout = LayoutSpec {
        compact: form,
        line_gap,
        ..LayoutSpec::of(NodeKind::ListRow)
    };
    let hint = container_form(&layout, Look::FormRow, compact, &drawn);
    assert_eq!(hint.resolved_gap(&QtTable::REFERENCE), expected);
}

#[rstest]
#[case::default_token(Some(Spacing::Help), 4)]
#[case::changed_token(Some(Spacing::Page), 22)]
#[case::absent_token(None, 10)]
fn the_qml_form_gap_is_the_gap_of_the_core_form(
    #[case] token: Option<Spacing>,
    #[case] expected: u32,
) {
    let mut drawn = DrawnValues::for_design(Design::Kde);
    drawn.form_rows_stack = token;
    let values: std::collections::BTreeMap<_, _> =
        QtTable::REFERENCE.chrome(&drawn).into_iter().collect();
    assert_eq!(
        values.get("spacingFormRowStack"),
        Some(&f64::from(expected))
    );
}

#[test]
fn the_kde_matrix_keeps_its_declared_ten_pixel_gap() {
    let drawn = DrawnValues::for_design(Design::Kde);
    for look in [Look::MatrixHead, Look::MatrixRow] {
        for compact in [false, true] {
            let hint = container_form(&LayoutSpec::of(NodeKind::ListRow), look, compact, &drawn);
            assert_eq!(hint.resolved_gap(&QtTable::REFERENCE), 10);
        }
    }
}
