// SPDX-License-Identifier: GPL-3.0-or-later
//! Every Preferences page, swept at both widths and in both schemes, drawn through the iced
//! factory, leaves frames in the mirror that keep the layout invariants and the reading order.

use tessera_i18n::Localizer;
use tessera_ui::Platform;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::Position;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{self, Direction, Size, TranslationTable, Viewport};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_iced::{IcedFactory, MirrorStore};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, SweptPage, assert_patched_equals_fresh, layout_violations,
    order_violations, sweep, transitions,
};

/// iced draws one widget per node kind, so a peer's role is its kind.
struct Kinds;

impl Profile for Kinds {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// The size iced gives `node` in a room `limit` wide: the text it shows at 7 px per character
/// on 20 px lines, and for a control no less than the minimum target of [`IcedTable`] square.
fn measure(node: &TreeNode, limit: u32) -> Size {
    thread_local! {
        static ENGLISH: Localizer = Localizer::with_locale("en");
    }
    let limit = limit.max(1);
    let shows_text = !matches!(
        node.kind,
        NodeKind::Diagram | NodeKind::Preview | NodeKind::Color | NodeKind::AreaBoard
    );
    let run = node.text.as_ref().filter(|_| shows_text).map_or(0, |text| {
        ENGLISH.with(|english| text.resolve(english).chars().count() as u32)
    }) * 7;
    // iced ends text past the lines its node allows with an ellipsis.
    let lines = node
        .layout
        .lines
        .map_or(u32::MAX, |lines| u32::from(lines.get()));
    let text = Size {
        width: run.min(limit),
        height: 20 * run.div_ceil(limit).clamp(1, lines),
    };
    let control = matches!(
        node.kind,
        NodeKind::NavItem
            | NodeKind::Search
            | NodeKind::Chip
            | NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::MenuButton
            | NodeKind::ShortcutRecorder
            | NodeKind::Choice
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Number
            | NodeKind::Switch
            | NodeKind::Radio
            | NodeKind::Color
            | NodeKind::Link
    );
    let least = IcedTable.metric(Measure::MinTarget);
    if control {
        Size {
            width: text.width.max(least),
            height: text.height.max(least),
        }
    } else {
        text
    }
}

/// The peers iced holds after a draw: every node the mirror stores, at the frame it holds.
struct Mirror<'a, S = &'a MirrorStore> {
    store: S,
    viewport: Viewport,
    drawn: &'a DrawnValues,
}

impl<S: std::borrow::Borrow<MirrorStore>> PeerInventory for Mirror<'_, S> {
    type Role = NodeKind;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<NodeKind>> {
        let node = self.store.borrow().get(id)?;
        let Position::Frame(rect) = node.position else {
            return None;
        };
        Some(PeerFacts {
            role: node.kind,
            accessible_name: node.accessible_name.unwrap_or_default(),
            rect,
            state: node.state,
            selected: node.selected,
            enabled: node.enabled,
        })
    }
    fn viewport(&self) -> Viewport {
        self.viewport
    }
    fn drawn(&self) -> &DrawnValues {
        self.drawn
    }
    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        measure(node, width)
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

#[test]
fn every_swept_page_keeps_the_layout_invariants() {
    let localizer = Localizer::with_locale("en");
    let drawn = DrawnValues::DEFAULT;
    let mut violations = Vec::new();
    let pages = [Platform::Linux, Platform::MacOs, Platform::Windows]
        .into_iter()
        .flat_map(|platform| sweep::<Kinds>(platform).map(move |page| (platform, page)));
    for (platform, page) in pages {
        let store = MirrorStore::new();
        let mut realizer = Realizer::new(IcedFactory::new(store.clone()));
        realizer.set_compact(page.viewport.compact);
        let frames = layout::solve(
            &page.tree,
            &IcedTable,
            page.viewport,
            Direction::Ltr,
            &drawn,
            measure,
        );
        realizer
            .realize(&page.tree, &drawn, &localizer, Placement::Frames(&frames))
            .expect("a swept page draws");
        let inventory = Mirror {
            store: &store,
            viewport: page.viewport,
            drawn: &drawn,
        };
        let place = format!(
            "{platform:?} {:?} {:?} at {} ({:?})",
            page.section, page.state, page.viewport.size.width, page.scheme
        );
        violations.extend(
            layout_violations::<Kinds>(&page.tree, &IcedTable, &inventory)
                .into_iter()
                .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
                .chain(tessera_ui_test_support::conformance::drawn_violations(
                    &page.tree, &IcedTable, &inventory,
                ))
                .chain(order_violations(&page.tree, &inventory))
                .map(|violation| format!("{place}: {violation}")),
        );
    }
    assert_eq!(violations, Vec::<String>::new());
}

#[test]
fn a_page_patched_through_each_transition_draws_what_a_fresh_one_draws() {
    let localizer = Localizer::with_locale("en");
    let drawn = DrawnValues::DEFAULT;
    assert_patched_equals_fresh(&transitions::<Kinds>(), |pages: &[&SweptPage]| {
        let store = MirrorStore::new();
        let mut realizer = Realizer::new(IcedFactory::new(store.clone()));
        let mut viewport = None;
        for page in pages {
            realizer.set_compact(page.viewport.compact);
            let frames = layout::solve(
                &page.tree,
                &IcedTable,
                page.viewport,
                Direction::Ltr,
                &drawn,
                measure,
            );
            realizer
                .realize(&page.tree, &drawn, &localizer, Placement::Frames(&frames))
                .expect("a swept page draws");
            viewport = Some(page.viewport);
        }
        Mirror {
            store,
            viewport: viewport.expect("one page at least"),
            drawn: &drawn,
        }
    });
}
