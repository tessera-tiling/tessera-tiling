// SPDX-License-Identifier: GPL-3.0-or-later
//! Every Preferences page, swept in each of its session states at both widths and in both
//! schemes, laid out by the resolver with each system's translation table, keeps the layout
//! invariants and the reading order.

use std::collections::HashMap;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Direction, Rect, Size, TranslationTable, Viewport, solve};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::{Design, Platform};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::{GnomeHig, XfceGreybird};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, layout_violations, order_violations, sweep,
};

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

/// The size a toolkit gives `node` in a room `limit` wide: the text it shows at 7 px per character
/// on 20 px lines, and for a control no less than the system's minimum target `least` square,
/// as every system sizes its native controls.
fn measure(node: &TreeNode, limit: u32, least: u32, localizer: &Localizer) -> Size {
    let limit = limit.max(1);
    let run = node
        .text
        .as_ref()
        .filter(|_| shows_text(node.kind))
        .map_or(0, |text| text.resolve(localizer).chars().count() as u32)
        * 7;
    // A toolkit ends text past the lines its node allows with an ellipsis.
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
    if control {
        Size {
            width: text.width.max(least),
            height: text.height.max(least),
        }
    } else {
        text
    }
}

/// Whether a node of `kind` draws its text; a picture or a swatch carries it for assistive
/// technologies only, and is as large as its system draws it.
fn shows_text(kind: NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Diagram | NodeKind::Preview | NodeKind::Color | NodeKind::AreaBoard
    )
}

/// A library that realizes every node at the frame the resolver gives it.
struct Resolved<'a> {
    rects: HashMap<NodeId, Rect>,
    viewport: Viewport,
    drawn: &'a DrawnValues,
    least: u32,
    localizer: Localizer,
}

impl PeerInventory for Resolved<'_> {
    type Role = NodeKind;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<NodeKind>> {
        Some(PeerFacts {
            role: NodeKind::Group,
            accessible_name: String::new(),
            rect: *self.rects.get(id)?,
            state: tessera_ui::toolkit::component::NodeState::None,
            selected: None,
            enabled: true,
        })
    }
    fn viewport(&self) -> Viewport {
        self.viewport
    }
    fn drawn(&self) -> &DrawnValues {
        self.drawn
    }
    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        measure(node, width, self.least, &self.localizer)
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

fn resolved<'a>(
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    drawn: &'a DrawnValues,
) -> Resolved<'a> {
    let localizer = Localizer::with_locale("en");
    let least = table.metric(Measure::MinTarget);
    let rects = solve(
        tree,
        table,
        viewport,
        Direction::Ltr,
        drawn,
        |node, width| measure(node, width, least, &localizer),
    )
    .into_iter()
    .map(|frame| (frame.id, frame.rect))
    .collect();
    Resolved {
        rects,
        viewport,
        drawn,
        least,
        localizer,
    }
}

/// Every layout invariant and reading-order violation of `tree` solved in `viewport`, each
/// prefixed with `place`.
fn judged(
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    drawn: &DrawnValues,
    place: &str,
) -> Vec<String> {
    let inventory = resolved(tree, table, viewport, drawn);
    layout_violations::<Kinds>(tree, table, &inventory)
        .into_iter()
        .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
        .chain(order_violations(tree, &inventory))
        .map(|violation| format!("{place}: {violation}"))
        .collect()
}

fn violations(table: &impl TranslationTable, drawn: &DrawnValues) -> Vec<String> {
    [Platform::Linux, Platform::MacOs, Platform::Windows]
        .into_iter()
        .flat_map(|platform| sweep::<Kinds>(platform).map(move |page| (platform, page)))
        .flat_map(|(platform, page)| {
            let place = format!(
                "{platform:?} {:?} {:?} at {} ({:?})",
                page.section, page.state, page.viewport.size.width, page.scheme
            );
            judged(&page.tree, table, page.viewport, drawn, &place)
        })
        .collect()
}

#[rstest]
#[case::gnome_hig(|| violations(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| violations(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| violations(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::appkit(|| violations(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| violations(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| violations(&IcedTable, &DrawnValues::DEFAULT))]
fn every_swept_page_keeps_the_layout_invariants(#[case] swept: fn() -> Vec<String>) {
    assert_eq!(swept(), Vec::<String>::new());
}

/// The headings of `node` and the content between them, in reading order: a node with a heading
/// names its level and id, a leaf without one is content.
fn reading(node: &TreeNode, out: &mut Vec<Option<(u8, NodeId)>>) {
    use tessera_ui::toolkit::component::HeadingLevel;
    if let Some(level) = node.heading {
        let rank = match level {
            HeadingLevel::One => 1,
            HeadingLevel::Two => 2,
            HeadingLevel::Three => 3,
        };
        out.push(Some((rank, node.id.clone())));
    } else if node.children.is_empty() {
        out.push(None);
    }
    for child in &node.children {
        reading(child, out);
    }
}

/// A heading heads content: no heading stands directly over another of its own level or a
/// higher one, with nothing of its own between them.
#[test]
fn no_heading_stands_directly_over_a_heading_of_its_rank() {
    let stacked: Vec<String> = [Platform::Linux, Platform::MacOs, Platform::Windows]
        .into_iter()
        .flat_map(|platform| sweep::<Kinds>(platform).map(move |page| (platform, page)))
        .flat_map(|(platform, page)| {
            let mut order = Vec::new();
            reading(page.tree.root(), &mut order);
            order
                .windows(2)
                .filter_map(|pair| match pair {
                    [Some((above, first)), Some((below, second))] if below <= above => Some(
                        format!("{platform:?} {:?}: {first} over {second}", page.section),
                    ),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(stacked, Vec::<String>::new());
}
