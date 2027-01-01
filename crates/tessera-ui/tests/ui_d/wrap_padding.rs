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
                    hints.gap,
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
                if packing.room() != frames[0].width {
                    faults.push(format!(
                        "{} {locale} at {width}, padding {pad:?}: native {}, solver {}",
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
