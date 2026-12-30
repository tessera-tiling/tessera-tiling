// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit factory realizes the shell of the preferences window: the sidebar and header hints,
//! the icon of a contributed section, the knob of a full-span number, a wrapping row turning by
//! its width, and the parts of a titled row trailing it.
//!
#![doc = include_str!("harness.md")]
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("peer_factory_support_1.rs");
    include!("peer_factory_support_2.rs");

    fn the_shell_window_obeys_the_sidebar_and_header_hints_it_declares(mtm: MainThreadMarker) {
        let window = shell_window_id();
        let tree = Tree::new(TreeNode::new(window.clone(), NodeKind::Window).with_layout(
            LayoutSpec {
                sidebar_width: Some(Measure::PopupMaxWidth),
                header_gap: Some(Measure::FooterHeight),
                ..LayoutSpec::of(NodeKind::Window)
            },
        ))
        .expect("one node");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &window).object.expect("a window");
        let window = object.downcast_ref::<NSWindow>().expect("an NSWindow");
        let split = window
            .contentViewController()
            .and_then(|controller| controller.downcast::<NSSplitViewController>().ok())
            .expect("the window is a split view");
        assert_eq!(
            split.splitViewItems().objectAtIndex(0).minimumThickness(),
            f64::from(AppKitTable.metric(Measure::PopupMaxWidth)),
            "the width of the sidebar"
        );
        let gap = f64::from(AppKitTable.metric(Measure::FooterHeight));
        assert!(
            window
                .contentView()
                .expect("a content view")
                .constraints()
                .iter()
                .any(|c| c.constant() == gap),
            "the gap under the header"
        );
    }

    /// A number the core gives the whole cross extent puts its knob under its title and box;
    /// any other number keeps the knob on the line of its title.
    fn a_full_span_number_puts_its_knob_under_its_title(mtm: MainThreadMarker) {
        use tessera_ui::toolkit::component::NumberState;
        use tessera_ui::toolkit::layout::Span;
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let number = |key: &str, span: Span| {
            TreeNode::new(content.keyed("row", key), NodeKind::Number)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                .with_layout(LayoutSpec {
                    span,
                    ..LayoutSpec::of(NodeKind::Number)
                })
                .with_state(NodeState::Number(NumberState {
                    value: 5,
                    low: 0,
                    high: 10,
                    step: 1,
                    draft: None,
                }))
        };
        let (wide, line) = (number("wide", Span::Full), number("line", Span::Content));
        let (wide_id, line_id) = (wide.id.clone(), line.id.clone());
        let tree = Tree::new(
            TreeNode::new(content.clone(), NodeKind::Page)
                .with_child(wide)
                .with_child(line),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let axis = |id: &NodeId| {
            let slider = record(&realizer, id)
                .object
                .and_then(|object| object.downcast::<NSSlider>().ok())
                .expect("the number has a knob");
            // SAFETY: reading the superview of a live view on the main thread is valid.
            unsafe { slider.superview() }
                .and_then(|view| view.downcast::<NSStackView>().ok())
                .expect("the knob stands in a stack")
                .orientation()
        };
        assert_eq!(axis(&wide_id), NSUserInterfaceLayoutOrientation::Vertical);
        assert_eq!(axis(&line_id), NSUserInterfaceLayoutOrientation::Horizontal);
    }

    /// A titled row that wraps goes vertical when its room is under the width the core gives
    /// (`stack_width`: the number's side-by-side width) and back to one line when it grows.
    fn a_wrapping_row_turns_by_its_width(mtm: MainThreadMarker) {
        use tessera_ui::toolkit::component::NumberState;
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let row = content.keyed("row", "volume");
        let state = NumberState {
            value: 5,
            low: 0,
            high: 10,
            step: 1,
            draft: None,
        };
        let least = f64::from(state.side_by_side_width(&AppKitTable));
        let tree = Tree::new(
            TreeNode::new(content.clone(), NodeKind::Page).with_child(
                TreeNode::new(row.clone(), NodeKind::ListRow)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                    .with_layout(LayoutSpec {
                        wrap: true,
                        ..LayoutSpec::of(NodeKind::ListRow)
                    })
                    .with_child(
                        TreeNode::new(row.child("number"), NodeKind::Number)
                            .with_state(NodeState::Number(state)),
                    ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &row).object.expect("the row has a view");
        let stack = object.downcast_ref::<NSStackView>().expect("a row stack");
        let at = |width: f64| {
            stack.setFrameSize(objc2_core_foundation::CGSize::new(width, 40.0));
            stack.layout();
            stack.orientation()
        };
        assert_eq!(
            at(least - 20.0),
            NSUserInterfaceLayoutOrientation::Vertical,
            "narrower than the core's stack width the row turns"
        );
        assert_eq!(
            at(least + 20.0),
            NSUserInterfaceLayoutOrientation::Horizontal,
            "as wide as it, or wider, the row keeps one line"
        );
    }

    /// A titled row with no columns trails its parts (its title fills the room they leave);
    /// a row the node gives no title leads with them. The node says which it is.
    fn only_a_titled_row_trails_its_parts(mtm: MainThreadMarker) {
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let part = |row: &NodeId| {
            TreeNode::new(row.child("part"), NodeKind::Button)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
        };
        let plain = content.keyed("row", "plain");
        let titled = content.keyed("row", "titled");
        let tree = Tree::new(
            TreeNode::new(content.clone(), NodeKind::Page)
                .with_child(
                    TreeNode::new(plain.clone(), NodeKind::ListRow).with_child(part(&plain)),
                )
                .with_child(
                    TreeNode::new(titled.clone(), NodeKind::ListRow)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                        .with_child(part(&titled)),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        // The part is a button, as wide as its words, so where it stands shows where the row put it.
        // The stack lays itself out by constraints, so a frame set by hand does not hold: the
        // row stands in a host 600 pt wide, pinned at both sides, and the test checks that
        // the stack really got that width before it reads where the part stands.
        let part_span = |row: &NodeId| {
            let object = record(&realizer, row).object.expect("the row has a view");
            let stack = object.downcast_ref::<NSStackView>().expect("a row stack");
            let host = NSView::new(mtm);
            host.setFrameSize(objc2_core_foundation::CGSize::new(600.0, 100.0));
            host.addSubview(stack);
            stack
                .leadingAnchor()
                .constraintEqualToAnchor(&host.leadingAnchor())
                .setActive(true);
            stack
                .trailingAnchor()
                .constraintEqualToAnchor(&host.trailingAnchor())
                .setActive(true);
            stack
                .topAnchor()
                .constraintEqualToAnchor(&host.topAnchor())
                .setActive(true);
            host.layoutSubtreeIfNeeded();
            assert!(
                (stack.frame().size.width - 600.0).abs() < 0.5,
                "the row is as wide as its host: {}",
                stack.frame().size.width
            );
            let part = record(&realizer, &row.child("part"))
                .object
                .expect("the part has a view");
            let view = part.downcast_ref::<NSView>().expect("a view");
            let span = view.convertRect_toView(view.bounds(), Some(&host));
            (span.origin.x, span.origin.x + span.size.width)
        };
        let (plain_start, _) = part_span(&plain);
        let (titled_start, titled_end) = part_span(&titled);
        assert!(
            plain_start < 40.0,
            "a row with no title leads with its part: it starts at {plain_start}"
        );
        // The title takes the room the part leaves, so the part starts well past where a
        // part after a title of its own width would.
        assert!(
            titled_start > 300.0 && titled_end > 560.0,
            "a titled row trails its part to the end: it spans {titled_start}..{titled_end}"
        );
    }

    /// The sidebar row of a contributed section draws the icon its extension registered, and
    /// the gear of the system while the extension registered none. This case runs first: a
    /// process registers its sections once.
    fn a_contributed_row_draws_its_registered_icon_or_the_gear(mtm: MainThreadMarker) {
        use objc2::AnyThread;
        use objc2_foundation::NSData;
        use tessera_ui_test_support::test_support::extension::{
            FAKE_ICONS, FAKE_SECTION, FAKE_SECTIONS,
        };

        let drawn = || {
            let (realizer, _window, _split) = realized_shell(mtm);
            let table = record(&realizer, &list_id()).object.expect("a table");
            let table = table.downcast_ref::<NSTableView>().expect("an NSTableView");
            let icons: Vec<_> = (0..table.numberOfRows())
                .filter_map(|row| {
                    let view = table.viewAtColumn_row_makeIfNecessary(0, row, true)?;
                    let cell = view.downcast::<NSTableCellView>().ok()?;
                    // SAFETY: reading the image view of a cell is always valid.
                    unsafe { cell.imageView() }
                })
                .collect();
            assert_eq!(icons.len(), SectionId::all().len(), "an icon per section");
            let row = SectionId::all()
                .iter()
                .position(|section| *section == FAKE_SECTION)
                .expect("the section is registered");
            let image = icons[row].image().expect("the row has a picture");
            assert!(image.isTemplate(), "the control tints the icon");
            image.TIFFRepresentation().expect("a picture").to_vec()
        };

        tessera_ui::register_sections(&FAKE_SECTIONS).expect("the fake slug is free");
        let gear = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str("gearshape"),
            None,
        )
        .and_then(|image| image.TIFFRepresentation())
        .expect("the system has the gear");
        assert!(drawn() == gear.to_vec(), "no icon registered: the gear");

        tessera_ui::extension::register_icons(FAKE_ICONS).expect("the icons register once");
        let own = NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(FAKE_ICONS.icons[0].svg),
        )
        .and_then(|image| image.TIFFRepresentation())
        .expect("the fake icon is a picture");
        assert!(drawn() == own.to_vec(), "the registered icon");
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let cases: [Case; 5] = [
            (
                "a_contributed_row_draws_its_registered_icon_or_the_gear",
                a_contributed_row_draws_its_registered_icon_or_the_gear,
            ),
            (
                "a_wrapping_row_turns_by_its_width",
                a_wrapping_row_turns_by_its_width,
            ),
            (
                "only_a_titled_row_trails_its_parts",
                only_a_titled_row_trails_its_parts,
            ),
            (
                "the_shell_window_obeys_the_sidebar_and_header_hints_it_declares",
                the_shell_window_obeys_the_sidebar_and_header_hints_it_declares,
            ),
            (
                "a_full_span_number_puts_its_knob_under_its_title",
                a_full_span_number_puts_its_knob_under_its_title,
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
