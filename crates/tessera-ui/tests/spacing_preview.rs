// SPDX-License-Identifier: GPL-3.0-or-later
//! The spacing picture of the Spacing page has a size the core declares: a width capped at
//! `cap_width` and a height of `width * aspect`. A library that realizes the picture can size it
//! from those two numbers alone, before its container has allocated any width, so the picture
//! never sits on the page with no height.

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::spacing;
use tessera_ui::toolkit::component::{NodeKind, PreviewSpacing, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Frame, Size, Viewport, WindowSpec, solve};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

use tessera_ui_test_support::test_support::TestTable as Table;

const LINE: u32 = 24;

/// The library's one fact: a leaf is as tall as a line, and a preview is as the node declares.
fn measure(node: &TreeNode, width: u32) -> Size {
    match &node.preview {
        Some(frame) => {
            let wide = frame.cap_width.map_or(width, |cap| width.min(cap as u32));
            Size {
                width: wide,
                height: (f64::from(wide) * frame.aspect).round() as u32,
            }
        }
        None => Size {
            width,
            height: LINE,
        },
    }
}

fn page() -> TreeNode {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let localizer = Localizer::with_locale("en");
    let page = PreferencesDraft::from_model(UiModel::for_locale("en"))
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == SectionId::Spacing)
        .expect("the Appearance section is offered");
    spacing::page::<Plain>(
        &content,
        &page,
        false,
        PreviewSpacing::default(),
        &DrawnValues::DEFAULT,
    )
    .expect("the page builds")
}

fn frames(width: u32, compact: bool) -> (TreeNode, Vec<Frame>) {
    let root = page();
    let tree = Tree::new(root.clone()).expect("the tree is well formed");
    let viewport = Viewport {
        size: Size {
            width,
            height: WindowSpec::PREFERENCES.height(),
        },
        compact,
    };
    let frames = solve(
        &tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );
    (root, frames)
}

fn picture_frame<'a>(root: &TreeNode, frames: &'a [Frame]) -> &'a Frame {
    let id = &root.children[0].id;
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .expect("the picture has a frame")
}

#[test]
fn the_spacing_picture_has_a_height_in_a_wide_window() {
    let (root, frames) = frames(WindowSpec::PREFERENCES.width(), false);
    let node = &root.children[0];
    let declared = node.preview.expect("the picture declares its frame");
    let cap = declared.cap_width.expect("the picture declares its width");
    let rect = picture_frame(&root, &frames).rect;

    assert!(rect.height > 0, "the picture has no height: {rect:?}");
    // The frame takes the width of the page; the picture itself stops at its cap.
    let drawn = f64::from(rect.width).min(cap);
    assert_eq!(
        rect.height,
        (drawn * declared.aspect).round() as u32,
        "the height is the drawn width times the declared aspect: {rect:?}"
    );
}

#[test]
fn the_spacing_picture_has_a_height_in_the_compact_form() {
    let (root, frames) = frames(WindowSpec::PREFERENCES.compact_width(), true);
    let rect = picture_frame(&root, &frames).rect;
    assert!(rect.height > 0, "the picture has no height: {rect:?}");
}
