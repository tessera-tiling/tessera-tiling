// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the widths, the gaps and the cards the core gives the parts of a row, measured on the
//! native elements of a WinUI window.

use std::rc::Rc;
use std::time::Duration;

use crate::common;
use crate::common::uia::{
    Printed, dip, largest_live_named, live_window, process_window, px, scroll_until, wait_until,
    with_uia,
};
use tessera_i18n::Localizer;
use tessera_i18n::ids::{UI_RULES_MODE_FLOAT_UNLISTED, UI_RULES_MODE_TILE_UNLISTED_HINT};
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::rows::row_help;
use tessera_ui::preferences::window_controller::{restore_button, restore_foot, restore_help};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::component::{
    AppGlyph, Look, NodeKind, NodeState, Symbol, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, CompactWrap, LayoutSpec, TranslationTable, child_hints, container_hints,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing};
use tessera_ui::{ActionBus as _, Design, PreferencesHost as _};
use tessera_ui_platform_windows::render::text::text_width;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::conformance::contributed_page_tree;
use tessera_ui_windows::{Win32RuntimeAdapter, WinUiTranslation, platform};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Accessibility::{
    TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID,
    UIA_RadioButtonControlTypeId, UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

const APPEAR: Duration = Duration::from_secs(30);

/// The page the tests declare their rows on.
pub(super) fn page() -> NodeId {
    NodeId::root(Surface::Preferences).child("row-lines")
}

/// Opens a window that shows `rows`; the first value keeps it open.
fn open(rows: Vec<TreeNode>) -> (impl Sized, HWND) {
    let page = TreeNode::new(page(), NodeKind::Page).with_children(rows);
    open_page("en", Tree::of(page))
}

/// [`open`] for a whole page in the language `locale`.
pub(super) fn open_page(locale: &str, tree: Tree) -> (impl Sized, HWND) {
    let mut model = PreferencesModel::new(&Localizer::with_locale(locale));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let owner = platform::open_trees(&model, vec![tree]).expect("the page opens");
    let window = wait_until(APPEAR, process_window).expect("the window appears");
    (owner, window)
}

pub(super) fn close(window: HWND) {
    // SAFETY: only asks the window this test opened to close.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    wait_until(APPEAR, || (process_window() != Some(window)).then_some(()))
        .expect("the window closes");
}

/// A native element: its automation id, its name, its control type and its bounds.
pub(super) struct Seen {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) kind: UIA_CONTROLTYPE_ID,
    pub(super) rect: RECT,
}

fn seen(window: HWND) -> Option<Vec<Seen>> {
    with_uia(window, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree; `GetElement` indexes below the
        // `Length` read from the same collection.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            (0..all.Length()?)
                .map(|index| -> windows::core::Result<Seen> {
                    let element = all.GetElement(index)?;
                    Ok(Seen {
                        id: String::from_utf16_lossy(&element.CurrentAutomationId()?),
                        name: String::from_utf16_lossy(&element.CurrentName()?),
                        kind: element.CurrentControlType()?,
                        rect: element.CurrentBoundingRectangle()?,
                    })
                })
                .collect()
        }
    })
}

/// What `probe` finds, once two reads in a row agree: a page that still moves has old bounds.
pub(super) fn settled<T: Clone + PartialEq>(
    window: HWND,
    what: &str,
    probe: impl Fn(&[Seen]) -> Option<T>,
) -> T {
    let mut last = None;
    wait_until(APPEAR, || {
        let now = seen(window).and_then(|seen| probe(&seen));
        let still = now == last;
        last.clone_from(&now);
        now.filter(|_| still)
    })
    .unwrap_or_else(|| {
        let all: Vec<_> = seen(window)
            .unwrap_or_default()
            .into_iter()
            .map(|seen| (seen.id, seen.name, seen.kind.0, seen.rect))
            .collect();
        panic!("{what} do not settle: {all:?}")
    })
}

/// The row of the screen with the line above `part`, at the start of `part`: the nearest one that
/// stands out from the paint under it enough to be seen.
fn line_above(window: HWND, above: RECT, part: RECT) -> Option<i32> {
    wait_until(APPEAR, || {
        let printed = Printed::of(window);
        let ground = printed.at(part.left, part.top - 1);
        (above.bottom..part.top).rev().find(|y| {
            let ink = printed.at(part.left, *y);
            ink.iter().zip(ground).any(|(a, b)| (a - b).abs() >= 8)
        })
    })
}

/// The bounds of the element of `kind` named `name`.
pub(super) fn named(seen: &[Seen], kind: UIA_CONTROLTYPE_ID, name: &str) -> Option<RECT> {
    seen.iter()
        .find(|seen| seen.kind == kind && seen.name == name && seen.rect.right > seen.rect.left)
        .map(|seen| seen.rect)
}

/// The bounds of the nodes `ids`, once every one has a place.
pub(super) fn placed<const N: usize>(seen: &[Seen], ids: &[NodeId; N]) -> Option<[RECT; N]> {
    let mut places = [RECT::default(); N];
    for (place, id) in places.iter_mut().zip(ids) {
        let id = id.to_string();
        *place = seen
            .iter()
            .find(|seen| seen.id == id && seen.rect.right > seen.rect.left)?
            .rect;
    }
    Some(places)
}

/// The help under a title breaks at the line length of the core in a wide window and at the end
/// of its row in a narrow one, and starts where the title starts.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn a_long_help_breaks_at_the_line_length_of_the_core() {
    const TITLE: &str = "Row with a long help";
    const HELP: &str = "This description is deliberately long enough to exceed the line length of \
                        the core, so it breaks before the end of a wide card.";
    let _live = live_window();
    let zeros =
        "0".repeat(WinUiTranslation::default().metric(Measure::RowDescriptionChars) as usize);
    let limit = f64::from(text_width(&zeros, Win32Translation::FONT_PIXELS, 400));
    for compact in [false, true] {
        let _area = compact.then(common::work_area::narrow_work_area);
        let row = page().child("row");
        let (_owner, window) = open(vec![
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_text(TextRef::verbatim(TITLE))
                .with_child(row_help(row.child("description"), TextRef::verbatim(HELP))),
        ]);
        let [card, title, help] = settled(window, "the row and its texts", |seen| {
            let card = seen.iter().find(|seen| seen.id == row.to_string())?.rect;
            let title = named(seen, UIA_TextControlTypeId, TITLE)?;
            Some([card, title, named(seen, UIA_TextControlTypeId, HELP)?])
        });
        let width = dip(window, help.right - help.left);
        assert!(width <= limit + 1.0, "{width} is over the limit {limit}");
        assert!(help.right <= card.right, "{help:?} leaves its row {card:?}");
        assert!(
            help.bottom - help.top > (title.bottom - title.top) * 3 / 2,
            "the help is on one line: {help:?}, title {title:?}"
        );
        assert!(
            dip(window, (help.left - title.left).abs()) <= 1.0,
            "the help {help:?} does not start under its title {title:?}"
        );
        if !compact {
            assert!(
                dip(window, card.right - card.left) > limit,
                "the row {card:?} has no room to show the limit {limit}"
            );
        }
        close(window);
    }
}

/// A permission level ends where its face ends and the levels stand the gap of the core apart,
/// each large enough to press. A plain option keeps the least width of the native control.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_permission_levels_stand_together() {
    const LEVELS: [&str; 3] = ["Allow", "Ask", "Deny"];
    const OPTION: &str = "One";
    let _live = live_window();
    let levels = page().child("levels");
    let group = TreeNode::new(levels.clone(), NodeKind::Group)
        .with_look(Look::Levels)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(LEVELS.map(|level| {
            TreeNode::new(levels.keyed("level", level), NodeKind::Chip)
                .with_text(TextRef::verbatim(level))
                .with_state(NodeState::Checked(level == "Ask"))
        }));
    let drawn = DrawnValues::for_design(Design::Windows);
    let gap = container_hints(&group, false, &drawn)
        .gap
        .map(|gap| f64::from(WinUiTranslation::default().spacing(gap)))
        .expect("the core sets the levels apart");
    let options = page().child("options");
    let plain = TreeNode::new(options.clone(), NodeKind::Group).with_child(
        TreeNode::new(options.child("one"), NodeKind::Radio)
            .with_text(TextRef::verbatim(OPTION))
            .with_state(NodeState::Checked(true)),
    );
    let (_owner, window) = open(vec![group, plain]);
    let (faces, option) = settled(window, "the levels", |seen| {
        let radio = |name| named(seen, UIA_RadioButtonControlTypeId, name);
        let [allow, ask, deny] =
            LEVELS.map(|level| radio(level).zip(named(seen, UIA_TextControlTypeId, level)));
        Some(([allow?, ask?, deny?], radio(OPTION)?))
    });
    for (level, text) in faces {
        let slack = dip(window, level.right - text.right) - f64::from(drawn.chip.padding_inline);
        assert!(
            slack.abs() <= 1.0,
            "{slack} px follow the face of a level: {faces:?}"
        );
        assert!(
            dip(window, level.right - level.left) >= 24.0
                && dip(window, level.bottom - level.top) >= 24.0,
            "a level is too small to press: {faces:?}"
        );
    }
    for pair in faces.windows(2) {
        let apart = dip(window, pair[1].0.left - pair[0].0.right);
        assert!(
            (apart - gap).abs() <= 1.0,
            "the levels are {apart} px apart, not {gap}: {faces:?}"
        );
    }
    let width = dip(window, option.right - option.left);
    assert!(width >= 120.0, "a plain option is {width} px wide");
    close(window);
}

/// Two options of one row stand the gap of their group apart: a flush option adds no padding.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_options_of_a_rule_default_stand_together() {
    let _live = live_window();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let window = wait_until(APPEAR, process_window).expect("the Rules page opens");
    let hint = localizer.text(UI_RULES_MODE_TILE_UNLISTED_HINT);
    let option = localizer.text(UI_RULES_MODE_FLOAT_UNLISTED);
    let (hint, option) = scroll_until(window, APPEAR, |automation, root| {
        let bounds = |name: &str| {
            let element = largest_live_named(automation, root, name)?;
            // SAFETY: a plain read of a live element.
            unsafe { element.CurrentBoundingRectangle() }
        };
        Ok((bounds(&hint)?, bounds(&option)?))
    })
    .expect("both options are on screen");
    let apart = dip(window, option.top - hint.bottom);
    let gap = f64::from(WinUiTranslation::default().spacing(Spacing::Related));
    assert!(
        (apart - gap).abs() <= 2.0,
        "the second option is {apart} px under the help of the first, not {gap}"
    );
    close(window);
}

/// A window of an area as the core declares it: what the row says, then what it offers.
fn area_window(row: &NodeId, name: &str) -> TreeNode {
    let (says, controls) = (row.child("says"), row.child("controls"));
    let line = |id: &NodeId| {
        TreeNode::new(id.clone(), NodeKind::Group).with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::RowPadH),
            ..LayoutSpec::of(NodeKind::Group)
        })
    };
    TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_look(Look::WindowRow)
        .with_child(
            line(&says).with_children([
                TreeNode::new(says.child("select"), NodeKind::Switch).with_look(Look::Checkbox),
                TreeNode::new(says.child("icon"), NodeKind::Diagram)
                    .with_symbol(Symbol::Application(AppGlyph::Window)),
                TreeNode::new(says.child("name"), NodeKind::Info)
                    .with_text(TextRef::verbatim(name)),
            ]),
        )
        .with_child(
            line(&controls).with_child(
                TreeNode::new(controls.child("rule"), NodeKind::Button)
                    .with_text(TextRef::verbatim("Rule")),
            ),
        )
}

/// The list of two windows of an area; the second is selected when `picked`.
fn area_list(list: NodeId, [first, second]: &[NodeId; 2], picked: bool) -> TreeNode {
    let mut selected = area_window(second, "Two").with_state(NodeState::Checked(picked));
    selected.layout.selected_fill = Some(DrawnValues::for_design(Design::Windows).selected_fill());
    TreeNode::new(list, NodeKind::List)
        .with_look(Look::RowList)
        .with_layout(LayoutSpec {
            gap: None,
            flush: true,
            ..LayoutSpec::of(NodeKind::List)
        })
        .with_children([area_window(first, "One"), selected])
}

/// Each window of an area stands on a card of its own with the padding and the least height of
/// the core, and the icon of its application in the tinted tile, in both schemes and both widths.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_windows_of_an_area_stand_on_cards() {
    let _live = live_window();
    let drawn = DrawnValues::for_design(Design::Windows);
    let look = drawn
        .look_box(Look::WindowRow)
        .expect("the core sizes a window row");
    let table = WinUiTranslation::default();
    let gap = f64::from(table.spacing(Spacing::ListRowGap));
    // The id of a row is on its content: the padding and the border of the card are around it.
    let pad = f64::from(look.padding_block + drawn.card.border_width);
    let side = f64::from(table.metric(Measure::AppTileSize));
    for (choice, scheme) in [
        (SchemeChoice::Light, &drawn.light),
        (SchemeChoice::Dark, &drawn.dark),
    ] {
        let _scheme = platform::notice_test_scheme(choice);
        let [red, green, blue, _] =
            Win32Translation::color(scheme.accent_soft, choice == SchemeChoice::Dark).to_le_bytes();
        let tint = [red, green, blue].map(i32::from);
        for compact in [false, true] {
            let _area = compact.then(common::work_area::narrow_work_area);
            let list = page().child("windows");
            let rows = [list.keyed("row", "1"), list.keyed("row", "2")];
            let says = rows[0].child("says");
            let ids = [
                rows[0].clone(),
                rows[1].clone(),
                says.child("icon"),
                rows[0].child("controls").child("rule"),
            ];
            let (_owner, window) = open(vec![area_list(list, &rows, false)]);
            let [row, next, icon, rule] =
                settled(window, "the window rows", |seen| placed(seen, &ids));
            let case = format!("{choice:?}, compact {compact}: row {row:?}, icon {icon:?}");
            let least = f64::from(look.min_height.unwrap_or(0));
            assert!(
                dip(window, row.bottom - row.top) + 2.0 * pad >= least - 1.0,
                "the card is lower than {least} px, {case}"
            );
            assert!(
                (dip(window, next.top - row.bottom) - gap - 2.0 * pad).abs() <= 1.0,
                "the card of the next row {next:?} is not {gap} px below, {case}"
            );
            assert!(
                rule.right <= row.right && rule.bottom <= row.bottom,
                "the action {rule:?} leaves its row, {case}"
            );
            assert!(
                (dip(window, icon.right - icon.left) - side).abs() <= 1.0,
                "the tile is not {side} px wide, {case}"
            );
            let inside = px(window, 4);
            // The first frames of a window hold no paint yet.
            let mut last = None;
            wait_until(APPEAR, || {
                let printed = Printed::of(window);
                let [face, ground, tile] = [
                    (row.left - inside, (row.top + row.bottom) / 2),
                    (row.left, (row.bottom + next.top) / 2),
                    (icon.left + inside, (icon.top + icon.bottom) / 2),
                ]
                .map(|(x, y)| printed.at(x, y));
                last = Some((face, ground, tile));
                let tinted = tile
                    .iter()
                    .zip(tint)
                    .all(|(got, want)| (got - want).abs() <= 3);
                (face != ground && tinted).then_some(())
            })
            .unwrap_or_else(|| {
                panic!("card face, ground and tile are {last:?}, the tint is {tint:?}, {case}")
            });
            close(window);
        }
    }
}

/// The help and the button at the foot of a wide page share one line, the button at its end; in
/// the narrow form they stay inside the page and never cover each other. A line sets them apart
/// from the page above, with the space the core keeps around it.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_foot_of_a_page_keeps_its_help_and_its_button_together() {
    let _live = live_window();
    let full = contributed_page_tree();
    let foot_node = full
        .root()
        .children
        .last()
        .expect("the page has a foot")
        .clone();
    let block = TreeNode::new(full.root().id.child("block"), NodeKind::Info)
        .with_text(TextRef::verbatim("Block"));
    let ids = [
        block.id.clone(),
        restore_foot(&full.root().id),
        restore_help(&full.root().id),
        restore_button(&full.root().id),
    ];
    let table = WinUiTranslation::default();
    let drawn = DrawnValues::for_design(Design::Windows);
    let above = table.spacing(Spacing::Section)
        + table.metric(Measure::Hairline)
        + table.spacing(Spacing::FilterRow);
    for (compact, choice) in [(false, SchemeChoice::Light), (true, SchemeChoice::Dark)] {
        let _area = compact.then(common::work_area::narrow_work_area);
        let _scheme = platform::notice_test_scheme(choice);
        for locale in ["en", "de", "ru"] {
            let page = TreeNode::new(full.root().id.clone(), NodeKind::Page);
            let (_owner, window) = open_page(
                locale,
                Tree::of(page.with_children([block.clone(), foot_node.clone()])),
            );
            let [block, foot, help, button] =
                settled(window, "the foot of the page", |seen| placed(seen, &ids));
            let case = format!(
                "{locale}, {choice:?}, compact {compact}: block {block:?}, foot {foot:?}, help {help:?}, \
                 button {button:?}"
            );
            let near = |a: i32, b: i32| dip(window, (a - b).abs()) <= 1.0;
            assert!(
                near(help.left, foot.left),
                "the help starts the line, {case}"
            );
            assert!(
                help.right <= foot.right && button.right <= foot.right,
                "a part leaves the page, {case}"
            );
            assert!(
                (dip(window, foot.top - block.bottom) - f64::from(above)).abs() <= 1.0,
                "the foot is not {above} px under the block, {case}"
            );
            assert!(
                line_above(window, block, foot).is_some(),
                "no line shows above the foot, {case}"
            );
            if compact && button.top >= help.bottom {
                let hints = container_hints(&foot_node, compact, &drawn);
                let between = hints.line_gap.expect("the foot has a line gap");
                assert!(
                    (dip(window, button.top - help.bottom) - f64::from(table.spacing(between)))
                        .abs()
                        <= 1.0,
                    "the lines do not stand {between:?} apart, {case}"
                );
            } else if compact {
                assert!(
                    button.left >= help.right,
                    "the button covers the help, {case}"
                );
            } else {
                assert!(
                    near(button.right, foot.right),
                    "the button ends the line, {case}"
                );
                assert!(
                    button.left >= help.right
                        && near(
                            (button.top + button.bottom) / 2,
                            (help.top + help.bottom) / 2
                        ),
                    "the help and the button do not share a line, {case}"
                );
            }
            close(window);
        }
    }
}

/// A word `width` pixels wide in the font of a button.
fn word(width: u32) -> String {
    const LETTERS: [&str; 7] = ["", "i", "t", "s", "a", "m", "w"];
    let measure = |text: &str| text_width(text, Win32Translation::FONT_PIXELS, 400);
    let most = (width / measure("0")) as usize;
    (most.saturating_sub(4)..=most)
        .flat_map(|zeros| LETTERS.map(|first| "0".repeat(zeros) + first))
        .flat_map(|start| LETTERS.map(|last| start.clone() + last))
        .find(|text| measure(text) == width)
        .unwrap_or_else(|| panic!("no word is {width} px wide"))
}

/// The button stands on the line of the help while the help keeps the least width of the core
/// there, and under the help when the button is one pixel wider.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_foot_stacks_one_pixel_after_the_least_width_of_its_help() {
    let _live = live_window();
    let full = contributed_page_tree();
    let page = &full.root().id;
    let foot = full.root().children.last().expect("the page has a foot");
    let ids = [restore_foot(page), restore_help(page), restore_button(page)];
    let table = WinUiTranslation::default();
    let drawn = DrawnValues::for_design(Design::Windows);
    for compact in [false, true] {
        let _area = compact.then(common::work_area::narrow_work_area);
        let hints = container_hints(foot, compact, &drawn);
        let line = CompactWrap::new(
            compact,
            child_hints(foot, compact, &table, &drawn).compact,
            table.metric(Measure::PageColumnMaxWidth),
            drawn.page_padding_compact,
            hints.resolved_gap(&table),
            hints.pad_name,
            &table,
        );
        let help = table.metric(Measure::FootHelpMinWidth);
        let most = line.room() - line.gap() - help - drawn.chip_padding;
        for (width, one_line) in [(most, true), (most + 1, false)] {
            let mut foot = foot.clone();
            let button = foot.children.last_mut().expect("the foot has a button");
            button.text = Some(TextRef::verbatim(word(width)));
            let tree = Tree::of(TreeNode::new(page.clone(), NodeKind::Page).with_child(foot));
            let (_owner, window) = open_page("en", tree);
            let [foot, help, button] =
                settled(window, "the foot of the page", |seen| placed(seen, &ids));
            let case = format!(
                "compact {compact}, a text of {width} px: foot {foot:?}, help {help:?}, \
                 button {button:?}"
            );
            assert_eq!(button.top < help.bottom, one_line, "{case}");
            let (end, edge) = if one_line {
                (button.right, foot.right)
            } else {
                (button.left, foot.left)
            };
            assert!(dip(window, (end - edge).abs()) <= 1.0, "{case}");
            if !one_line {
                let between = table.spacing(hints.line_gap.expect("the foot has a line gap"));
                let apart = dip(window, button.top - help.bottom);
                assert!((apart - f64::from(between)).abs() <= 1.0, "{case}");
            }
            close(window);
        }
    }
}

/// The card of a selected window takes the fill of the core up to its border, over the face that
/// the card of a window beside it shows, in both schemes.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_card_of_a_selected_window_takes_the_fill_of_the_core() {
    let _live = live_window();
    let tint = DrawnValues::for_design(Design::Windows).selected_fill();
    for choice in [SchemeChoice::Light, SchemeChoice::Dark] {
        let _scheme = platform::notice_test_scheme(choice);
        let [red, green, blue, _] =
            Win32Translation::role(tint.color, choice == SchemeChoice::Dark).to_le_bytes();
        let ink = [red, green, blue].map(i32::from);
        let list = page().child("windows");
        let rows = [list.keyed("row", "1"), list.keyed("row", "2")];
        let (_owner, window) = open(vec![area_list(list, &rows, true)]);
        let contents = settled(window, "the window rows", |seen| placed(seen, &rows));
        // In the padding of the card, beside its content.
        let inside = px(window, 4);
        // The first frames of a window hold no paint yet.
        let mut last = None;
        wait_until(APPEAR, || {
            let printed = Printed::of(window);
            let [face, picked] =
                contents.map(|row| printed.at(row.left - inside, (row.top + row.bottom) / 2));
            let percent = i32::from(tint.percent);
            let wanted: [i32; 3] = std::array::from_fn(|channel| {
                (face[channel] * (100 - percent) + ink[channel] * percent + 50) / 100
            });
            last = Some((face, picked, wanted));
            let filled = picked
                .iter()
                .zip(wanted)
                .all(|(got, want)| (got - want).abs() <= 2);
            (picked != face && filled).then_some(())
        })
        .unwrap_or_else(|| {
            panic!("{choice:?}: the face, the selected card and the colour it needs are {last:?}")
        });
        close(window);
    }
}

/// The settings and the buttons of the card of a layout each stand under a line, with the space
/// of the core between the line and the part.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn lines_set_the_parts_of_the_layout_card_apart() {
    let _live = live_window();
    let drawn = DrawnValues::for_design(Design::Windows);
    let card = page().child("detail");
    let head = card.child("head");
    let part = |name: &str, look: Look| {
        let id = card.child(name);
        TreeNode::new(id.clone(), NodeKind::Group)
            .with_look(look)
            .with_layout(LayoutSpec {
                divider: true,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(id.child("text"), NodeKind::Info)
                    .with_text(TextRef::verbatim("Part")),
            )
    };
    let (knobs, actions) = (part("knobs", Look::Knobs), part("actions", Look::Actions));
    let ids = [head.clone(), knobs.id.clone(), actions.id.clone()];
    let card = TreeNode::new(card, NodeKind::Card)
        .with_look(Look::Detail)
        .with_children([
            TreeNode::new(head, NodeKind::Info).with_text(TextRef::verbatim("Head")),
            knobs,
            actions,
        ]);
    for choice in [SchemeChoice::Light, SchemeChoice::Dark] {
        let _scheme = platform::notice_test_scheme(choice);
        let (_owner, window) = open(vec![card.clone()]);
        let [head, knobs, actions] =
            settled(window, "the parts of the card", |seen| placed(seen, &ids));
        for (above, part, pad) in [
            (head, knobs, drawn.layouts.knobs_padding_top),
            (knobs, actions, drawn.layouts.actions_padding_top),
        ] {
            let line = line_above(window, above, part)
                .unwrap_or_else(|| panic!("{choice:?}: no line shows above {part:?}"));
            let space = dip(window, part.top - 1 - line);
            assert!(
                (space - f64::from(pad)).abs() <= 1.0,
                "{choice:?}: {space} px, not {pad}, stand between the line and {part:?}"
            );
        }
        close(window);
    }
}

/// The row that adds a layout and the button of a toast keep the padding of the core, not that of
/// the native style.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_buttons_with_a_padding_of_their_own_keep_it() {
    const ADD: &str = "Add a layout";
    const UNDO: &str = "Undo";
    let _live = live_window();
    let drawn = DrawnValues::for_design(Design::Windows);
    let toast = page().child("toast");
    let (_owner, window) = open(vec![
        TreeNode::new(page().child("add"), NodeKind::Button)
            .with_look(Look::AddRow)
            .with_text(TextRef::verbatim(ADD)),
        TreeNode::new(toast.clone(), NodeKind::Toast)
            .with_text(TextRef::verbatim("The rule is gone"))
            .with_child(
                TreeNode::new(toast.child("undo"), NodeKind::Button)
                    .with_text(TextRef::verbatim(UNDO)),
            ),
    ]);
    let [add, add_text, undo] = settled(window, "the two buttons", |seen| {
        Some([
            named(seen, UIA_ButtonControlTypeId, ADD)?,
            named(seen, UIA_TextControlTypeId, ADD)?,
            named(seen, UIA_ButtonControlTypeId, UNDO)?,
        ])
    });
    let inline = dip(window, add_text.left - add.left);
    let block = dip(window, add_text.top - add.top);
    assert!(
        inline >= f64::from(drawn.layouts.add_padding_inline) - 0.5
            && block >= f64::from(drawn.layouts.add_padding_block) - 0.5,
        "the text of the row stands {inline} and {block} px inside: {add:?} {add_text:?}"
    );
    let height = dip(window, undo.bottom - undo.top);
    assert!(
        (height - f64::from(drawn.toast.action_min_height)).abs() <= 1.0,
        "the button of the toast is {height} px high: {undo:?}"
    );
    close(window);
}

/// The text of a flush button starts where the text under it starts, and the button keeps the
/// size of a native one.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_text_of_a_flush_button_lines_up_with_the_text_under_it() {
    let _live = live_window();
    let _scheme = platform::notice_test_scheme(SchemeChoice::Light);
    let copy = page().child("card").child("copy");
    let ids = [copy.child("title"), copy.child("description")];
    let text = || TextRef::verbatim("Windows");
    let (_owner, window) = open(vec![
        TreeNode::new(page().child("card"), NodeKind::Card).with_child(
            TreeNode::new(copy, NodeKind::Group).with_children([
                TreeNode::new(ids[0].clone(), NodeKind::Button)
                    .with_look(Look::Borderless)
                    .with_layout(LayoutSpec {
                        flush: true,
                        ..LayoutSpec::of(NodeKind::Button)
                    })
                    .with_text(text()),
                TreeNode::new(ids[1].clone(), NodeKind::Info).with_text(text()),
            ]),
        ),
    ]);
    let [title, description] = settled(window, "the two texts", |seen| placed(seen, &ids));
    let starts = wait_until(APPEAR, || {
        let printed = Printed::of(window);
        let start = |rect: RECT| {
            // The first row of either element is above its text.
            let ground = printed.at(rect.left + 1, rect.top + 1);
            (rect.left..rect.right).find(|x| {
                (rect.top..rect.bottom).any(|y| {
                    let ink = printed.at(*x, y);
                    ink.iter().zip(ground).any(|(a, b)| (a - b).abs() > 60)
                })
            })
        };
        start(title).zip(start(description))
    });
    let (above, under) = starts.expect("both texts are painted");
    assert!(
        dip(window, (above - under).abs()) <= 1.0,
        "the title starts at {above} and the text under it at {under}: {title:?} {description:?}"
    );
    let native = f64::from(WinUiTranslation::default().control_size(ControlSize::Regular));
    assert!(
        dip(window, title.bottom - title.top) >= native - 1.0,
        "the button is lower than {native} px: {title:?}"
    );
    assert!(
        dip(window, description.left - title.left) > 0.0,
        "the button gave up its room beside the text: {title:?} {description:?}"
    );
    close(window);
}
