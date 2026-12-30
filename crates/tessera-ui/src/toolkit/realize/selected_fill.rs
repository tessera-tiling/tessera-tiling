// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preview::artwork::SymbolPictureContext;
use crate::toolkit::{
    component::{NodeState, Symbol},
    id::Surface,
    layout::ShellFrame,
    names::{Color, ColorScheme, ControlSize, DefaultThemePalette, Measure, Spacing, Text, Tint},
};

struct Table;
impl TranslationTable for Table {
    fn spacing(&self, _: Spacing) -> u32 {
        0
    }
    fn control_size(&self, _: ControlSize) -> u32 {
        0
    }
    fn text(&self, _: Text) -> u32 {
        0
    }
    fn metric(&self, _: Measure) -> u32 {
        16
    }
    fn rule_row_step(&self) -> u32 {
        0
    }
    fn one_control(&self, _: super::super::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        false
    }
    fn shell_frame(&self, _: ShellFrame) -> u32 {
        0
    }
}

#[test]
fn selected_fill_controls_background_and_contrasting_ink() {
    for kind in [NodeKind::Card, NodeKind::Chip, NodeKind::NavItem] {
        for percent in [35u8, 100] {
            let root = NodeId::root(Surface::Preferences);
            let id = root.child("selected");
            let node = TreeNode::new(id.clone(), kind)
                .with_symbol(Symbol::Copy)
                .with_state(NodeState::Checked(true))
                .with_layout(LayoutSpec {
                    selected_fill: Some(Tint {
                        color: Color::Danger,
                        percent,
                    }),
                    ..LayoutSpec::of(kind)
                });
            let tree = Tree::new(TreeNode::new(root, NodeKind::Window).with_child(node)).unwrap();
            let nodes = resolve(
                &tree,
                &Rc::new(DrawnValues::DEFAULT),
                &Localizer::with_locale("en"),
                Placement::Containers,
                false,
                &[],
            )
            .unwrap();
            let resolved = nodes.iter().find(|node| node.id == id).unwrap();
            let context = SymbolPictureContext::of(
                resolved,
                &DefaultThemePalette,
                ColorScheme::Light,
                false,
                crate::Design::Gnome,
                false,
                1.0,
                &Table,
            );
            let base = if kind == NodeKind::Card {
                Color::Card
            } else {
                Color::WindowBackground
            }
            .srgb(false);
            let fill = Color::Danger.srgb(false);
            let background = std::array::from_fn(|i| {
                ((u32::from(fill[i]) * u32::from(percent)
                    + u32::from(base[i]) * (100 - u32::from(percent))
                    + 50)
                    / 100) as u8
            });
            assert_eq!(
                [
                    context.background.0,
                    context.background.1,
                    context.background.2
                ],
                background,
                "{kind:?}"
            );
            let foreground = context.artwork.foreground;
            assert!(
                crate::wcag::contrast_ratio(
                    [foreground.0, foreground.1, foreground.2].map(f64::from),
                    background.map(f64::from)
                ) >= 4.5,
                "{kind:?}"
            );
        }
    }
}
