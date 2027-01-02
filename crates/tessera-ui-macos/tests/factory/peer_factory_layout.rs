// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit factory places the realized peers as the reference trees declare: captions, values,
//! priorities and layout hints of a node, the lines of a wrapping row and a floating centre anchor.
//!
#![doc = include_str!("harness.md")]
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("peer_factory_support_1.rs");
    include!("peer_factory_support_2.rs");

    /// A switch that no row titles carries its own caption beside it; the switch of a row
    /// leaves the caption to the title of its row, so the text is drawn once.
    fn a_switch_outside_a_row_draws_its_caption(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "about");
        let caption = Localizer::with_locale("en").text("ui-label-show-debug-info");
        let alone = page.child("alone");
        let row = page.child("row");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(alone.clone(), NodeKind::Switch)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                        .with_state(NodeState::Checked(true)),
                )
                .with_child(
                    TreeNode::new(row.clone(), NodeKind::ListRow)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                        .with_child(
                            TreeNode::new(row.child("control"), NodeKind::Switch).with_text(
                                TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO),
                            ),
                        ),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let texts_beside = |id: &NodeId| -> Vec<String> {
            let object = record(&realizer, id).object.expect("the switch has a view");
            let switch = object.downcast_ref::<NSView>().expect("a view");
            // SAFETY: reading the superview of a live view on the main thread.
            let holder = unsafe { switch.superview() }.expect("the switch is arranged");
            holder
                .subviews()
                .iter()
                .filter(|view| !view.isHidden())
                .filter_map(|view| {
                    view.downcast_ref::<NSTextField>()
                        .map(|label| label.stringValue().to_string())
                })
                .collect()
        };
        assert_eq!(
            texts_beside(&alone),
            vec![caption.clone()],
            "a switch outside a row draws its caption"
        );
        assert_eq!(
            texts_beside(&row.child("control")),
            vec![caption],
            "the title of the row is the only text beside the switch of a row"
        );
    }

    /// An Info node that carries a value draws the value; its own text names the fact (the
    /// accessible name), and a node without a value draws its own text (About: a fact the
    /// session did not report says so).
    fn an_info_node_with_a_value_draws_the_value(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "about");
        let row = |key: &'static str, value: Option<&str>| {
            let node = TreeNode::new(page.keyed("fact", key), NodeKind::Info)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_ABOUT_SESSION));
            match value {
                Some(value) => node.with_state(NodeState::Text(value.to_owned())),
                None => node,
            }
        };
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(row("reported", Some("wayland")))
                .with_child(row("blank", None)),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let shown = |realizer: &Realizer<AppKitFactory>, key: &'static str| {
            let object = record(realizer, &page.keyed("fact", key))
                .object
                .expect("the fact has a view");
            object
                .downcast_ref::<NSTextField>()
                .expect("a fact is a label")
                .stringValue()
                .to_string()
        };
        assert_eq!(
            shown(&realizer, "reported"),
            "wayland",
            "the value is not drawn"
        );
        assert_eq!(
            shown(&realizer, "blank"),
            Localizer::with_locale("en").text("ui-label-about-session"),
            "a node without a value draws its own text"
        );
        // The value stays after the tree is realized again.
        realize(&mut realizer, &tree, "en");
        assert_eq!(
            shown(&realizer, "reported"),
            "wayland",
            "the value was lost on the next pass"
        );
    }

    /// The priorities a text and a button title hold are measures the translation
    /// table names: the peer reads them there and keeps no number of its own.
    fn a_text_and_a_button_hold_the_priorities_the_table_names(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "about");
        let note = page.child("note");
        let button = page.child("button");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(note.clone(), NodeKind::Note)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                        .with_layout(LayoutSpec::description()),
                )
                .with_child(
                    TreeNode::new(button.clone(), NodeKind::Button)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO)),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let named = |name: Measure| AppKitTable.metric(name) as f32;
        let horizontal = objc2_app_kit::NSLayoutConstraintOrientation::Horizontal;
        let object = record(&realizer, &note)
            .object
            .expect("the note has a view");
        let text = object
            .downcast_ref::<NSTextField>()
            .expect("a note is a label");
        assert_eq!(
            text.contentCompressionResistancePriorityForOrientation(horizontal),
            named(Measure::RowTextCompressionResistance),
            "the text of a note resists as the table says"
        );
        assert!(
            text.constraints()
                .iter()
                .any(|c| c.priority() == objc2_app_kit::NSLayoutPriorityRequired - 1.0),
            "the least width of a text holds as a part that never gives way"
        );
        let chars = LayoutSpec::description()
            .wrap_at
            .expect("a description wraps at a count of characters");
        // A `ch` is the advance of the digit zero in the font of the text, as in CSS.
        let font = text.font().expect("a label has a font");
        // SAFETY: NSFontAttributeName takes an NSFont, retained for this measurement.
        let ch = unsafe {
            let attributes = objc2_foundation::NSDictionary::<NSString, AnyObject>::from_slices(
                &[objc2_app_kit::NSFontAttributeName],
                &[AsRef::<AnyObject>::as_ref(&*font)],
            );
            objc2_app_kit::NSStringDrawing::sizeWithAttributes(
                &*NSString::from_str("0"),
                Some(&attributes),
            )
            .width
        };
        let limit = (ch * f64::from(AppKitTable.metric(chars))).ceil();
        assert!(
            text.constraints().iter().any(|constraint| {
                constraint.constant() == limit
                    && constraint.relation() == objc2_app_kit::NSLayoutRelation::LessThanOrEqual
            }),
            "the description wraps at its declared width in ch"
        );
        assert!(
            !text.constraints().iter().any(|constraint| {
                constraint.relation() == objc2_app_kit::NSLayoutRelation::LessThanOrEqual
                    && constraint.constant() < limit
            }),
            "no narrower cap holds the description"
        );
        let object = record(&realizer, &button)
            .object
            .expect("the button has a view");
        let title = object.downcast_ref::<NSButton>().expect("a button");
        assert_eq!(
            title.contentCompressionResistancePriorityForOrientation(horizontal),
            named(Measure::ButtonCompressionResistance),
            "the title of a button resists as the table says"
        );
    }

    /// Every value below is one the core's defaults do not give, so a library that keeps its
    /// own constant instead of reading the node fails.
    fn the_peers_obey_the_layout_hints_their_nodes_declare(mtm: MainThreadMarker) {
        use objc2_app_kit::NSLayoutRelation;
        use tessera_ui::toolkit::names::{Color, Spacing, Tint};
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "hints");
        let node = |name: &'static str, kind: NodeKind, layout: LayoutSpec| {
            TreeNode::new(page.child(name), kind)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                .with_layout(layout)
        };
        let of = LayoutSpec::of;
        let group = LayoutSpec {
            title_inset: Some(Spacing::Section),
            ..of(NodeKind::Group)
        };
        let spaced = |kind| LayoutSpec {
            gap: Some(Spacing::Section),
            ..of(kind)
        };
        let number = NodeState::Number(tessera_ui::toolkit::component::NumberState {
            value: 5,
            low: 0,
            high: 10,
            step: 1,
            draft: None,
        });
        // A group under a page is framed and draws its title.
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let tree = Tree::new(
            TreeNode::new(content, NodeKind::Page).with_child(
                TreeNode::new(page.clone(), NodeKind::Group)
                    .with_layout(group)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                    .with_child(node("switch", NodeKind::Switch, spaced(NodeKind::Switch)))
                    .with_child(
                        node("number", NodeKind::Number, spaced(NodeKind::Number))
                            .with_state(number),
                    )
                    .with_child(
                        node(
                            "radio",
                            NodeKind::Radio,
                            LayoutSpec {
                                note_inset: Some(Measure::NavRowHeight),
                                ..of(NodeKind::Radio)
                            },
                        )
                        // The note the radio names takes its inset (the core's rule).
                        .with_described_by([page.child("note")]),
                    )
                    .with_child(node(
                        "note",
                        NodeKind::Note,
                        LayoutSpec {
                            min_width: Some(Measure::PopupMaxWidth),
                            ..of(NodeKind::Note)
                        },
                    ))
                    .with_child(
                        node(
                            "chip",
                            NodeKind::Chip,
                            LayoutSpec {
                                selected_fill: Some(Tint {
                                    color: Color::Danger,
                                    percent: 50,
                                }),
                                ..of(NodeKind::Chip)
                            },
                        )
                        .with_state(NodeState::Checked(true)),
                    ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = |name: &'static str| {
            record(&realizer, &page.child(name))
                .object
                .expect("the node has a view")
        };
        let line = |name: &'static str| {
            let object = object(name);
            let view = object.downcast_ref::<NSView>().expect("a view");
            // SAFETY: reading the superview of a view is always valid.
            unsafe { view.superview() }
                .and_then(|view| view.downcast::<NSStackView>().ok())
                .expect("the control sits in a line")
        };
        let section = f64::from(AppKitTable.spacing(Spacing::Section));
        assert_eq!(line("switch").spacing(), section, "the gap of a switch");
        assert_eq!(line("number").spacing(), section, "the gap of a number");

        // The box is the last part of the line, after the caption and the knob.
        let field = line("number")
            .arrangedSubviews()
            .iter()
            .filter_map(|view| view.downcast::<NSTextField>().ok())
            .last()
            .expect("the box of the number");
        assert!(
            field.constraints().iter().any(|c| {
                c.relation() == NSLayoutRelation::GreaterThanOrEqual
                    && c.constant() == f64::from(AppKitTable.metric(Measure::ValueWidth))
            }),
            "the box is a least width"
        );

        // The object of a note is its label; the stack around it holds the inset.
        let label_object = object("note");
        let label = label_object
            .downcast_ref::<NSTextField>()
            .expect("a note is a label");
        // SAFETY: reading the superview of a view is always valid.
        let note = unsafe { label.superview() }
            .and_then(|view| view.downcast::<NSStackView>().ok())
            .expect("the label sits in a titled stack");
        assert_eq!(
            note.edgeInsets().left,
            f64::from(AppKitTable.metric(Measure::NavRowHeight)),
            "the line under a radio stands in as the radio declares"
        );
        assert!(
            label.constraints().iter().any(|c| {
                c.relation() == NSLayoutRelation::GreaterThanOrEqual
                    && c.constant() == f64::from(AppKitTable.metric(Measure::PopupMaxWidth))
            }),
            "the least width of a text is the one the node declares"
        );

        let group = record(&realizer, &page)
            .object
            .expect("the group has a view");
        let group = group.downcast_ref::<NSStackView>().expect("a group stack");
        // The constraint of the title sits on the stack or on the label itself.
        let inset = group.constraints().iter().any(|c| c.constant() == section)
            || group
                .arrangedSubviews()
                .iter()
                .any(|view| view.constraints().iter().any(|c| c.constant() == section));
        let views: Vec<String> = group
            .arrangedSubviews()
            .iter()
            .map(|view| view.class().to_string())
            .collect();
        assert!(
            inset,
            "the title of a group stands in as the group declares: {views:?}"
        );

        let chip = object("chip");
        let chip = chip.downcast_ref::<NSButton>().expect("a chip is a button");
        let fill = chip
            .layer()
            .and_then(|layer| layer.backgroundColor())
            .expect("a chip is filled");
        let alpha = objc2_core_graphics::CGColor::alpha(Some(&fill));
        assert!((alpha - 0.5).abs() < 0.01, "the chip fill share is {alpha}");
    }

    /// A row the core wraps in the compact form (`Compact::Wrap`) keeps its parts on one line
    /// while they fit the room, and puts them one under the other once they do not.
    fn a_compact_wrapping_row_keeps_its_parts_on_lines(mtm: MainThreadMarker) {
        use objc2_core_foundation::{CGPoint, CGRect, CGSize};
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "wrap");
        let row = page.child("row");
        use objc2::MainThreadOnly as _;
        use tessera_ui::toolkit::layout::Compact;
        let wrapping = LayoutSpec {
            compact: Compact::Wrap,
            ..LayoutSpec::of(NodeKind::ListRow)
        };
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Page).with_child(
                TreeNode::new(row.clone(), NodeKind::ListRow)
                    .with_layout(wrapping)
                    .with_child(
                        TreeNode::new(row.child("a"), NodeKind::Button)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO)),
                    )
                    .with_child(
                        TreeNode::new(row.child("b"), NodeKind::Button)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO)),
                    ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realizer.set_compact(true);
        realize(&mut realizer, &tree, "en");
        let view_of = |id: &NodeId| {
            let object = record(&realizer, id).object.expect("a view");
            object.downcast_ref::<NSView>().expect("a view").retain()
        };
        let (outer, a, b) = (
            view_of(&row),
            view_of(&row.child("a")),
            view_of(&row.child("b")),
        );
        let at = |width: f64| {
            let host = NSView::initWithFrame(
                NSView::alloc(mtm),
                CGRect::new(CGPoint::ZERO, CGSize::new(width, 600.0)),
            );
            host.addSubview(&outer);
            let pin = outer.widthAnchor().constraintEqualToConstant(width);
            pin.setActive(true);
            outer.setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(width, 100.0)));
            host.layoutSubtreeIfNeeded();
            outer.layoutSubtreeIfNeeded();
            outer.setNeedsLayout(true);
            host.layoutSubtreeIfNeeded();
            outer.layoutSubtreeIfNeeded();
            pin.setActive(false);
            (a.frame().origin.y, b.frame().origin.y)
        };
        let (ya, yb) = at(900.0);
        assert!(
            (ya - yb).abs() < 1.0,
            "a wide room keeps the parts on one line: {ya} {yb}"
        );
        let (ya, yb) = at(40.0);
        assert!(
            (ya - yb).abs() >= 10.0,
            "a narrow room stacks the parts: {ya} {yb}"
        );
    }

    /// The line above a node stands apart from the content of the node by the space the node
    /// declares under it (`LayoutSpec::divider_pad`).
    fn a_line_above_a_group_keeps_the_declared_room_under_it(mtm: MainThreadMarker) {
        use objc2::MainThreadOnly as _;
        use objc2_core_foundation::{CGRect, CGSize};
        use tessera_ui::toolkit::names::Spacing;
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "line");
        let foot = page.child("foot");
        let button = |id: NodeId| {
            TreeNode::new(id, NodeKind::Button)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
        };
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Page)
                .with_child(button(page.child("above")))
                .with_child(
                    TreeNode::new(foot.clone(), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            divider: true,
                            divider_pad: Some(Spacing::FilterRow),
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_child(button(foot.child("button"))),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let view_of = |id: &NodeId| {
            let object = record(&realizer, id).object.expect("a view");
            object.downcast_ref::<NSView>().expect("a view").retain()
        };
        let (outer, group, button) = (
            view_of(&page),
            view_of(&foot),
            view_of(&foot.child("button")),
        );
        let frame = CGRect::new(CGPoint::ZERO, CGSize::new(600.0, 600.0));
        let host = NSView::initWithFrame(NSView::alloc(mtm), frame);
        host.addSubview(&outer);
        outer.setFrame(frame);
        host.layoutSubtreeIfNeeded();
        let line = group
            .subviews()
            .iter()
            .find_map(|view| view.downcast::<NSBox>().ok())
            .expect("the group carries the line");
        let below = button.convertRect_toView(button.bounds(), Some(&group));
        let line = line.frame();
        let room = if group.isFlipped() {
            below.origin.y - (line.origin.y + line.size.height)
        } else {
            line.origin.y - (below.origin.y + below.size.height)
        };
        let declared = f64::from(AppKitTable.spacing(Spacing::FilterRow));
        assert!(
            (room - declared).abs() <= 1.0,
            "the room under the line is {room}, declared {declared}"
        );
    }

    /// A node that declares an anchor floats over the window as that anchor says: a toast in
    /// the centre of the window sits in the centre of it, and not at its foot.
    fn a_node_that_declares_a_centre_anchor_floats_in_the_centre(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("page");
        let toast = page.child("toast");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group).with_child(
                TreeNode::new(toast.clone(), NodeKind::Toast)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                    .with_layout(LayoutSpec {
                        anchor: Some(tessera_ui::toolkit::layout::Anchor::Center),
                        ..LayoutSpec::of(NodeKind::Toast)
                    }),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");

        let host = NSView::new(mtm);
        host.setFrameSize(objc2_foundation::NSSize::new(400.0, 300.0));
        realizer.factory().float_over(&host);
        host.layoutSubtreeIfNeeded();

        let object = record(&realizer, &toast)
            .object
            .expect("the toast has a view");
        let view = object.downcast_ref::<NSView>().expect("a view");
        // SAFETY: reading the superview of a view is always valid.
        let above = unsafe { view.superview() }.expect("the toast floats over the window");
        assert!(
            std::ptr::eq(&*above, &*host),
            "the toast floats over the window that holds it"
        );
        let frame = view.frame();
        assert!(
            (frame.origin.x + frame.size.width / 2.0 - 200.0).abs() < 1.0,
            "the toast sits in the centre across: {frame:?}"
        );
        assert!(
            (frame.origin.y + frame.size.height / 2.0 - 150.0).abs() < 1.0,
            "the toast sits in the centre up: {frame:?}"
        );
    }

    /// A titled row with a description keeps its parts at the trailing edge after an update
    /// that changes only the drawn values (an accent change): the row is laid out as at its
    /// first build, its description column taking the slack.
    fn an_update_keeps_the_described_row_trailing(mtm: MainThreadMarker) {
        use objc2::MainThreadOnly as _;
        use objc2_app_kit::NSStackViewDistribution;
        use objc2_core_foundation::{CGRect, CGSize};
        let row = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "application")
            .child("row");
        let control = row.child("control");
        let tree = Tree::new(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                .with_child(
                    TreeNode::new(row.child("description"), NodeKind::Note)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_ABOUT_SESSION)),
                )
                .with_child(
                    TreeNode::new(control.clone(), NodeKind::Switch)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO)),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let view_of = |realizer: &Realizer<AppKitFactory>, id: &NodeId| {
            let object = record(realizer, id).object.expect("a view");
            object.downcast_ref::<NSView>().expect("a view").retain()
        };
        let outer = view_of(&realizer, &row);
        let stack = outer
            .downcast_ref::<NSStackView>()
            .expect("a titled row is a stack")
            .retain();
        let host = NSView::initWithFrame(
            NSView::alloc(mtm),
            CGRect::new(CGPoint::ZERO, CGSize::new(600.0, 200.0)),
        );
        host.addSubview(&outer);
        outer
            .widthAnchor()
            .constraintEqualToConstant(600.0)
            .setActive(true);
        outer.setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(600.0, 80.0)));
        let laid_out = |realizer: &Realizer<AppKitFactory>| {
            host.layoutSubtreeIfNeeded();
            outer.layoutSubtreeIfNeeded();
            let switch = view_of(realizer, &control);
            (
                stack.distribution(),
                switch.convertRect_toView(switch.bounds(), Some(&outer)),
            )
        };
        let built = laid_out(&realizer);
        assert_eq!(
            built.0,
            NSStackViewDistribution::Fill,
            "the description column takes the slack of the row"
        );

        // Only a drawn value changes: every node of the row is updated in place.
        let drawn = DrawnValues {
            banner_icon_gap: DrawnValues::DEFAULT.banner_icon_gap + 1,
            ..DrawnValues::DEFAULT
        };
        realizer
            .realize(
                &tree,
                &drawn,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("containers need no frame");
        let updated = laid_out(&realizer);
        assert_eq!(updated.0, built.0, "the row keeps its distribution");
        assert_eq!(
            updated.1, built.1,
            "the control stays at the trailing edge of the row"
        );
    }

    /// A child that asks for a third of a horizontal group gets it, and a child that fills gets the
    /// other two.
    fn horizontal_fraction_one_third_and_fill_split_one_to_two(mtm: MainThreadMarker) {
        use objc2_foundation::NSSize;
        use std::num::NonZeroU16;
        use tessera_ui::toolkit::layout::SizeRule;
        let parent_id = NodeId::root(Surface::Preferences).child("split");
        let sized = |name: &'static str, kind: NodeKind, size: SizeRule| {
            TreeNode::new(parent_id.child(name), kind).with_layout(LayoutSpec {
                size,
                ..LayoutSpec::of(kind)
            })
        };
        let third = SizeRule::Fraction(1, NonZeroU16::new(3).expect("three is not zero"));
        let tree = Tree::new(
            TreeNode::new(parent_id.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    gap: None,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(sized("gallery", NodeKind::List, third))
                .with_child(sized("detail", NodeKind::Group, SizeRule::Fill)),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");

        let host = NSView::new(mtm);
        let stack = realizer
            .factory()
            .view_of(&parent_id)
            .expect("the group has a view")
            .downcast::<NSStackView>()
            .expect("the group is a stack");
        host.addSubview(&stack);
        stack.setFrameSize(NSSize::new(900.0, 300.0));
        stack
            .widthAnchor()
            .constraintEqualToConstant(900.0)
            .setActive(true);
        stack
            .heightAnchor()
            .constraintEqualToConstant(300.0)
            .setActive(true);
        host.layoutSubtreeIfNeeded();

        let widths: Vec<f64> = stack
            .arrangedSubviews()
            .iter()
            .map(|view| view.frame().size.width)
            .collect();
        assert!(
            matches!(widths[..], [left, right]
                if (left - 300.0).abs() < 1.0 && (right - 600.0).abs() < 1.0),
            "one third and the rest of 900: {widths:?}"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let cases: [Case; 9] = [
            (
                "a_switch_outside_a_row_draws_its_caption",
                a_switch_outside_a_row_draws_its_caption,
            ),
            (
                "an_info_node_with_a_value_draws_the_value",
                an_info_node_with_a_value_draws_the_value,
            ),
            (
                "a_text_and_a_button_hold_the_priorities_the_table_names",
                a_text_and_a_button_hold_the_priorities_the_table_names,
            ),
            (
                "the_peers_obey_the_layout_hints_their_nodes_declare",
                the_peers_obey_the_layout_hints_their_nodes_declare,
            ),
            (
                "a_compact_wrapping_row_keeps_its_parts_on_lines",
                a_compact_wrapping_row_keeps_its_parts_on_lines,
            ),
            (
                "a_line_above_a_group_keeps_the_declared_room_under_it",
                a_line_above_a_group_keeps_the_declared_room_under_it,
            ),
            (
                "a_node_that_declares_a_centre_anchor_floats_in_the_centre",
                a_node_that_declares_a_centre_anchor_floats_in_the_centre,
            ),
            (
                "an_update_keeps_the_described_row_trailing",
                an_update_keeps_the_described_row_trailing,
            ),
            (
                "horizontal_fraction_one_third_and_fill_split_one_to_two",
                horizontal_fraction_one_third_and_fill_split_one_to_two,
            ),
        ];
        let failed = cases
            .into_iter()
            .filter(|(name, case)| !run_case(mtm, name, || case(mtm)))
            .count();
        assert_eq!(failed, 0, "{failed} case(s) failed");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
