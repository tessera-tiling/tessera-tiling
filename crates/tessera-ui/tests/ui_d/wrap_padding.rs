// SPDX-License-Identifier: GPL-3.0-or-later
//! Native line breaking and the solver leave the same room inside a wrapping group.

use std::collections::BTreeMap;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{
    Axis, CompactWrap, FlowCard, FlowCards, LayoutSpec, Size, TranslationTable, WindowSpec,
    child_hints, container_form, container_hints, flow_frames,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::{Design, Platform};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::{assert_eq, conformance::sweep};

struct Kinds;

impl Profile for Kinds {
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn groups(node: &TreeNode, found: &mut BTreeMap<String, TreeNode>) {
    if [false, true].into_iter().any(|compact| {
        let hint = container_hints(node, compact, &DrawnValues::for_design(Design::Windows));
        hint.wrap && hint.axis == Axis::Horizontal
    }) {
        found
            .entry(node.id.to_string())
            .or_insert_with(|| node.clone());
    }
    for child in &node.children {
        groups(child, found);
    }
}

#[rstest]
#[case::english("en")]
#[case::portuguese("pt-BR")]
#[case::spanish("es")]
#[case::french("fr")]
#[case::german("de")]
#[case::italian("it")]
#[case::russian("ru")]
#[case::chinese("zh-CN")]
#[case::japanese("ja")]
#[case::korean("ko")]
fn wrapping_catalogue_groups_leave_the_same_room_as_the_solver(#[case] locale: &str) {
    let table = Win32Translation;
    assert_eq!(table.spacing(Spacing::Tight), 4);
    let drawn = DrawnValues::for_design(Design::Windows);
    let localizer = Localizer::with_locale(locale);
    let mut catalogue = BTreeMap::new();
    for page in sweep::<Kinds>(Platform::Windows) {
        groups(page.tree.root(), &mut catalogue);
    }
    assert!(!catalogue.is_empty(), "the catalogue has wrapping groups");
    let mut faults = Vec::new();
    for node in catalogue.values() {
        let least = node.layout.min_width.map_or_else(
            || {
                node.children
                    .iter()
                    .map(|part| {
                        part.text.as_ref().map_or(1, |text| {
                            u32::try_from(text.resolve(&localizer).chars().count()).unwrap() * 7
                        })
                    })
                    .max()
                    .unwrap_or(1)
            },
            |name| table.metric(name),
        );
        for width in [430, least, 1120] {
            let compact = WindowSpec::PREFERENCES.is_compact(width);
            for pad in [None, Some(Spacing::Tight)] {
                let mut node = node.clone();
                node.layout.pad = pad;
                // The native caller has already taken the look's inset from its room.
                // Compare the named padding that both paths still have to apply.
                let hints = container_form(&node.layout, Look::Plain, compact, &drawn);
                if !hints.wrap || hints.axis != Axis::Horizontal {
                    continue;
                }
                let packing = CompactWrap::new(
                    compact,
                    child_hints(&node, compact, &table, &drawn).compact,
                    width,
                    drawn.page_padding_compact,
                    hints.resolved_gap(&table),
                    hints.pad_name,
                    &table,
                );
                let room = if compact
                    && node.layout.compact == tessera_ui::toolkit::layout::Compact::Wrap
                {
                    width.min(
                        WindowSpec::PREFERENCES.narrow_width() - 2 * drawn.page_padding_compact,
                    )
                } else {
                    width
                };
                // A leaf that measures the whole offered width exposes the solver's inner room.
                let frames = flow_frames(
                    FlowCards {
                        hint: hints,
                        cards: &[FlowCard {
                            kind: NodeKind::Info,
                            layout: LayoutSpec::of(NodeKind::Info),
                        }],
                        margin: 0,
                        grid: None,
                    },
                    &table,
                    &drawn,
                    room,
                    |_, limit| Size {
                        width: limit,
                        height: 20,
                    },
                );
                let expected = room.saturating_sub(if pad.is_some() { 8 } else { 0 });
                if packing.room() != expected || frames[0].width != expected {
                    faults.push(format!(
                        "{} {locale} at {width}, padding {pad:?}: native {}, solver {}, expected {expected}",
                        node.id,
                        packing.room(),
                        frames[0].width,
                    ));
                }
            }
        }
    }
    assert_eq!(faults, Vec::<String>::new());
}

fn mouse_header() -> TreeNode {
    for page in sweep::<Kinds>(Platform::Windows) {
        if page.section == tessera_ui::SectionId::Mouse
            && let Some(header) = page
                .tree
                .nodes()
                .find(|node| node.id.to_string().ends_with("/drag-modifier"))
        {
            return header.clone();
        }
    }
    panic!("the Mouse catalogue has a modifier header");
}

#[rstest]
#[case::none_before(429, None, 401, [150, 242], false)]
#[case::none_at(430, None, 402, [150, 242], true)]
#[case::none_after(431, None, 403, [150, 242], true)]
#[case::named_before(429, Some(Spacing::Tight), 393, [150, 234], false)]
#[case::named_at(430, Some(Spacing::Tight), 394, [150, 234], true)]
#[case::named_after(431, Some(Spacing::Tight), 395, [150, 234], true)]
fn the_mouse_caller_counts_each_inset_once_at_the_line_break(
    #[case] outer: u32,
    #[case] pad: Option<Spacing>,
    #[case] expected: u32,
    #[case] widths: [u32; 2],
    #[case] fits: bool,
    #[values("en", "pt-BR", "es", "fr", "de", "it", "ru", "zh-CN", "ja", "ko")] locale: &str,
) {
    use tessera_ui::toolkit::layout::{Compact, flow_lines, row_room};

    let table = Win32Translation;
    let mut drawn = DrawnValues::for_design(Design::Windows);
    drawn.card.padding_inline = 13;
    drawn.card.border_width = 1;
    let mut node = mouse_header();
    node.layout.pad = pad;
    assert_eq!(node.kind, NodeKind::ListRow);
    assert_eq!(node.layout.compact, Compact::Keep);
    let caller = row_room(&node, true, outer, &drawn);
    assert_eq!(caller.width, outer - 28);
    let hint = container_hints(&node, true, &drawn);
    let gap = hint.resolved_gap(&table);
    assert_eq!(gap, 10);
    let packing = CompactWrap::new(
        true,
        Compact::Keep,
        caller.width,
        drawn.page_padding_compact,
        gap,
        hint.pad_name,
        &table,
    );
    let words = node
        .children
        .last()
        .unwrap()
        .text
        .as_ref()
        .unwrap()
        .resolve(&Localizer::with_locale(locale));
    assert_eq!(packing.room(), expected, "{locale}: {words}");
    let lines = flow_lines(&widths, packing.room(), |_| packing.gap(), |_| false);
    let expected_lines = if fits {
        std::iter::once(0..2).collect()
    } else {
        vec![0..1, 1..2]
    };
    assert_eq!(lines, expected_lines, "{locale}: {words}");
}

#[rstest]
#[case::plain_flush(Look::Plain, false, 430)]
#[case::formed_flush(Look::FormRow, true, 402)]
fn a_flush_header_is_distinct_from_a_formed_row(
    #[case] look: Look,
    #[case] formed: bool,
    #[case] expected: u32,
) {
    let mut drawn = DrawnValues::for_design(Design::Windows);
    drawn.card.padding_inline = 13;
    drawn.card.border_width = 1;
    let mut row = mouse_header();
    row.look = look;
    row.layout.flush = true;
    let actual = tessera_ui::toolkit::layout::row_room(&row, true, 430, &drawn);
    assert_eq!(actual.width, expected);
    assert_eq!(actual.formed, formed);
}
