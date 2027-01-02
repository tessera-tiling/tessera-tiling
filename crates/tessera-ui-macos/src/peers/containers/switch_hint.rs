// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare the solved Layouts row with the padding applied by the AppKit stacks.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::toolkit::component::TreeNode;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, container_hints, solve};
use tessera_ui::view_model::{PreferencesDraft, UiModel};

use super::{AppKitTable, stack_padding};
use crate::profile::AppKitProfile;

#[test]
fn layouts_monitor_hint_english() {
    check_edges("en");
}

#[test]
fn layouts_monitor_hint_german() {
    check_edges("de");
}

fn check_edges(language: &'static str) {
    let texts = Rc::new(Localizer::with_locale(language));
    let drawn = DrawnValues::for_design(Design::MacOs);
    let state = LayoutsPageState::<AppKitProfile>::new(
        NodeId::root(Surface::Preferences).child("content"),
        Rc::clone(&texts),
        Box::new(move || {
            let mut ui = UiModel::for_locale(language);
            ui.preferences.drawn = drawn;
            ui.preferences.outputs = vec!["DP-1".into(), "HDMI-1".into()];
            PreferencesDraft::from_model(ui)
        }),
    )
    .expect("Layouts page");
    let tree = state.tree();
    let row = tree
        .nodes()
        .find(|node| {
            node.children
                .iter()
                .any(|child| child.anchor.as_deref() == Some(ControlId::Arrangement.id()))
        })
        .expect("per-monitor switch row");
    let note = tree.get(&row.id.child("description")).expect("switch help");
    for (width, compact) in [(1120, false), (430, true)] {
        let frames = solve(
            tree,
            &AppKitTable,
            Viewport {
                size: Size {
                    width,
                    height: 4000,
                },
                compact,
            },
            Direction::Ltr,
            &drawn,
            |node, limit| {
                let length = node
                    .text
                    .as_ref()
                    .map_or(0, |text| text.resolve(&texts).chars().count() as u32);
                Size {
                    width: (length * 7).min(limit),
                    height: 18,
                }
            },
        );
        let x = |node: &TreeNode| {
            frames
                .iter()
                .find(|frame| frame.id == node.id)
                .expect("solved frame")
                .rect
                .x
        };
        let left = |node: &TreeNode| {
            stack_padding(
                &AppKitTable,
                node.kind,
                container_hints(node, compact, &drawn).pad,
                false,
            )
            .0
        };
        let title = f64::from(x(row) + left(row)) + AppKitTable.label_inset();
        let hint = f64::from(x(note) + left(note)) + AppKitTable.label_inset();
        assert_eq!(title, hint, "{language} at {width} pt");
    }
}
