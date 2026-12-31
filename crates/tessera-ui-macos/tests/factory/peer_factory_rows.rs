// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit factory realizes the rows of the reference trees: radios, number rows, refused values,
//! pictures, text boxes, declared weights, the texts and the mark of a rule, selected rows, the list filter and the tag pill.
//!
#![doc = include_str!("harness.md")]
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("peer_factory_support_1.rs");
    include!("peer_factory_support_2.rs");

    /// A click on a radio the rows realized reports the node and a toggle on; the change
    /// `tessera-ui` makes of it is the one the legacy row sent for the same option. The tree
    /// that then shows the option checks the radio and reports nothing back.
    fn a_radio_button_realized_by_rows_sends_the_preferences_change_the_core_maps(
        mtm: MainThreadMarker,
    ) {
        const ANCHOR: &str = "application.notification-style";
        let localizer = Rc::new(Localizer::with_locale("en"));
        let draft = PreferencesDraft::for_locale("en");
        let prefs = draft.model.preferences.clone();
        let page = draft
            .pages(&localizer)
            .into_iter()
            .find(|page| page.controls.iter().any(|control| control.id == ANCHOR))
            .expect("a page has the notices row");

        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let tree_of =
            |page: &PreferencesPage| {
                let nodes = rows::<AppKitProfile>(&content, page).expect("the page has rows");
                Tree::new(TreeNode::new(window.clone(), NodeKind::Window).with_child(
                    TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes),
                ))
                .expect("the ids are unique and nested")
            };
        let tree = tree_of(&page);
        let (index, off) = tree
            .nodes()
            .filter(|node| node.kind == NodeKind::Radio && node.id.key("row") == Some(ANCHOR))
            .enumerate()
            .find(|(_, node)| node.state == NodeState::Checked(false))
            .expect("an option of the notices is off");

        let heard = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&heard);
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(move |event| sink.borrow_mut().push(event)),
        ));
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &off.id).object.expect("a radio");
        let radio = object.downcast_ref::<NSButton>().expect("a radio button");
        // SAFETY: a click with no sender on a live button on the main thread is valid.
        unsafe { radio.performClick(None) };

        let events = heard.take();
        let [UiEvent::Control { node, input }] = events.as_slice() else {
            panic!("one control event, not {events:?}");
        };
        assert_eq!(node, &off.id);
        let _ = control_change(
            tree.get(node).expect("the node is in the tree"),
            input.clone(),
            &prefs,
            &localizer,
        )
        .expect("a radio of an enabled row changes")
        .expect("the option is valid");

        let mut chosen = page.clone();
        let control = chosen
            .controls
            .iter_mut()
            .find(|control| control.id == ANCHOR)
            .expect("the notices row");
        control.value = control.options[index].label.clone();
        realize(&mut realizer, &tree_of(&chosen), "en");
        assert_eq!(radio.state(), NSControlStateValueOn);
        assert!(heard.borrow().is_empty(), "an update reports nothing back");
    }

    /// The number row shows the knob and the box together, with the range and the step the
    /// node declares, and its widgets carry the id of the control.
    fn a_number_row_draws_the_knob_and_the_box_from_its_state(mtm: MainThreadMarker) {
        let id = ControlId::MinWidth.id();
        let state = rows_state(id, false);
        let node = number_node(state.tree(), id);
        let NodeState::Number(number) = node.state.clone() else {
            panic!("a number node carries its number");
        };
        let mut realizer = realizer(mtm);
        realize(&mut realizer, state.tree(), "en");

        let (slider, field) = knob_and_box(&realizer, &node.id);
        assert_eq!(slider.minValue(), f64::from(number.low));
        assert_eq!(slider.maxValue(), f64::from(number.high));
        assert_eq!(slider.altIncrementValue(), f64::from(number.step));
        assert_eq!(slider.doubleValue(), f64::from(number.value));
        assert_eq!(field.stringValue().to_string(), number.value.to_string());
        let named = |view: &NSView| view.accessibilityIdentifier().map(|name| name.to_string());
        assert_eq!(named(&slider).as_deref(), Some(id));
        assert_eq!(named(&field), Some(format!("{id}.value")));
    }

    /// A value typed past the range is refused by `tessera-ui`: its reason shows once, under the
    /// row, the box keeps the typed text, and the next valid edit takes the reason away.
    fn a_refused_number_shows_its_reason_under_the_row_and_keeps_the_typed_text(
        mtm: MainThreadMarker,
    ) {
        let id = ControlId::MinWidth.id();
        let mut state = rows_state(id, false);
        let node = number_node(state.tree(), id).id.clone();
        let NodeState::Number(number) = number_node(state.tree(), id).state.clone() else {
            panic!("a number node carries its number");
        };
        let error = refusal_id(state.tree(), id);
        let (mut realizer, heard) = listening(mtm);
        realize(&mut realizer, state.tree(), "en");
        let (_, field) = knob_and_box(&realizer, &node);
        let past = (number.high + 1).to_string();

        type_in(&field, &past);
        let events = heard.take();
        let [UiEvent::Control { node: sent, input }] = events.as_slice() else {
            panic!("one control event, not {events:?}");
        };
        assert_eq!(sent, &node);
        assert!(matches!(input, Edit::Text(text) if *text == past));
        state
            .on_control(sent, input.clone())
            .expect("a refused value is not a session failure");
        realize(&mut realizer, state.tree(), "en");

        let refusals = state
            .tree()
            .nodes()
            .filter(|node| node.kind == NodeKind::Feedback)
            .count();
        assert_eq!(refusals, 1, "the refusal shows in one place");
        let reason = state
            .tree()
            .get(&error)
            .expect("the refusal is under the row");
        let expected = Localizer::with_locale("en")
            .text(&reason.text.as_ref().expect("the refusal has a reason").id);
        let label = record(&realizer, &error).object.expect("a refusal label");
        let label = label.downcast::<NSTextField>().expect("a text label");
        assert_eq!(label.stringValue().to_string(), expected);
        assert_eq!(field.stringValue().to_string(), past);

        type_in(&field, &number.low.to_string());
        let events = heard.take();
        let [UiEvent::Control { node: sent, input }] = events.as_slice() else {
            panic!("one control event, not {events:?}");
        };
        state
            .on_control(sent, input.clone())
            .expect("a valid value is accepted");
        realize(&mut realizer, state.tree(), "en");
        assert!(state.tree().get(&error).is_none(), "the reason goes away");
        // SAFETY: reading the superview of a live view on the main thread is valid.
        let attached = unsafe { label.superview() };
        assert!(attached.is_none(), "its peer is removed");
    }

    /// The picture of the node's own subject: a layout preview of the layout its id names, a
    /// diagram of the control its id names.
    fn a_preview_and_a_diagram_node_get_a_picture(mtm: MainThreadMarker) {
        let parent = NodeId::root(Surface::Preferences).child("page");
        let mut factory = factory(mtm);

        // The nodes carry their picture: the preview a layout, the diagram its strokes.
        let preview = resolved(&layout_preview(
            &parent,
            "3column-left",
            LayoutId::ThreeColumnLeft,
            &DrawnValues::DEFAULT,
        ));
        let _peer = factory.preview(&preview);
        let image = shown_image(&factory);
        assert!(
            tessera_ui_test_support::macos::thumbnail::painted(&image) > 0,
            "the preview draws windows"
        );

        let diagram = resolved(&row_diagram(
            &parent.keyed("row", "general.pointer-warp"),
            "pointer-warp",
            RowDiagram::PointerFollowsFocus,
        ));
        let _peer = factory.diagram(&diagram);
        let image = shown_image(&factory);
        assert!(
            tessera_ui_test_support::macos::thumbnail::painted(&image) > 0,
            "the diagram draws strokes"
        );

        // The diagram holds the grid the core declares (72×48), in a host far narrower than it.
        let grid = diagram.diagram.clone().expect("the node carries its grid");
        let host = NSView::initWithFrame(
            <NSView as objc2::MainThreadOnly>::alloc(mtm),
            objc2_core_foundation::CGRect::new(
                CGPoint::new(0.0, 0.0),
                objc2_core_foundation::CGSize::new(30.0, 20.0),
            ),
        );
        let peers = factory.peers();
        let picture = peers
            .last()
            .and_then(|record| record.object.as_ref())
            .and_then(|object| object.downcast_ref::<NSImageView>())
            .expect("an image view");
        host.addSubview(picture);
        host.layoutSubtreeIfNeeded();
        let size = picture.frame().size;
        assert_eq!(
            (size.width, size.height),
            (f64::from(grid.width), f64::from(grid.height)),
            "the picture is the core's grid"
        );
        tessera_ui_macos::set_reduce_motion_for_test(Some(true));
        let pro_tree = TreeNode::new(parent.child("compact-pro"), NodeKind::Diagram)
            .with_diagram(tessera_ui::preferences::diagram::pro_tiles());
        let mut pro = resolved(&pro_tree);
        pro.compact = true;
        let geometry = pro.diagram.as_ref().unwrap();
        let size = (f64::from(geometry.width), f64::from(geometry.height));
        let dark = tessera_ui_platform_macos::thumbnail::is_dark(
            &objc2_app_kit::NSAppearance::currentDrawingAppearance(),
        );
        let expected = pro
            .picture_artwork(tessera_ui::preview::artwork::PictureContext {
                dark,
                high_contrast: false,
                size,
                playback: tessera_ui::preview::artwork::Playback::Still,
            })
            .unwrap()
            .raster(size.0 as u32, size.1 as u32)
            .unwrap();
        let _peer = factory.diagram(&pro);
        let actual = tessera_ui_test_support::macos::thumbnail::pixels(&shown_image(&factory));
        let mut compared = 0;
        let mut matched = 0;
        for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
            if expected[3] == 255 {
                compared += 1;
                if pixel
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(*b) <= 12)
                {
                    matched += 1;
                }
            }
        }
        assert!(
            compared > 0 && matched * 10 >= compared * 8,
            "compact Pro: {matched}/{compared} pixels match"
        );
        tessera_ui_macos::set_reduce_motion_for_test(None);
    }

    /// A valid value the session refuses goes back to the confirmed one when the realizer
    /// refreshes the node the state names.
    fn a_session_refusal_puts_the_confirmed_value_back_on_refresh(mtm: MainThreadMarker) {
        let id = ControlId::MinWidth.id();
        let mut state = rows_state(id, true);
        let node = number_node(state.tree(), id).id.clone();
        let NodeState::Number(number) = number_node(state.tree(), id).state.clone() else {
            panic!("a number node carries its number");
        };
        let other = if number.value == number.low {
            number.high
        } else {
            number.low
        };
        let (mut realizer, heard) = listening(mtm);
        realize(&mut realizer, state.tree(), "en");
        let (slider, field) = knob_and_box(&realizer, &node);

        type_in(&field, &other.to_string());
        let events = heard.take();
        let [UiEvent::Control { node: sent, input }] = events.as_slice() else {
            panic!("one control event, not {events:?}");
        };
        let effects = state.on_control(sent, input.clone()).expect("valid input");
        assert_eq!(
            state.refusals(),
            vec![ChangeFailure::Rejected("refused".to_owned())]
        );
        let revert = effects
            .iter()
            .find_map(|effect| match effect {
                PageEffect::RefreshControl(node) => Some(node),
                _ => None,
            })
            .expect("a refused value goes back");
        realize(&mut realizer, state.tree(), "en");
        assert_eq!(field.stringValue().to_string(), other.to_string());

        realizer.refresh(revert);
        assert_eq!(field.stringValue().to_string(), number.value.to_string());
        assert_eq!(slider.doubleValue(), f64::from(number.value));
    }

    /// The box of a number and the text of an entry show what the node says whatever the widget
    /// holds: a refresh puts the core text back over a text the widget was given under the
    /// peer, and over the very text the node already says.
    fn a_text_box_shows_the_core_text_whatever_the_widget_holds(mtm: MainThreadMarker) {
        let id = ControlId::MinWidth.id();
        let state = rows_state(id, false);
        let node = number_node(state.tree(), id).id.clone();
        let NodeState::Number(number) = number_node(state.tree(), id).state.clone() else {
            panic!("a number node carries its number");
        };
        let mut realizer = realizer(mtm);
        realize(&mut realizer, state.tree(), "en");
        let (_, field) = knob_and_box(&realizer, &node);
        field.setStringValue(&NSString::from_str("moved under the peer"));
        realizer.refresh(&node);
        assert_eq!(field.stringValue().to_string(), number.value.to_string());

        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "text");
        let entry = page.child("entry");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group).with_child(
                TreeNode::new(entry.clone(), NodeKind::Entry)
                    .with_state(NodeState::Text("from the core".to_owned())),
            ),
        )
        .expect("the ids are unique and nested");
        realize(&mut realizer, &tree, "en");
        let field = record(&realizer, &entry)
            .object
            .expect("the entry has a view")
            .downcast::<NSTextField>()
            .expect("an entry is a text field");
        assert_eq!(field.stringValue().to_string(), "from the core");
        field.setStringValue(&NSString::from_str("typed under the peer"));
        realizer.refresh(&entry);
        assert_eq!(field.stringValue().to_string(), "from the core");
    }

    fn attributed_labels_use_the_declared_weight(mtm: MainThreadMarker) {
        use objc2_app_kit::{NSFont, NSFontAttributeName};
        use tessera_ui::toolkit::layout::Weight;

        let page = NodeId::root(Surface::Preferences).child("weight-test");
        let label = |name, weight| {
            TreeNode::new(page.child(name), NodeKind::Info)
                .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_RULES))
                .with_layout(LayoutSpec {
                    weight,
                    text: Some(Text::Body),
                    ..LayoutSpec::of(NodeKind::Info)
                })
        };
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(label("regular", Weight::Regular))
                .with_child(label("bold", Weight::Bold)),
        )
        .expect("unique ids");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let face = |id| {
            let object = record(&realizer, &page.child(id)).object.expect("label");
            let label = object.downcast_ref::<NSTextField>().expect("text field");
            // SAFETY: the localized label is nonempty and the range pointer may be null.
            let attributes = unsafe {
                label
                    .attributedStringValue()
                    .attributesAtIndex_effectiveRange(0, std::ptr::null_mut())
            };
            // SAFETY: AppKit defines this key as the NSFont attribute.
            let font = attributes
                .objectForKey(unsafe { NSFontAttributeName })
                .expect("font");
            font.downcast_ref::<NSFont>()
                .expect("NSFont")
                .fontName()
                .to_string()
        };
        assert_ne!(
            face("regular"),
            face("bold"),
            "attributed text must retain its declared weight"
        );
    }

    fn selected_rows_have_square_inner_corners(mtm: MainThreadMarker) {
        use tessera_ui::toolkit::names::{Color, Tint};
        let page = NodeId::root(Surface::Preferences).child("selection-test");
        let row = page.child("row");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(row.clone(), NodeKind::ListRow)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_RULES))
                    .with_state(NodeState::Checked(true))
                    .with_layout(LayoutSpec {
                        selected_fill: Some(Tint {
                            color: Color::Accent,
                            percent: 20,
                        }),
                        ..LayoutSpec::of(NodeKind::ListRow)
                    }),
            ),
        )
        .expect("unique ids");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &row).object.expect("row");
        let view = object.downcast_ref::<NSView>().expect("row view");
        assert_eq!(
            view.layer().expect("selected row layer").cornerRadius(),
            0.0
        );
    }

    fn list_filter_uses_native_clear_button(mtm: MainThreadMarker) {
        use objc2_app_kit::{NSSearchField, NSSearchFieldCell};
        use tessera_ui::toolkit::component::Look;
        let page = NodeId::root(Surface::Preferences).child("filter-test");
        let id = page.child("filter");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(id.clone(), NodeKind::TextField)
                    .with_look(Look::ListFilter)
                    .with_state(NodeState::Text("filter".into())),
            ),
        )
        .expect("unique ids");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &id).object.expect("filter");
        let field = object
            .downcast_ref::<NSSearchField>()
            .expect("native search field");
        let cell = field
            .cell()
            .and_then(|cell| cell.downcast::<NSSearchFieldCell>().ok())
            .expect("search cell");
        assert!(
            cell.cancelButtonCell().is_some(),
            "the filter has a clear button"
        );
    }

    fn tag_keeps_its_text_inside_the_pill(mtm: MainThreadMarker) {
        use objc2_app_kit::{NSLayoutConstraintOrientation, NSLayoutPriorityRequired};
        use tessera_ui::toolkit::component::{Look, TagTone};
        let page = NodeId::root(Surface::Preferences).child("tag-test");
        let id = page.child("tag");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(id.clone(), NodeKind::Info)
                    .with_state(NodeState::Text("Organizar".into()))
                    .with_look(Look::Tag(TagTone::Brand)),
            ),
        )
        .expect("unique ids");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &id).object.expect("tag");
        let label = object.downcast_ref::<NSTextField>().expect("tag label");
        assert_eq!(label.stringValue().to_string(), "Organizar");
        assert_eq!(
            label.contentCompressionResistancePriorityForOrientation(
                NSLayoutConstraintOrientation::Horizontal
            ),
            NSLayoutPriorityRequired,
            "the text must not be compressed inside the pill"
        );
    }

    /// The Rules page of the core with an area rule and a floating rule written by hand.
    fn rules_page() -> Tree {
        use tessera_ui::preferences::pages::rules::RulesPageState;
        use tessera_ui::preferences::{OpenWindows, RulesState, WorkspaceAssignmentRow};

        let mut model = tessera_ui::view_model::UiModel::for_locale("en").preferences;
        model.floating.applications = vec![tessera_settings::FloatingBundle {
            bundle_id: "preview".to_owned(),
            window_titles: vec!["^Doc.*s$".to_owned()],
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }];
        model.general.workspace_assignments_unsupported = None;
        model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
            enabled: true,
            id: "slack".to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            ),
        }];
        let rules = RulesState::new(
            model.clone(),
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let window = NodeId::root(Surface::Preferences).child("window");
        RulesPageState::new(window, rules, Box::new(move || model.clone()))
            .tree()
            .clone()
    }

    /// The first node of `tree` whose id ends in `path`.
    fn ending(tree: &Tree, path: &str) -> NodeId {
        tree.nodes()
            .find(|node| node.id.to_string().ends_with(path))
            .unwrap_or_else(|| panic!("no node ends in {path}"))
            .id
            .clone()
    }

    /// The place, the application and the effect of a rule are drawn in the weight the
    /// prototype gives each.
    fn a_rule_row_draws_the_weight_of_its_texts(mtm: MainThreadMarker) {
        use objc2_app_kit::{NSFont, NSFontAttributeName};
        use tessera_ui::toolkit::layout::Weight;
        use tessera_ui_tables::macos::font_weight_scale;

        let tree = rules_page();
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        for (path, weight) in [
            ("/grip/place", Weight::Semibold),
            ("/words/when/app", Weight::Semibold),
            ("/words/effect", Weight::Medium),
        ] {
            let object = record(&realizer, &ending(&tree, path))
                .object
                .expect("a label");
            let label = object.downcast_ref::<NSTextField>().expect("a text field");
            let text = label.attributedStringValue();
            assert!(text.length() > 0, "{path} has a text");
            // SAFETY: the text is not empty and the range pointer may be null.
            let attributes =
                unsafe { text.attributesAtIndex_effectiveRange(0, std::ptr::null_mut()) };
            // SAFETY: AppKit defines this key as the NSFont attribute.
            let font = attributes
                .objectForKey(unsafe { NSFontAttributeName })
                .expect("a font");
            let font = font.downcast_ref::<NSFont>().expect("an NSFont");
            let face = |weight: Weight| {
                NSFont::systemFontOfSize_weight(
                    font.pointSize(),
                    font_weight_scale(u32::from(weight.css())),
                )
                .fontName()
                .to_string()
            };
            assert_ne!(face(weight), face(Weight::Regular), "the faces differ");
            assert_eq!(font.fontName().to_string(), face(weight), "{path}");
        }
    }

    /// The mark of a rule written by hand is the system's picture of a regular expression.
    fn a_hand_written_rule_draws_the_regex_mark(mtm: MainThreadMarker) {
        let tree = rules_page();
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &ending(&tree, "/words/tag"))
            .object
            .expect("a mark");
        let stack = object.downcast_ref::<NSStackView>().expect("a stack");
        let mark = stack
            .arrangedSubviews()
            .iter()
            .find_map(|view| view.downcast::<NSImageView>().ok())
            .expect("the mark is an image view");
        let picture = |image: Retained<NSImage>| {
            assert!(image.isTemplate(), "the control tints the mark");
            image.TIFFRepresentation().expect("a picture").to_vec()
        };
        let system = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str("chevron.left.forwardslash.chevron.right"),
            None,
        )
        .expect("the system has the mark");
        assert!(
            picture(mark.image().expect("the mark has a picture")) == picture(system),
            "the mark is the picture of a regular expression"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let cases: [Case; 12] = [
            (
                "a_rule_row_draws_the_weight_of_its_texts",
                a_rule_row_draws_the_weight_of_its_texts,
            ),
            (
                "a_hand_written_rule_draws_the_regex_mark",
                a_hand_written_rule_draws_the_regex_mark,
            ),
            (
                "tag_keeps_its_text_inside_the_pill",
                tag_keeps_its_text_inside_the_pill,
            ),
            (
                "selected_rows_have_square_inner_corners",
                selected_rows_have_square_inner_corners,
            ),
            (
                "list_filter_uses_native_clear_button",
                list_filter_uses_native_clear_button,
            ),
            (
                "attributed_labels_use_the_declared_weight",
                attributed_labels_use_the_declared_weight,
            ),
            (
                "a_radio_button_realized_by_rows_sends_the_preferences_change_the_core_maps",
                a_radio_button_realized_by_rows_sends_the_preferences_change_the_core_maps,
            ),
            (
                "a_number_row_draws_the_knob_and_the_box_from_its_state",
                a_number_row_draws_the_knob_and_the_box_from_its_state,
            ),
            (
                "a_refused_number_shows_its_reason_under_the_row_and_keeps_the_typed_text",
                a_refused_number_shows_its_reason_under_the_row_and_keeps_the_typed_text,
            ),
            (
                "a_session_refusal_puts_the_confirmed_value_back_on_refresh",
                a_session_refusal_puts_the_confirmed_value_back_on_refresh,
            ),
            (
                "a_text_box_shows_the_core_text_whatever_the_widget_holds",
                a_text_box_shows_the_core_text_whatever_the_widget_holds,
            ),
            (
                "a_preview_and_a_diagram_node_get_a_picture",
                a_preview_and_a_diagram_node_get_a_picture,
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
