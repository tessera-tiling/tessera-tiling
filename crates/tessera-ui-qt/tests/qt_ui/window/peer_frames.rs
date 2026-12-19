// SPDX-License-Identifier: GPL-3.0-or-later
//! The placement half of the peer tests for Qt: where the live QML items of the settings pages sit
//! against the frames `solve` gives for the same tree at the same size.
//!
//! `peer_factory.rs` holds role, name and state of every peer; Qt keeps no frame in a peer (QML
//! containers place), so the place is read here, from the real items: `PreferencesWindow.qml`'s
//! `collectFrames()` maps every item that names its node (`nodeId`) to the window with
//! `mapToItem(null)`, and the table `solve` runs with is the live `Translation.qml` (its numbers,
//! `Kirigami.Units` ones included). The expected frames are the resolver's, never what the
//! resolver handed to QML. Nodes with no item yet (the sidebar, the settings panel's own
//! heading/diagram parts, the HUD and the rest of the pages) are counted and printed, not
//! passed over silently.

use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe};
use std::collections::HashMap;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::settings_state::sections;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Rect, Size, TranslationTable, Viewport};
use tessera_ui::toolkit::names::{ColorScheme, ControlSize, Measure, Spacing, Text};
use tessera_ui_qt::profile::{QtProfile, QtRole};
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, SWEPT_SCHEMES, dump_swept_page, layout_violations, order_violations,
    peer_violations, sweep,
};

/// The live numbers of `Translation.qml`.
struct Live(HashMap<String, f64>);

impl Live {
    fn value(&self, property: String) -> u32 {
        self.0
            .get(&property)
            .map_or(0, |value| value.round() as u32)
    }
}

impl TranslationTable for Live {
    fn spacing(&self, name: Spacing) -> u32 {
        self.value(format!("spacing{name:?}"))
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        self.value(format!("control{name:?}"))
    }
    fn text(&self, name: Text) -> u32 {
        self.value(format!("text{name:?}"))
    }
    fn metric(&self, name: Measure) -> u32 {
        self.value(format!("measure{name:?}"))
    }
    // The window draws the page head in the shell, above the list.
    fn page_head_in_list(&self) -> bool {
        false
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// One item the window drew for a node: its place relative to the page and its implicit size.
#[derive(Clone, Copy)]
struct Item {
    rect: Rect,
    implicit: Size,
}

struct Window<'a> {
    tree: &'a Tree,
    items: HashMap<NodeId, Item>,
    // The title each row draws, by the row: what the label asks for.
    titles: HashMap<NodeId, Size>,
    viewport: Viewport,
}

impl PeerInventory for Window<'_> {
    type Role = QtRole;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<QtRole>> {
        let node = self.tree.get(id)?;
        let item = self.items.get(id)?;
        // Only the place is read here; the rest is `peer_factory.rs`'s.
        Some(PeerFacts {
            role: <QtProfile as tessera_ui::toolkit::profile::Profile>::role(node.kind),
            accessible_name: node
                .accessible_name
                .as_ref()
                .or(node.text.as_ref())
                .map(|name| name.resolve(&Localizer::with_locale("en")))
                .unwrap_or_default(),
            rect: item.rect,
            state: node.state.clone(),
            selected: node.selected,
            enabled: node.enabled,
        })
    }

    fn viewport(&self) -> Viewport {
        self.viewport
    }

    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }

    // The measure: what the live item asks for.
    fn measure(&self, node: &TreeNode, _: u32) -> Size {
        // A row's own text is its title label, not the row.
        if node.kind == NodeKind::ListRow
            && node.children.is_empty()
            && let Some(title) = self.titles.get(&node.id)
        {
            return *title;
        }
        self.items.get(&node.id).map_or(
            Size {
                width: 0,
                height: 0,
            },
            |item| item.implicit,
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

/// The tree the window is drawing, nested under its `content` Page root as QML anchors it.
fn settings_tree(open: &OpenWindow) -> Option<Tree> {
    let tree = open.app().controller().page()?.tree().clone();
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = TreeNode::new(content, NodeKind::Page).with_child(tree.root().clone());
    Tree::new(page).ok()
}

fn round(value: f64) -> u32 {
    value.max(0.0).round() as u32
}

/// The live table and the items the window drew for `tree`, read from `collectFrames()`.
fn read_window<'a>(open: &OpenWindow, tree: &'a Tree) -> (Live, Window<'a>) {
    assert!(
        open.root.invoke("collectFrames"),
        "the window collects its frames"
    );
    let frames: serde_json::Value =
        serde_json::from_str(&open.text("preferences", "frames")).unwrap();
    let values: serde_json::Value =
        serde_json::from_str(&open.text("preferences", "translation")).unwrap();
    let live = Live(
        values
            .as_object()
            .unwrap()
            .iter()
            .filter_map(|(name, value)| Some((name.clone(), value.as_f64()?)))
            .collect(),
    );
    let frames = frames.as_array().unwrap();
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
                    width: round(number(frame, "iw")),
                    height: round(number(frame, "ih")),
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
                    implicit: Size {
                        width: round(number(frame, "iw")),
                        height: round(number(frame, "ih")),
                    },
                },
            ))
        })
        .collect();
    let window = Window {
        tree,
        items,
        titles,
        viewport: Viewport {
            size: Size {
                width: round(number(panel, "w")),
                height: round(number(panel, "h")),
            },
            compact: false,
        },
    };
    (live, window)
}

crate::support::qt_tests! {
    /// The live `Translation.qml` answers every number the core resolves.
    fn the_live_translation_answers_every_core_name() {
        let open = OpenWindow::open();
        assert!(open.root.invoke("collectFrames"), "the window collects its frames");
        let values: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        // An unbounded measure (`Infinity`) is exported as `null`: present, not a number.
        let has = |key: String| values.get(&key).is_some();
        let mut missing = Vec::new();
        for name in Spacing::ALL {
            if !has(format!("spacing{name:?}")) {
                missing.push(format!("spacing{name:?}"));
            }
        }
        for name in ControlSize::ALL {
            if !has(format!("control{name:?}")) {
                missing.push(format!("control{name:?}"));
            }
        }
        for name in Text::ALL {
            if !has(format!("text{name:?}")) {
                missing.push(format!("text{name:?}"));
            }
        }
        for name in Measure::ALL {
            if !has(format!("measure{name:?}")) {
                missing.push(format!("measure{name:?}"));
            }
        }
        assert!(missing.is_empty(), "the live Translation lacks: {missing:?}");
    assert_eq!(
        values["measureNumberBoxWidth"].as_u64(),
        Some(u64::from(
            DesignValues::metric(Measure::NumberBoxWidth).expect("core defines the number box width"),
        )),
    );
    }

    /// Every settings page: the items the window drew sit where the resolver puts their nodes.
    /// The nodes without an item are listed, not checked.
    fn the_settings_items_sit_where_the_resolver_puts_their_nodes() {
        let open = OpenWindow::open();
        let mut wrong = Vec::new();
        let mut unread = 0;
        let mut read = 0;
        let mut without = Vec::new();
        for section in sections() {
            open.show(*section);
            let Some(tree) = settings_tree(&open) else {
                without.push(format!("{section:?}"));
                continue;
            };
            let (live, window) = read_window(&open, &tree);
            for line in peer_violations::<QtProfile>(&tree, &live, &window) {
                if line.ends_with("no native peer") {
                    unread += 1;
                } else {
                    wrong.push(format!("{section:?}: {line}"));
                }
            }
            read += window.items.len();
            let unmapped: Vec<String> = tree
                .nodes()
                .filter(|node| !window.items.contains_key(&node.id))
                .map(|node| node.id.to_string().replace("preferences/window/content/", ""))
                .collect();
            eprintln!("peer_frames: {section:?} without an item: {unmapped:?}");
        }
        eprintln!("peer_frames: {read} items read, {unread} nodes without an item, pages with no tree: {without:?}");
        assert!(read > 0, "no item named its node: the readout reads nothing");
        assert!(wrong.is_empty(), "items off the resolver's frames:\n{}", wrong.join("\n"));
    }

    /// Every swept page the window draws keeps the layout invariants and the core's order, at
    /// the page's width and scheme, against the live `Translation.qml`. Pages the window draws
    /// with no tree are counted and printed.
    fn every_swept_page_keeps_the_layout_invariants() {
        let open = OpenWindow::builder().locale("en").open();
        let mut wrong = Vec::new();
        let mut without = Vec::new();
        let mut read = 0;
        let pages: Vec<_> = sweep::<QtProfile>(tessera_ui::Platform::Linux).collect();
        // One scheme pinned per pass: re-theming the whole application costs more than
        // checking a page, so a pin per page spends most of the deadline on it.
        for scheme in SWEPT_SCHEMES {
            let _scheme = PinnedScheme::new(scheme == ColorScheme::Dark);
            for page in pages.iter().filter(|page| page.scheme == scheme) {
                let width = page.viewport.size.width.to_string();
                assert!(open.root.set_text("preferences", "fixedWidth", &width));
                open.show(page.section);
                crate::support::settle();
                let at = format!("{:?} at {width} ({:?})", page.section, page.scheme);
                let Some(tree) = settings_tree(&open) else {
                    without.push(at);
                    continue;
                };
                let (live, window) = read_window(&open, &tree);
                read += window.items.len();
                for violation in layout_violations::<QtProfile>(&tree, &live, &window) {
                    wrong.push(format!("{at}: {:?}: {}", violation.invariant, violation.message));
                }
                for line in order_violations(&tree, &window) {
                    wrong.push(format!("{at}: {line}"));
                }
                dump_swept_page("kde", page, &tree, &window);
            }
        }
        eprintln!("peer_frames: {read} items read, pages with no tree: {without:?}");
        assert!(read > 0, "no item named its node: the readout reads nothing");
        assert!(wrong.is_empty(), "layout invariants broken:\n{}", wrong.join("\n"));
    }
}
