// SPDX-License-Identifier: GPL-3.0-or-later
//! In a row that is too short for its words the title takes more lines: the control beside it,
//! its stepper and its unit stay whole.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session
//! with a window server; the windows are transparent and click-through.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSStepper,
        NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
    use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Compact, LayoutSpec, SizeRule};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_macos::profile::AppKitProfile;

    use crate::common::{finish, run_case, settle};

    fn content() -> NodeId {
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
    }

    /// Every shown view under `view`.
    fn shown(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        if !view.isHidden() {
            found.push(view.retain());
            for child in view.subviews() {
                shown(&child, found);
            }
        }
    }

    /// The words and controls of the rows `row` picks that have less room than they draw in,
    /// `page` realized `width` points wide.
    fn cut(
        mtm: MainThreadMarker,
        page: TreeNode,
        width: f64,
        compact: bool,
        localizer: &Rc<Localizer>,
        row: &dyn Fn(&NodeId) -> bool,
    ) -> Vec<String> {
        let mut wrapper = TreeNode::new(content(), NodeKind::Group);
        wrapper.children.push(page);
        let tree = Tree::new(wrapper).expect("the page nests under its content");
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        realizer.set_compact(compact);
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                localizer,
                Placement::Containers,
            )
            .expect("the containers of AppKit need no frame");
        let root = realizer
            .factory()
            .view_of(&content())
            .expect("the content has its view");
        // SAFETY: a plain titled window on the main thread, closed by the case.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(
                    NSPoint::new(-10_000.0, -10_000.0),
                    NSSize::new(width, 3_000.0),
                ),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the case keeps its own reference and closes the window.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let holder = NSView::new(mtm);
        window.setContentView(Some(&holder));
        holder.addSubview(&root);
        root.setTranslatesAutoresizingMaskIntoConstraints(false);
        for pin in [
            root.topAnchor()
                .constraintEqualToAnchor(&holder.topAnchor()),
            root.leadingAnchor()
                .constraintEqualToAnchor(&holder.leadingAnchor()),
            root.widthAnchor().constraintEqualToConstant(width),
        ] {
            pin.setActive(true);
        }
        settle(&window);
        let mut views = Vec::new();
        for node in tree.nodes().filter(|node| row(&node.id)) {
            let view = realizer
                .factory()
                .view_of(&node.id)
                .expect("the row has its view");
            shown(&view, &mut views);
        }
        assert!(!views.is_empty(), "the page declares the rows");
        let mut cut = Vec::new();
        for view in views {
            let (own, room) = (view.intrinsicContentSize(), view.bounds().size);
            let short = if let Some(text) = view.downcast_ref::<NSTextField>() {
                let one_line = text.maximumNumberOfLines() == 1 || text.isEditable();
                let needs = text.sizeThatFits(NSSize::new(room.width, f64::MAX));
                (one_line && own.width > room.width + 1.0) || needs.height > room.height + 1.0
            } else if view.downcast_ref::<NSButton>().is_some()
                || view.downcast_ref::<NSStepper>().is_some()
            {
                own.width > room.width + 1.0
            } else {
                false
            };
            if short {
                cut.push(format!(
                    "{} {:?} draws {own:?} in {room:?}",
                    view.class().name().to_string_lossy(),
                    view.downcast_ref::<NSTextField>()
                        .map(|text| text.stringValue().to_string()),
                ));
            }
        }
        window.close();
        cut
    }

    /// The numbers of the card of the layout shown, in German, as wide as the window at its
    /// normal size gives the page.
    fn a_number_keeps_its_stepper_and_its_unit(mtm: MainThreadMarker) {
        let localizer = Rc::new(Localizer::with_locale("de"));
        let state = LayoutsPageState::<AppKitProfile>::new(
            content(),
            Rc::clone(&localizer),
            Box::new(|| PreferencesDraft::from_model(UiModel::for_locale("de"))),
        )
        .expect("the Layouts page builds");
        let page = state.tree().root().clone();
        let cut = cut(mtm, page, 690.0, false, &localizer, &|id| {
            let id = id.to_string();
            id.contains("/main-area/")
                && (id.ends_with("row:session.main-pane-count")
                    || id.ends_with("row:layouts.resize-interval"))
        });
        assert!(cut.is_empty(), "{}", cut.join("\n"));
    }

    /// A row that keeps its line in a narrow window, its words in a column that fills.
    fn a_button_keeps_its_text(mtm: MainThreadMarker) {
        for (locale, title) in [
            ("de", "Letzte Agenten-Änderung zurücknehmen"),
            ("pt-BR", "Reverter última alteração do agente"),
        ] {
            let row = content().child("row");
            let copy = row.child("copy");
            let words = TreeNode::new(copy.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    gap: None,
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(copy.child("title"), NodeKind::Info)
                        .with_text(TextRef::verbatim(title)),
                );
            let button = TreeNode::new(row.child("undo"), NodeKind::Button).with_text(
                TextRef::new(tessera_i18n::ids::UI_PREFERENCES_MCP_UNDO_LAST_ACTION),
            );
            let node = TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_layout(LayoutSpec {
                    compact: Compact::Keep,
                    ..LayoutSpec::of(NodeKind::ListRow)
                })
                .with_child(words)
                .with_child(button);
            let localizer = Rc::new(Localizer::with_locale(locale));
            let cut = cut(mtm, node, 402.0, true, &localizer, &|id| *id == row);
            assert!(cut.is_empty(), "{locale}: {}", cut.join("\n"));
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let results = [
            run_case(mtm, "a_number_keeps_its_stepper_and_its_unit", || {
                a_number_keeps_its_stepper_and_its_unit(mtm);
            }),
            run_case(mtm, "a_button_keeps_its_text", || {
                a_button_keeps_its_text(mtm);
            }),
        ];
        finish(&results);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
