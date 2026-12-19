// SPDX-License-Identifier: GPL-3.0-or-later
//! The header of a fold obeys the node: the pads, the gaps, the side the note sits on and the
//! one that gives way are the node's `layout.header`, whatever the standard header says.
//!
//! `harness = false`: the views only exist on the process main thread. No window is shown.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSButton, NSTextAlignment, NSTextField,
        NSView,
    };
    use objc2_foundation::NSRect;
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{
        Align, FoldHeader, GiveWay, LayoutSpec, TranslationTable, Weight,
    };
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::{Design, UnsupportedOpener};
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_tables::macos::AppKitTable;

    /// A header that differs from the standard one in every field.
    const OWN: FoldHeader = FoldHeader {
        pad_inline: Spacing::Section,
        pad_block: Spacing::Section,
        summary_gap: Spacing::Head,
        arrow_gap: Spacing::Banner,
        summary_align: Align::Start,
        title: GiveWay::Early,
        summary: GiveWay::Late,
        name_weight: Weight::Bold,
    };

    const TITLE: &str = "A title of some length";
    const NOTE: &str = "A note of rather more length than the title";

    struct Header {
        view: Retained<NSView>,
        name: Retained<NSTextField>,
        summary: Retained<NSTextField>,
        arrow: Retained<NSButton>,
    }

    /// Realizes a fold with `header` in a view of `width` points and reads its header.
    fn header_of(mtm: MainThreadMarker, header: FoldHeader, width: f64) -> Header {
        let root = NodeId::root(Surface::Preferences);
        let fold_id = root.child("fold");
        let fold = TreeNode::new(fold_id.clone(), NodeKind::Fold)
            .with_layout(LayoutSpec {
                header: Some(header),
                ..LayoutSpec::of(NodeKind::Fold)
            })
            .with_text(TextRef::verbatim(TITLE))
            .with_summary(TextRef::verbatim(NOTE));
        let tree = Tree::new(TreeNode::new(root.clone(), NodeKind::Group).with_child(fold))
            .expect("one fold under the root");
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
        let view = realizer
            .factory()
            .view_of(&fold_id)
            .expect("the fold has a peer");
        // Keep the realizer alive with the view: its peers own the targets of the arrow.
        std::mem::forget(realizer);
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        view.widthAnchor()
            .constraintEqualToConstant(width)
            .setActive(true);
        view.layoutSubtreeIfNeeded();
        let mut fields = Vec::new();
        let mut buttons = Vec::new();
        collect(&view, &mut fields, &mut buttons);
        let find = |text: &str| {
            fields
                .iter()
                .find(|field| field.stringValue().to_string() == text)
                .unwrap_or_else(|| panic!("a label shows {text}"))
                .retain()
        };
        Header {
            name: find(TITLE),
            summary: find(NOTE),
            arrow: buttons.pop().expect("the fold has its arrow"),
            view,
        }
    }

    fn collect(
        view: &NSView,
        fields: &mut Vec<Retained<NSTextField>>,
        buttons: &mut Vec<Retained<NSButton>>,
    ) {
        crate::common::walk(view, &mut |view| {
            if let Some(field) = view.downcast_ref::<NSTextField>() {
                fields.push(field.retain());
            }
            if let Some(button) = view.downcast_ref::<NSButton>() {
                buttons.push(button.retain());
            }
        });
    }

    /// The frame constraints place: the alignment rect, without the inset a label draws in.
    fn aligned(view: &NSView) -> NSRect {
        view.alignmentRectForFrame(view.frame())
    }

    fn pad(name: Spacing) -> f64 {
        f64::from(AppKitTable.spacing(name))
    }

    fn close(left: f64, right: f64, what: &str) {
        assert!((left - right).abs() < 0.5, "{what}: {left} against {right}");
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        // The pads and gaps of the node, none of the standard header's.
        let wide = header_of(mtm, OWN, 900.0);
        // SAFETY: reading the superview of a live view on the main thread is valid.
        let header = unsafe { wide.name.superview() }.expect("the title sits in the header");
        close(
            aligned(&wide.name).origin.x,
            pad(Spacing::Section),
            "the title starts after the inline pad of the node",
        );
        close(
            header.frame().size.width - aligned(&wide.arrow).max().x,
            pad(Spacing::Section),
            "the arrow ends before the inline pad of the node",
        );
        close(
            aligned(&wide.arrow).origin.x - aligned(&wide.summary).max().x,
            pad(Spacing::Banner),
            "the note ends the arrow gap of the node before the arrow",
        );
        assert!(
            header.frame().size.height
                >= 2.0 * pad(Spacing::Section) + aligned(&wide.name).size.height,
            "the title keeps the block pad of the node above and below it"
        );

        // The weight of the title is the node's: a bold header draws another face than the
        // standard, which is medium.
        let standard = header_of(mtm, FoldHeader::STANDARD, 900.0);
        let face = |header: &Header| {
            header
                .name
                .font()
                .expect("the title has a font")
                .fontName()
                .to_string()
        };
        assert_ne!(
            face(&wide),
            face(&standard),
            "the title takes the weight its node declares"
        );
        let _ = &standard.view;
        assert_eq!(
            wide.summary.alignment(),
            NSTextAlignment::Left,
            "a note aligned at the start reads from the left in a left-to-right language"
        );

        // The node says the title gives way: the note keeps its words, and the gap holds.
        let narrow = header_of(mtm, OWN, 400.0);
        let (name, summary) = (&narrow.name, &narrow.summary);
        let (name_room, summary_room) = (name.frame().size.width, summary.frame().size.width);
        assert!(
            summary_room >= summary.intrinsicContentSize().width - 0.5,
            "the note keeps its words when the node squeezes the title: {summary_room}, {}",
            summary.intrinsicContentSize().width
        );
        assert!(
            name_room < name.intrinsicContentSize().width - 0.5,
            "the title gives way when the node squeezes it: {name_room}, {}",
            name.intrinsicContentSize().width
        );
        close(
            aligned(summary).origin.x - aligned(name).max().x,
            pad(Spacing::Head),
            "the title and the note keep the summary gap of the node",
        );

        // The same header with the note squeezed and aligned at the end.
        let flipped = header_of(
            mtm,
            FoldHeader {
                title: GiveWay::Late,
                summary: GiveWay::Early,
                summary_align: Align::End,
                ..OWN
            },
            400.0,
        );
        assert!(
            flipped.name.frame().size.width >= flipped.name.intrinsicContentSize().width - 0.5,
            "the title keeps its words when the node squeezes the note: {} of {}, note {} of {}",
            flipped.name.frame().size.width,
            flipped.name.intrinsicContentSize().width,
            flipped.summary.frame().size.width,
            flipped.summary.intrinsicContentSize().width
        );
        assert!(
            flipped.summary.frame().size.width < flipped.summary.intrinsicContentSize().width - 0.5,
            "the note gives way when the node squeezes it"
        );
        assert_eq!(flipped.summary.alignment(), NSTextAlignment::Right);
        let _ = (&wide.view, &narrow.view, &flipped.view);
        println!("test fold_header_from_core ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
