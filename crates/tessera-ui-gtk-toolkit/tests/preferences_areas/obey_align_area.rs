// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK library obeys the core where it declares where a text sits on its line: the label of
//! a HUD line takes the alignment of its node, and the library keeps none of its own.
//!
//! Run with:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test obey_align_area`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, LayoutSpec};
use tessera_ui::toolkit::names::DrawnText;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

/// The `xalign` of the label the library makes for a HUD line whose node declares `align`, in
/// both forms.
fn xalign_of_hud_line(name: &str, align: Align) -> f32 {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.test.obey_align_area.{name}"));
    let id = NodeId::root(Surface::Hud).child("line");
    let mut line = TreeNode::new(id.clone(), NodeKind::Info)
        .with_text(TextRef::verbatim("A line of the card"))
        .with_layout(LayoutSpec {
            text_align: align,
            text_align_compact: align,
            ..LayoutSpec::of(NodeKind::Info)
        });
    line.drawn_text = Some(DrawnText::HudTitle);
    let tree = Tree::new(line).expect("a one-node tree");
    let mut realizer = Realizer::new(GtkFactory::new(
        &app,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| {}),
    ));
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the HUD line realizes");
    realizer
        .factory()
        .native(&id)
        .and_downcast::<gtk4::Label>()
        .expect("a HUD line is a label")
        .xalign()
}

/// A GTK label mirrors its `xalign` in a right-to-left locale, so the reading-direction
/// relative `Start` and `End` of the core map to 0.0 and 1.0 and nothing more.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_hud_line_sits_where_its_node_declares() {
    gtk4::test_synced(|| {
        assert_eq!(xalign_of_hud_line("start", Align::Start), 0.0);
        assert_eq!(xalign_of_hud_line("center", Align::Center), 0.5);
        assert_eq!(xalign_of_hud_line("end", Align::End), 1.0);
    });
}
