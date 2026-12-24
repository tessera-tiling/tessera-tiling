// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::layout::{SizeRule, Span};

#[test]
#[ignore = "live session: requires a GTK display and libadwaita"]
fn fill_segments_share_the_strip_when_selection_changes() {
    if !crate::test_env::require_profile(
        "fill_segments_share_the_strip_when_selection_changes",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let app = test_app("FillSegments");
        let words = Rc::new(Localizer::with_locale("en"));
        let factory = AdwFactory::new(adw, &app, Rc::clone(&words), Rc::new(|_| {}))
            .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let tabs = NodeId::root(Surface::Preferences).child("tabs");
        let labels = ["New", "Check", "Watch"];
        let tree = Tree::new(
            TreeNode::new(tabs.clone(), NodeKind::Group)
                .with_look(Look::Segmented)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    span: Span::Full,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(labels.map(|name| {
                    TreeNode::new(tabs.child(name), NodeKind::Chip)
                        .with_text(TextRef::verbatim(name))
                        .with_layout(LayoutSpec {
                            size: SizeRule::Fill,
                            ..LayoutSpec::of(NodeKind::Chip)
                        })
                })),
        )
        .expect("valid strip");
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &words,
                Placement::Containers,
            )
            .expect("strip realizes");
        let strip = realizer.factory().native(&tabs).expect("strip");
        let buttons = labels.map(|name| {
            realizer
                .factory()
                .native(&tabs.child(name))
                .and_downcast::<gtk4::ToggleButton>()
                .expect("toggle")
        });
        for active in &buttons {
            active.set_active(true);
            let width = strip.measure(gtk4::Orientation::Horizontal, -1).1 * 2;
            let height = strip.measure(gtk4::Orientation::Vertical, width).1;
            strip.allocate(width, height, -1, None);
            let widths = buttons.each_ref().map(|button| button.width());
            assert!(widths[0] > 0);
            assert!(
                widths.iter().all(|w| (w - widths[0]).abs() <= 1),
                "{widths:?}"
            );
        }
    });
}
