// SPDX-License-Identifier: GPL-3.0-or-later
//! The placement half of the peer tests for Qt: where the live QML items of the settings pages sit
//! against the frames `solve` gives for the same tree at the same size.
//!
//! `peer_factory.rs` holds role, name and state of every peer; Qt keeps no frame in a peer (QML
//! containers place), so the place is read here, from the real items: `PreferencesWindow.qml`'s
//! `collectFrames()` maps every item that names its node (`nodeId`) to the window with
//! `mapToItem(null)`, and `solve` receives only the live Kirigami inputs.
//! Missing items fail the same check as misplaced items.

use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe, wait_until_still};
use std::collections::HashMap;
use tessera_i18n::Localizer;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui::preferences::pages::settings_state::sections;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::{Platform, SectionId};

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Rect, Size, Viewport};
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui_qt::profile::{QtProfile, QtRole};
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, SWEPT_SCHEMES, SWEPT_WIDTHS, SessionState, dump_swept_page,
    layout_violations, order_violations, peer_violations, sweep, swept_session,
};

use tessera_ui_tables::qt::QtTable;

fn table_for(values: &serde_json::Value) -> QtTable {
    QtTable::from_units(&serde_json::from_value(values["units"].clone()).unwrap())
}

/// One item the window drew for a node: its place relative to the page and its implicit size.
#[derive(Clone, Copy)]
struct Item {
    rect: Rect,
    implicit: Size,
    whole: bool,
    wraps: bool,
    number_step: Option<u32>,
}

struct Window<'a> {
    tree: &'a Tree,
    items: HashMap<NodeId, Item>,
    // The title each row draws, by the row: what the label asks for.
    titles: HashMap<NodeId, Size>,
    viewport: Viewport,
    drawn: DrawnValues,
}

impl PeerInventory for Window<'_> {
    type Role = QtRole;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<QtRole>> {
        let node = self.tree.get(id)?;
        let item = self.items.get(id)?;
        // A box without a slider exposes no step, even if the underlying
        // setting has one. Read that distinction from the realized row.
        let mut state = node.state.clone();
        if let (NodeState::Number(number), Some(step)) = (&mut state, item.number_step) {
            number.step = step;
        }
        Some(PeerFacts {
            role: <QtProfile as tessera_ui::toolkit::profile::Profile>::role(node.kind),
            accessible_name: node
                .accessible_name
                .as_ref()
                .or(node.text.as_ref())
                .map(|name| name.resolve(&Localizer::with_locale("en")))
                .unwrap_or_default(),
            rect: item.rect,
            state,
            selected: node.selected,
            enabled: node.enabled,
        })
    }

    fn viewport(&self) -> Viewport {
        self.viewport
    }

    fn drawn(&self) -> &DrawnValues {
        &self.drawn
    }

    // The measure: what the live item asks for.
    fn measure(&self, node: &TreeNode, room: u32) -> Size {
        // A row's own text is its title label, not the row, unless the item places its own parts.
        if node.kind == NodeKind::ListRow
            && node.children.is_empty()
            && !self.items.get(&node.id).is_some_and(|item| item.whole)
            && let Some(title) = self.titles.get(&node.id)
        {
            return *title;
        }
        self.items.get(&node.id).map_or(
            Size {
                width: 0,
                height: 0,
            },
            |item| Size {
                width: if item.wraps {
                    item.implicit.width.min(room)
                } else {
                    item.implicit.width
                },
                ..item.implicit
            },
        )
    }

    // The device pixel: the items sit at fractional pixels, the frames are whole.
    fn tolerance(&self) -> u32 {
        1
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// What `collectFrames()` reads of every item that names its node.
fn collected(open: &OpenWindow) -> Vec<serde_json::Value> {
    assert!(
        open.root.invoke("collectFrames"),
        "the window collects its frames"
    );
    serde_json::from_str(&open.text("preferences", "frames")).unwrap()
}

/// The tree the window is drawing, nested under its `content` Page root as QML anchors it. An
/// item that places its own parts is a leaf of it.
fn settings_tree(open: &OpenWindow) -> Option<Tree> {
    let frames = collected(open);
    let whole = |id: &str| {
        frames
            .iter()
            .any(|frame| frame["whole"] == true && frame["id"] == id)
    };
    let app = open.app();
    let page = app.controller().finished_page()?;
    tessera_ui_qt::preferences::shell::panel_tree(page, &app.drawn(), whole)
}

/// What an item asks for, as the page tells the resolver: rounded up, so no text is cut.
fn whole_pixels(value: f64) -> u32 {
    value.max(0.0).ceil() as u32
}

fn round(value: f64) -> u32 {
    value.max(0.0).round() as u32
}

/// The live table and the items the window drew for `tree`, read from `collectFrames()`.
fn read_window<'a>(open: &OpenWindow, tree: &'a Tree) -> (QtTable, Window<'a>) {
    let frames = collected(open);
    let values: serde_json::Value =
        serde_json::from_str(&open.text("preferences", "translation")).unwrap();
    let live = table_for(&values);
    let number = |frame: &serde_json::Value, key: &str| frame[key].as_f64().unwrap_or(0.0);
    let panel = frames
        .iter()
        .find(|frame| frame["id"] == "@anchor")
        .unwrap();
    let titles: HashMap<NodeId, Size> = frames
        .iter()
        .filter_map(|frame| {
            let raw = frame["id"].as_str()?.strip_suffix("#title")?;
            let id = tree
                .nodes()
                .find(|node| raw == node.id.to_string())?
                .id
                .clone();
            Some((
                id,
                Size {
                    width: whole_pixels(number(frame, "iw")),
                    height: whole_pixels(number(frame, "ih")),
                },
            ))
        })
        .collect();
    let items: HashMap<NodeId, Item> = frames
        .iter()
        .filter(|frame| frame["id"] != "@anchor")
        .filter_map(|frame| {
            let raw = frame["id"].as_str().unwrap();
            let id = tree
                .nodes()
                .find(|node| raw == node.id.to_string())?
                .id
                .clone();
            Some((
                id,
                Item {
                    rect: Rect {
                        x: round(number(frame, "x") - number(panel, "x")),
                        y: round(number(frame, "y") - number(panel, "y")),
                        width: round(number(frame, "w")),
                        height: round(number(frame, "h")),
                    },
                    whole: frame["whole"] == true,
                    wraps: frame["wraps"] == true,
                    number_step: frame["step"].as_u64().and_then(|n| u32::try_from(n).ok()),
                    implicit: Size {
                        width: whole_pixels(number(frame, "iw")),
                        height: whole_pixels(number(frame, "ih")),
                    },
                },
            ))
        })
        .collect();
    let window = Window {
        tree,
        items,
        titles,
        drawn: open.app().drawn(),
        viewport: Viewport {
            size: Size {
                width: round(number(panel, "w")),
                height: round(number(panel, "h")),
            },
            compact: panel["compact"].as_bool().unwrap(),
        },
    };
    (live, window)
}

/// Every way the page `at` stands off the resolver's frames or breaks a layout invariant.
fn page_violations(at: &str, tree: &Tree, live: &QtTable, window: &Window) -> Vec<String> {
    let peers = peer_violations::<QtProfile>(tree, live, window);
    let layout = layout_violations::<QtProfile>(tree, live, window)
        .into_iter()
        .map(|violation| format!("{:?}: {}", violation.invariant, violation.message));
    peers
        .into_iter()
        .chain(layout)
        .chain(order_violations(tree, window))
        .map(|line| format!("{at}: {line}"))
        .collect()
}

/// Pin the palette once for the whole pass. Re-theming per page dominates the deadline.
fn check_swept_pages(scheme: ColorScheme) {
    let open = OpenWindow::builder().locale("en").open();
    let mut wrong = Vec::new();
    let mut without = Vec::new();
    let mut read = 0;
    let _scheme = PinnedScheme::new(scheme == ColorScheme::Dark);
    for page in sweep::<QtProfile>(Platform::Linux).filter(|page| page.scheme == scheme) {
        let width = page.viewport.size.width.to_string();
        assert!(open.root.set_text("preferences", "fixedWidth", &width));
        open.show(page.section);
        wait_until_still(open.root);
        let at = format!("{:?} at {width} ({:?})", page.section, page.scheme);
        let Some(tree) = settings_tree(&open) else {
            without.push(at);
            continue;
        };
        let (live, window) = read_window(&open, &tree);
        read += window.items.len();
        wrong.extend(page_violations(&at, &tree, &live, &window));
        dump_swept_page("kde", &page, &tree, &window);
    }
    assert!(without.is_empty(), "pages with no tree: {without:?}");
    assert!(
        read > 0,
        "no item named its node: the readout reads nothing"
    );
    assert!(
        wrong.is_empty(),
        "layout invariants broken:\n{}",
        wrong.join("\n")
    );
}

fn check_layouts_notice(state: SessionState) {
    let (mut model, _) = swept_session(state, Platform::Linux);
    let failed = state == SessionState::SaveFailed;
    let (name, words) = if failed {
        model.layout_suggestions.clear();
        model.main_pane_count = 2;
        ("feedback", "Disk full")
    } else {
        ("layouts-suggestion", "DP-2")
    };
    let open = OpenWindow::builder()
        .locale("en")
        .model(model)
        .judge(|_, _| {
            Err(tessera_ui::ChangeFailure::NotSaved {
                message: "Disk full".into(),
                detail: String::new(),
            })
        })
        .open();
    open.show(SectionId::Layouts);
    if failed {
        let count = "layout-knob-session.main-pane-count";
        assert!(open.root.set_text(count, "value", "3"));
        assert!(open.root.emit(count, "valueModified"));
        crate::support::settle();
    }
    check_notices(&open, &format!("Layouts {state:?}"), &[(name, words)]);
}

/// The notices `(item, words)` of the open page at every swept width, in both schemes.
fn check_notices(open: &OpenWindow, page: &str, notices: &[(&str, &str)]) {
    for scheme in SWEPT_SCHEMES {
        let _scheme = PinnedScheme::new(scheme == ColorScheme::Dark);
        for width in SWEPT_WIDTHS {
            let at = format!("{page} at {width} ({scheme:?})");
            assert!(
                open.root
                    .set_text("preferences", "fixedWidth", &width.to_string())
            );
            wait_until_still(open.root);
            for (name, words) in notices {
                assert_eq!(open.text(name, "visible"), "true", "{at}: {name}");
                assert!(open.text(name, "text").contains(words), "{at}: {name}");
                let [x, _, w, h] = open.root.item_rect(name).expect("notice frame");
                assert!(
                    x >= 0.0 && w > 0.0 && h > 0.0 && x + w <= f64::from(width) + 1.0,
                    "{at}: {name} at {x} with size {w} by {h}"
                );
            }
            let tree = settings_tree(open).expect("Layouts tree");
            let (live, window) = read_window(open, &tree);
            let wrong = page_violations(&at, &tree, &live, &window);
            assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        }
    }
}

const LIGHT: ColorScheme = ColorScheme::Light;
const DARK: ColorScheme = ColorScheme::Dark;

crate::support::qt_tests! {
    fn layouts_with_a_failed_save_at_every_swept_width() {
        check_layouts_notice(SessionState::SaveFailed);
    }

    fn layouts_with_a_suggestion_at_every_swept_width() {
        check_layouts_notice(SessionState::LayoutSuggestion);
    }

    fn layouts_with_a_swap_offer_and_its_undo_at_every_swept_width() {
        let open = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                model.swap_offer = Some(tessera_ui::preferences::SwapOfferRow {
                    id: "offer".to_owned(),
                    layout: "Wide".to_owned(),
                    conflict: "Music needs more room.".to_owned(),
                    outside_cycle: true,
                });
                model.swap_undo = Some(tessera_ui::preferences::SwapUndoRow {
                    id: "before".to_owned(),
                    receipt: "Music and Messages swapped places.".to_owned(),
                });
            })
            .open();
        open.show(SectionId::Layouts);
        check_notices(
            &open,
            "Layouts with swap bands",
            &[
                ("layouts-swap-offer", "Music needs more room."),
                ("layouts-swap-undo", "swapped places"),
            ],
        );
    }

    fn the_scheme_cases_cover_every_swept_page_once() {
        let cases = [LIGHT, DARK];
        assert_eq!(cases.len(), SWEPT_SCHEMES.len());
        for page in sweep::<QtProfile>(Platform::Linux) {
            let matches = cases.iter().filter(|&&scheme| scheme == page.scheme).count();
            assert_eq!(matches, 1, "{:?} {:?} {:?}", page.section, page.state, page.scheme);
        }
    }
    /// The live `Translation.qml` answers every number the core resolves.
    fn the_live_translation_answers_every_core_name() {
        let open = OpenWindow::open();
        assert!(open.root.invoke("collectFrames"), "the window collects its frames");
        let values: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        for (name,expected) in table_for(&values).values(){
            assert_eq!(values[&name],expected,"{name}");
        }
    }

    /// Every settings page: the items the window drew sit where the resolver puts their nodes.
    fn the_settings_items_sit_where_the_resolver_puts_their_nodes() {
        let open = OpenWindow::open();
        let mut wrong = Vec::new();
        let mut read = 0;
        let mut without = Vec::new();
        for section in sections() {
            open.show(*section);
            wait_until_still(open.root);
            let Some(tree) = settings_tree(&open) else {
                without.push(format!("{section:?}"));
                continue;
            };
            let (live, window) = read_window(&open, &tree);
            for line in peer_violations::<QtProfile>(&tree, &live, &window) {
                wrong.push(format!("{section:?}: {line}"));
            }
            read += window.items.len();
        }
        assert!(without.is_empty(), "pages with no tree: {without:?}");
        assert!(read > 0, "no item named its node: the readout reads nothing");
        assert!(wrong.is_empty(), "items off the resolver's frames:\n{}", wrong.join("\n"));
    }

    fn swept_pages_keep_the_layout_invariants_in_light_mode() {
        check_swept_pages(LIGHT);
    }

    fn swept_pages_keep_the_layout_invariants_in_dark_mode() {
        check_swept_pages(DARK);
    }

    /// The pages of a session with two monitors, windows, rules and a selection keep the same
    /// invariants: a part that names no node, or that keeps a place of its own, fails here.
    fn every_page_of_a_busy_session_keeps_the_layout_invariants() {
        let (model, windows) = swept_session(SessionState::Populated, Platform::Linux);
        let open = OpenWindow::builder()
            .locale("en")
            .model(model)
            .windows(OpenWindows::Listed(windows))
            .open();
        let mut wrong = Vec::new();
        let mut check = |at: String| {
            wait_until_still(open.root);
            let tree = settings_tree(&open).unwrap_or_else(|| panic!("{at} has no tree"));
            let (live, window) = read_window(&open, &tree);
            wrong.extend(page_violations(&at, &tree, &live, &window));
        };
        for width in SWEPT_WIDTHS {
            assert!(open.root.set_text("preferences", "fixedWidth", &width.to_string()));
            for section in SECTIONS {
                open.show(section.id);
                check(format!("{:?} at {width}", section.id));
            }
            open.show(SectionId::Session);
            assert!(open.root.emit("areas-window-10", "toggled"), "the window is listed");
            check(format!("a selection at {width}"));
            assert!(open.root.emit("areas-clear", "clicked"), "the bar drops the selection");
        }
        assert!(wrong.is_empty(), "{} broken:\n{}", wrong.len(), wrong.join("\n"));
    }
}
