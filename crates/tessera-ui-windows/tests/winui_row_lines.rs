// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the widths and the gaps the core gives the parts of a row, measured on the native
//! elements of a WinUI window. Off Windows it is UNRUN.
#![cfg(windows)]

mod common;

use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    dip, largest_live_named, live_window, process_window, scroll_until, wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_i18n::ids::{UI_RULES_MODE_FLOAT_UNLISTED, UI_RULES_MODE_TILE_UNLISTED_HINT};
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::rows::row_help;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, LayoutSpec, TranslationTable, container_hints};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui::{ActionBus as _, Design, PreferencesHost as _};
use tessera_ui_platform_windows::render::text::text_width;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::{Win32RuntimeAdapter, WinUiTranslation, platform};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Accessibility::{
    TreeScope_Descendants, UIA_CONTROLTYPE_ID, UIA_RadioButtonControlTypeId, UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

const APPEAR: Duration = Duration::from_secs(30);

/// The page the tests declare their rows on.
fn page() -> NodeId {
    NodeId::root(Surface::Preferences).child("row-lines")
}

/// Opens a window that shows `rows`; the first value keeps it open.
fn open(rows: Vec<TreeNode>) -> (impl Sized, HWND) {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let tree = Tree::of(TreeNode::new(page(), NodeKind::Page).with_children(rows));
    let owner = platform::open_trees(&model, vec![tree]).expect("the page opens");
    let window = wait_until(APPEAR, process_window).expect("the window appears");
    (owner, window)
}

fn close(window: HWND) {
    // SAFETY: only asks the window this test opened to close.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    wait_until(APPEAR, || (process_window() != Some(window)).then_some(()))
        .expect("the window closes");
}

/// A native element: its automation id, its name, its control type and its bounds.
struct Seen {
    id: String,
    name: String,
    kind: UIA_CONTROLTYPE_ID,
    rect: RECT,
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
fn settled<T: Copy + PartialEq>(
    window: HWND,
    what: &str,
    probe: impl Fn(&[Seen]) -> Option<T>,
) -> T {
    let mut last = None;
    wait_until(APPEAR, || {
        let now = seen(window).and_then(|seen| probe(&seen));
        let still = now == last;
        last = now;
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

/// The bounds of the element of `kind` named `name`.
fn named(seen: &[Seen], kind: UIA_CONTROLTYPE_ID, name: &str) -> Option<RECT> {
    seen.iter()
        .find(|seen| seen.kind == kind && seen.name == name && seen.rect.right > seen.rect.left)
        .map(|seen| seen.rect)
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
