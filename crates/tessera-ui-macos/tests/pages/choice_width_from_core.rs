// SPDX-License-Identifier: GPL-3.0-or-later
//! The width of a choice pop-up is the node's: the widest option holds it open, up to the
//! widest `layout.size` allows, and a longer title is cut at the tail with its whole text in
//! the tooltip.
//!
//! `harness = false`: the views only exist on the process main thread. No window is shown.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSPopUpButton};
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{ChoiceOption, NodeKind, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{LayoutSpec, SizeRule, TranslationTable};
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::{Design, UnsupportedOpener};
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_tables::macos::AppKitTable;

    const LONG: &str = "an-option-so-long-that-no-pop-up-could-show-it-whole-in-any-row-of-a-page-\
        however-wide-the-window-is-and-then-some-more-words-to-be-sure-of-it-ok";

    /// A pop-up over `options` whose node says `size`, with its width as laid out alone.
    fn popup_of(
        mtm: MainThreadMarker,
        size: SizeRule,
        options: &[&str],
    ) -> (Retained<NSPopUpButton>, f64) {
        let root = NodeId::root(Surface::Preferences);
        let row_id = root.child("row");
        let id = row_id.child("choice");
        let choice = TreeNode::new(id.clone(), NodeKind::Choice)
            .with_layout(LayoutSpec {
                size,
                ..LayoutSpec::of(NodeKind::Choice)
            })
            .with_options(
                options.iter().map(|text| ChoiceOption {
                    key: (*text).to_owned(),
                    text: tessera_ui_test_support::adapters::unchecked_text(*text),
                    accessible_name: None,
                }),
                Some(0),
            );
        // A choice sits in a row: its `size` is the width the row lets it take.
        let row = TreeNode::new(row_id, NodeKind::ListRow).with_child(choice);
        let tree = Tree::new(TreeNode::new(root, NodeKind::Group).with_child(row))
            .expect("one row under the root");
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::MacOs),
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("containers need no frame");
        let popup = realizer
            .factory()
            .view_of(&id)
            .and_then(|view| view.downcast::<NSPopUpButton>().ok())
            .expect("a choice is a pop-up");
        // The peers own the target of the pop-up: keep them while it is read.
        std::mem::forget(realizer);
        popup.layoutSubtreeIfNeeded();
        let width = popup.fittingSize().width;
        (popup, width)
    }

    fn cap(measure: Measure) -> f64 {
        f64::from(AppKitTable.metric(measure))
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        for measure in [Measure::SidebarWidth, Measure::PopupMaxWidth] {
            let (popup, width) = popup_of(mtm, SizeRule::AtMost(measure), &[LONG, "short"]);
            assert!(
                width <= cap(measure) + 0.5 && width >= cap(measure) - 8.0,
                "a title longer than the cap holds the pop-up at the cap of the node ({measure:?}): {width}"
            );
            assert!(
                popup.toolTip().is_some_and(|tip| tip.to_string() == LONG),
                "the cut title is whole in the tooltip"
            );
        }

        // The widest option holds the width whichever one is chosen, under the cap.
        let (popup, width) = popup_of(
            mtm,
            SizeRule::AtMost(Measure::PopupMaxWidth),
            &["a", "a-wider-option-of-the-list"],
        );
        popup.selectItemAtIndex(0);
        popup.layoutSubtreeIfNeeded();
        assert!(
            popup.fittingSize().width >= width - 0.5 && width < cap(Measure::PopupMaxWidth),
            "the pop-up keeps the width of its widest option: {width}"
        );
        println!("test choice_width_from_core ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
