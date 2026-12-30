// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit factory realizes the controls and containers of the reference trees: the face of
//! buttons, boxes, radios, menu buttons and cards, the windows and dialogs a node declares, and the
//! text a language switch changes.
//!
#![doc = include_str!("harness.md")]
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("peer_factory_support_1.rs");
    include!("peer_factory_support_2.rs");

    use objc2::{MainThreadOnly, define_class, msg_send};

    fn a_language_switch_changes_the_text_and_keeps_the_native_object(mtm: MainThreadMarker) {
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.nodes().any(|node| node.kind == NodeKind::Info))
            .expect("a reference tree has an info line");
        let node = tree
            .nodes()
            .find(|node| node.kind == NodeKind::Info)
            .expect("the info line");
        let text = node.text.clone().expect("the info line has text");
        let mut realizer = realizer(mtm);

        realize(&mut realizer, &tree, "en");
        let before = record(&realizer, &node.id).object.expect("a label");
        let english = Localizer::with_locale("en").text(&text.id);
        let label = before.downcast_ref::<NSTextField>().expect("a label");
        assert_eq!(label.stringValue().to_string(), english);

        realize(&mut realizer, &tree, "pt-BR");
        let portuguese = Localizer::with_locale("pt-BR").text(&text.id);
        assert_ne!(portuguese, english, "the catalogs differ");
        assert_eq!(label.stringValue().to_string(), portuguese);
        let after = record(&realizer, &node.id).object.expect("a label");
        assert!(std::ptr::eq(
            Retained::as_ptr(&before),
            Retained::as_ptr(&after)
        ));
    }

    /// A button and an unchecked check box draw the face the core declares: the button a fill, a
    /// border and a shadow on its layer, the check box its fill and border; both follow the
    /// appearance, light and dark.
    fn a_button_and_an_unchecked_box_draw_the_control_face(mtm: MainThreadMarker) {
        use objc2_app_kit::{
            NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        };
        use tessera_ui::toolkit::component::Look;
        let page = NodeId::root(Surface::Preferences).child("page");
        let button = page.child("button");
        let check = page.child("check");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group)
                .with_child(
                    TreeNode::new(button.clone(), NodeKind::Button)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_MORE)),
                )
                .with_child(
                    TreeNode::new(check.clone(), NodeKind::Switch).with_look(Look::Checkbox),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let drawn = DrawnValues::DEFAULT;

        let object = record(&realizer, &button).object.expect("a button");
        let view = object.downcast_ref::<NSView>().expect("a view");
        let layer = view.layer().expect("the button draws its face on a layer");
        let face = drawn.light.button_face;
        assert_eq!(layer.borderWidth(), face.border_width, "the border");
        assert_eq!(layer.cornerRadius(), f64::from(drawn.control_radius));
        assert_eq!(layer.shadowOpacity(), face.shadow_alpha as f32);
        assert!(layer.backgroundColor().is_some(), "the fill");
        let paint = |name| {
            view.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
            format!("{:?} {:?}", layer.backgroundColor(), layer.borderColor())
        };
        // SAFETY: the two names are AppKit's own constants.
        let (light, dark) =
            unsafe { (paint(NSAppearanceNameAqua), paint(NSAppearanceNameDarkAqua)) };
        assert_ne!(light, dark, "the face follows the appearance");

        let object = record(&realizer, &check).object.expect("a check box");
        let box_view = object.downcast_ref::<NSButton>().expect("a button");
        assert_eq!(
            box_view.state(),
            objc2_app_kit::NSControlStateValueOff,
            "unchecked"
        );
        // The face covers the box alone: it is a layer over the box, never the whole frame.
        let face = drawn.light.checkbox_face;
        let layer = box_view.layer().expect("the box draws on a layer");
        // SAFETY: reading the sublayers of a layer, on the main thread.
        let face_layer = unsafe { layer.sublayers() }
            .and_then(|layers| layers.firstObject())
            .expect("the box carries its face as a layer");
        assert_eq!(
            face_layer.borderWidth(),
            face.border_width,
            "the box border"
        );
        assert_eq!(face_layer.cornerRadius(), f64::from(drawn.checkbox_radius));
        box_view.setState(NSControlStateValueOn);
        box_view.display();
        assert!(face_layer.isHidden(), "a checked box keeps the system's");
    }

    /// A control that is off takes the text of `ResolvedNode.disabled_reason` as its tooltip;
    /// once it is on again the reason is gone.
    fn a_disabled_control_shows_the_reason_the_core_gives_as_its_tooltip(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "spacing");
        let id = page.child("pad");
        let tree = |enabled: bool| {
            let mut field = TreeNode::new(id.clone(), NodeKind::TextField)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_SIDES))
                .with_disabled_reason(Some(TextRef::new(
                    tessera_i18n::ids::UI_DISABLED_PADDING_UNEVEN,
                )));
            field.enabled = enabled;
            Tree::new(TreeNode::new(page.clone(), NodeKind::Group).with_child(field))
                .expect("the ids are unique and nested")
        };
        let reason = Localizer::with_locale("en").text("ui-disabled-padding-uneven");
        let mut realizer = realizer(mtm);
        let tip = |realizer: &Realizer<AppKitFactory>| {
            let object = record(realizer, &id).object.expect("the field has a view");
            let view = object.downcast_ref::<NSView>().expect("a view");
            view.toolTip().map(|tip| tip.to_string())
        };

        realize(&mut realizer, &tree(false), "en");
        assert_eq!(
            tip(&realizer),
            Some(reason.clone()),
            "the reason is the tooltip"
        );
        realize(&mut realizer, &tree(true), "en");
        assert_ne!(
            tip(&realizer),
            Some(reason),
            "an enabled control gives no reason"
        );
    }

    fn a_card_is_drawn_with_the_card_values(mtm: MainThreadMarker) {
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.nodes().any(|node| node.kind == NodeKind::Card))
            .expect("a reference tree has a card");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");

        let card = tree
            .nodes()
            .find(|node| node.kind == NodeKind::Card)
            .expect("the card");
        let object = record(&realizer, &card.id).object.expect("a box");
        let card = object.downcast_ref::<NSBox>().expect("an NSBox");
        let values = DrawnValues::DEFAULT.card;
        assert_eq!(card.cornerRadius(), f64::from(values.radius));
        assert_eq!(card.borderWidth(), f64::from(values.border_width));
        // An NSBox sizes nothing from an Auto Layout content view, so the card pads its rows
        // itself: the stack stands in from the card's edges by the drawn padding.
        fn stack_of(view: &objc2_app_kit::NSView) -> Option<Retained<NSStackView>> {
            view.subviews().iter().find_map(|child| {
                child
                    .downcast_ref::<NSStackView>()
                    .map(|stack| stack.retain())
                    .or_else(|| stack_of(&child))
            })
        }
        card.layoutSubtreeIfNeeded();
        let stack = stack_of(card).expect("the card holds its rows in a stack");
        let frame = stack.convertRect_toView(stack.bounds(), Some(card));
        assert_eq!(frame.origin.x, f64::from(values.padding_inline));
        assert_eq!(
            card.bounds().size.width - frame.origin.x - frame.size.width,
            f64::from(values.padding_inline)
        );
    }

    /// The radio takes the height of the line its own role names: the band the core measures
    /// it with (`layout::title_band`), not the body line the peer wrote down.
    fn a_radio_takes_the_height_of_the_role_its_node_names(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences).child("page");
        let radio = page.child("radio");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(radio.clone(), NodeKind::Radio)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_AREA))
                    .with_layout(LayoutSpec {
                        text: Some(Text::Title),
                        ..LayoutSpec::of(NodeKind::Radio)
                    }),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &radio)
            .object
            .expect("the radio has a view");
        let button = object
            .downcast_ref::<NSButton>()
            .expect("a radio is a button");
        assert!(
            button.constraints().iter().any(|c| {
                c.relation() == objc2_app_kit::NSLayoutRelation::GreaterThanOrEqual
                    && c.constant() == AppKitTable.text(Text::Title)
            }),
            "the radio takes the height of the line its role names"
        );
    }

    /// The title of a card is drawn: it names the area and says how many windows it holds.
    /// Only the title that opens a page is not drawn (the window title names the page).
    fn the_title_of_a_card_is_drawn(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "rules");
        let card = cards::card(
            &page,
            "area-1",
            TextRef::new(tessera_i18n::ids::UI_AREAS_AREA),
            TextRef::new(tessera_i18n::ids::UI_AREAS_AREA),
            [],
            [],
        );
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(page.child("title"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_RULES))
                        .with_layout(LayoutSpec {
                            text: Some(Text::Heading),
                            ..LayoutSpec::of(NodeKind::Info)
                        }),
                )
                .with_child(card),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let title = record(&realizer, &cards::card_id(&page, "area-1").child("title"));
        let object = title.object.expect("the title has a view");
        let label = object
            .downcast_ref::<NSTextField>()
            .expect("the title is a label");
        assert!(!label.isHidden(), "the card draws no title");
        assert_eq!(
            label.stringValue().to_string(),
            Localizer::with_locale("en").text("ui-areas-area"),
            "the card draws another title"
        );
    }

    fn choice_item_announces_its_full_name(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences).child("page");
        let full = "Firefox — a long window title";
        let tree = Tree::new(TreeNode::new(page.clone(), NodeKind::Group).with_child(
            TreeNode::new(page.child("choice"), NodeKind::Choice).with_options(
                [ChoiceOption {
                    key: "window".to_owned(),
                    text: TextRef::verbatim("Firefox — a long…"),
                    accessible_name: Some(TextRef::verbatim(full)),
                }],
                Some(0),
            ),
        ))
        .expect("the ids are unique");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &page.child("choice"))
            .object
            .expect("the choice has a view");
        let popup = object
            .downcast_ref::<objc2_app_kit::NSPopUpButton>()
            .expect("the choice is a pop-up");
        let item = popup.itemAtIndex(0).expect("the option exists");
        assert_eq!(
            item.accessibilityLabel()
                .expect("accessible name")
                .to_string(),
            full
        );
        assert_eq!(item.toolTip().expect("tooltip").to_string(), full);
    }

    /// A menu button draws the same face as a push button: the fill, border and shadow the core
    /// declares, on its own layer.
    fn a_menu_button_draws_the_button_face(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences).child("page");
        let more = page.child("more");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(more.clone(), NodeKind::MenuButton)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_MORE)),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &more).object.expect("a menu button");
        let view = object.downcast_ref::<NSView>().expect("a view");
        let layer = view
            .layer()
            .expect("the menu button draws its face on a layer");
        let face = DrawnValues::DEFAULT.light.button_face;
        assert_eq!(layer.borderWidth(), face.border_width, "the border");
        assert_eq!(
            layer.shadowOpacity(),
            face.shadow_alpha as f32,
            "the shadow"
        );
        assert!(layer.backgroundColor().is_some(), "the fill");
        let popup = object
            .downcast_ref::<objc2_app_kit::NSPopUpButton>()
            .expect("the menu button is a pop-up");
        assert!(!popup.isBordered(), "the system bezel would cover the face");
    }

    /// A menu button is a pull-down as wide as its own title, not as its widest option.
    fn a_menu_button_is_as_wide_as_the_core_declares(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences).child("page");
        let row = page.child("row");
        // A menu button sits in a row: the width of its selector field is along the row.
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(row.clone(), NodeKind::ListRow).with_child(
                    TreeNode::new(row.child("more"), NodeKind::MenuButton)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_RULES))
                        .with_options(
                            [ChoiceOption {
                                key: "long".to_owned(),
                                text: TextRef::new(tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR),
                                accessible_name: None,
                            }],
                            None,
                        ),
                ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &row.child("more"))
            .object
            .expect("the menu button has a view");
        let popup = object
            .downcast_ref::<objc2_app_kit::NSPopUpButton>()
            .expect("the menu button is a pop-up");
        assert!(popup.pullsDown(), "the menu button is no pull-down");
        let declared = f64::from(AppKitTable.metric(Measure::SelectorWidth));
        assert!(
            popup.constraints().iter().any(|c| {
                c.relation() == objc2_app_kit::NSLayoutRelation::Equal && c.constant() == declared
            }),
            "the menu button is as wide as the core declares, not as its title or its widest option"
        );
    }

    fn a_window_peer_presents_and_closes(mtm: MainThreadMarker) {
        let mut factory = factory(mtm);
        let mut peer = factory.window(&lone(NodeKind::Window));
        let object = factory.peers().remove(0).object.expect("a window");
        let window = object.downcast_ref::<NSWindow>().expect("an NSWindow");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        assert_eq!(window.title().to_string(), "title");
        assert!(!window.isVisible());

        WindowPeer::present(&mut peer);
        assert!(window.isVisible());
        WindowPeer::close(&mut peer);
        assert!(!window.isVisible());
    }

    fn a_dialog_peer_reports_whether_it_is_open(mtm: MainThreadMarker) {
        let mut factory = factory(mtm);
        let mut dialog = factory.dialog(&lone(NodeKind::Dialog));
        let object = factory.peers().remove(0).object.expect("a window");
        let window = object.downcast_ref::<NSWindow>().expect("an NSWindow");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        assert!(!dialog.is_open());

        DialogPeer::present(&mut dialog);
        assert!(dialog.is_open());
        DialogPeer::close(&mut dialog);
        assert!(!dialog.is_open());
    }

    /// How a group is framed is what the tree declared (`ResolvedNode::frame`), not what the
    /// library works out from the text: a framed group is led by its heading, a bare one only
    /// holds its children, and a flow keeps the heading over its board.
    fn a_group_is_realized_framed_or_bare_as_the_node_declares_it(mtm: MainThreadMarker) {
        let parts = |frame: GroupFrame, wrap: bool| {
            let mut group = TreeNode::new(
                NodeId::root(Surface::Preferences).child("group"),
                NodeKind::Group,
            );
            group.frame = frame;
            group.layout.wrap = wrap;
            group.layout.axis = Axis::Horizontal;
            let mut factory = factory(mtm);
            let _peer = factory.group(&resolved(&group));
            let object = factory.peers().remove(0).object.expect("a group view");
            object
                .downcast_ref::<NSStackView>()
                .expect("a stack")
                .arrangedSubviews()
                .len()
        };
        assert_eq!(parts(GroupFrame::Framed, false), 1, "framed: the heading");
        assert_eq!(
            parts(GroupFrame::Bare, false),
            0,
            "bare: no heading, no frame"
        );
        assert_eq!(
            parts(GroupFrame::Bare, true),
            2,
            "a flow: heading and board"
        );
    }

    /// A dialog opens as the node declares it (`ResolvedNode::dialog`): the height rule, and
    /// whether the user can resize it.
    fn a_dialog_peer_takes_its_window_from_the_behavior_the_node_carries(mtm: MainThreadMarker) {
        let least = f64::from(AppKitTable.metric(Measure::FormDialogMinHeight));
        let opened = |resizable: bool, height: DialogHeight| {
            let mut node = lone(NodeKind::Dialog);
            node.dialog = Some(DialogBehavior {
                modal: true,
                attached_to_owner: true,
                resizable,
                escape: None,
                height,
            });
            let mut factory = factory(mtm);
            let mut dialog = factory.dialog(&node);
            let object = factory.peers().remove(0).object.expect("a window");
            let window = object.downcast_ref::<NSWindow>().expect("an NSWindow");
            window.setAlphaValue(0.0);
            window.setIgnoresMouseEvents(true);
            DialogPeer::present(&mut dialog);
            let content = window.contentView().expect("a content view").frame().size;
            let resizable = window.styleMask().contains(NSWindowStyleMask::Resizable);
            DialogPeer::close(&mut dialog);
            (resizable, content.height)
        };
        let (resizable, height) = opened(false, DialogHeight::Least(Measure::FormDialogMinHeight));
        assert!(!resizable, "the node says the user cannot resize it");
        assert!(height >= least, "the least height {least} holds: {height}");
        let (resizable, height) = opened(true, DialogHeight::Content);
        assert!(resizable, "the node says the user can resize it");
        assert!(height < least, "the content decides the height: {height}");
    }

    /// Escape and Return in a question press the buttons its node names: the window routes each
    /// key as AppKit does, through `performKeyEquivalent`, and the press of that node reaches
    /// the sink as a click's; no other button hears it.
    fn escape_and_return_in_a_question_press_the_buttons_the_node_names(mtm: MainThreadMarker) {
        let question = NodeId::root(Surface::Preferences)
            .child("window")
            .keyed("question", "ask");
        let button = |name: &'static str| TreeNode::new(question.child(name), NodeKind::Button);
        let surface = TreeNode::new(question.clone(), NodeKind::Question)
            .with_child(button("cancel"))
            .with_child(button("confirm"));
        let escape = behavior(&surface)
            .and_then(|behavior| behavior.escape)
            .expect("the question names its escape button");
        let default = default_button(&surface).expect("the question names its default button");
        let tree = Tree::new(surface).expect("the ids are unique and nested");
        let (mut realizer, heard) = listening(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &question).object.expect("a window");
        let window = object.downcast_ref::<NSWindow>().expect("an NSWindow");
        for (key, code, named) in [("\u{1b}", 53, &escape), ("\r", 36, &default)] {
            let characters = NSString::from_str(key);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown,
                CGPoint::ZERO,
                NSEventModifierFlags::empty(),
                0.0,
                window.windowNumber(),
                None,
                &characters,
                &characters,
                false,
                code,
            )
            .expect("a key event");
            assert!(
                window.performKeyEquivalent(&event),
                "the window takes {key:?}"
            );
            let events = heard.take();
            let [UiEvent::Control { node, input }] = events.as_slice() else {
                panic!("{key:?} presses one button, not {events:?}");
            };
            assert_eq!((node, input), (named, &Edit::Press), "{key:?}");
        }
    }

    fn icon_tile_wraps_a_tinted_image(mtm: MainThreadMarker) {
        use tessera_ui::toolkit::component::{Look, Symbol};
        let page = NodeId::root(Surface::Preferences).child("page");
        let id = page.child("tile");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(id.clone(), NodeKind::Diagram)
                    .with_look(Look::IconTile)
                    .with_symbol(Symbol::Edit)
                    .with_decorative(true),
            ),
        )
        .expect("tree");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &id).object.expect("stack");
        let views = object
            .downcast_ref::<objc2_app_kit::NSStackView>()
            .expect("stack")
            .arrangedSubviews();
        let view = views.objectAtIndex(0);
        let tile = view.downcast_ref::<NSBox>().expect("tile");
        assert_eq!(
            tile.cornerRadius(),
            f64::from(DrawnValues::DEFAULT.control_radius)
        );
        assert_eq!(tile.fittingSize().width, 32.0);
        let content = tile.contentView().expect("content");
        let icon = content
            .downcast_ref::<objc2_app_kit::NSImageView>()
            .expect("icon");
        assert!(icon.contentTintColor().is_some());
    }

    define_class!(
        // SAFETY: NSWindow may be subclassed; the override only answers a number.
        #[unsafe(super = NSWindow)]
        #[thread_kind = MainThreadOnly]
        #[name = "TesseraTestRetinaWindow"]
        struct RetinaWindow;

        impl RetinaWindow {
            #[unsafe(method(backingScaleFactor))]
            fn retina_scale(&self) -> f64 {
                2.0
            }
        }
    );

    fn retina_window(mtm: MainThreadMarker) -> Retained<RetinaWindow> {
        let this = RetinaWindow::alloc(mtm).set_ivars(());
        let rect = objc2_foundation::NSRect::new(
            objc2_foundation::NSPoint::new(0.0, 0.0),
            objc2_foundation::NSSize::new(64.0, 64.0),
        );
        // SAFETY: the designated initializer of NSWindow.
        let window: Retained<RetinaWindow> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: rect,
                styleMask: objc2_app_kit::NSWindowStyleMask::Borderless,
                backing: objc2_app_kit::NSBackingStoreType::Buffered,
                defer: true,
            ]
        };
        // SAFETY: the test owns the window through `Retained`.
        unsafe { window.setReleasedWhenClosed(false) };
        window
    }

    /// `image` paints the neutral raster of `node` in the light and the dark appearance.
    fn assert_neutral(
        image: &objc2_app_kit::NSImage,
        node: &tessera_ui::toolkit::factory::ResolvedNode,
        symbol: tessera_ui::toolkit::component::Symbol,
        rtl: bool,
        scale: f64,
    ) {
        use objc2::AnyThread;
        use objc2_app_kit::{
            NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageRep,
            NSDeviceRGBColorSpace, NSGraphicsContext, NSWorkspace,
        };
        use objc2_foundation::{NSPoint, NSRect};
        use tessera_ui::preview::artwork::SymbolPictureContext;
        use tessera_ui::toolkit::names::ColorScheme;
        use tessera_ui_macos::preferences::style::AppKitThemePalette;

        // SAFETY: the system's appearance names.
        let appearances = unsafe {
            [
                (NSAppearanceNameAqua, ColorScheme::Light),
                (NSAppearanceNameDarkAqua, ColorScheme::Dark),
            ]
        };
        for (name, scheme) in appearances {
            let context = SymbolPictureContext::of(
                node,
                &AppKitThemePalette,
                scheme,
                NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast(),
                tessera_ui::Design::MacOs,
                rtl,
                scale,
                &AppKitTable,
            );
            let want = node
                .symbol_picture(context)
                .and_then(|picture| picture.raster())
                .unwrap_or_else(|| panic!("the core draws {symbol:?}"));
            assert_eq!(
                (image.size().width, image.size().height),
                context.artwork.size,
                "{symbol:?}: size"
            );
            let (width, height) = (want.width as isize, want.height as isize);
            // SAFETY: null planes ask AppKit to allocate the declared bitmap.
            let bitmap = unsafe {
                NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                    NSBitmapImageRep::alloc(), std::ptr::null_mut(), width, height, 8, 4, true,
                    false, NSDeviceRGBColorSpace, width * 4, 32,
                )
            }
            .expect("bitmap");
            bitmap.setSize(image.size());
            let graphics = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)
                .expect("bitmap context");
            NSAppearance::appearanceNamed(name)
                .expect("appearance")
                .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                    NSGraphicsContext::saveGraphicsState_class();
                    NSGraphicsContext::setCurrentContext(Some(&graphics));
                    image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), image.size()));
                    NSGraphicsContext::restoreGraphicsState_class();
                }));
            // SAFETY: the bitmap holds `width * 4 * height` bytes, the raster's length.
            let got = unsafe { std::slice::from_raw_parts(bitmap.bitmapData(), want.rgba.len()) };
            assert!(
                got.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                "{symbol:?} is blank"
            );
            // Only translucent RGB can differ due to premultiplication rounding.
            let same = got
                .as_chunks::<4>()
                .0
                .iter()
                .zip(want.rgba.as_chunks::<4>().0.iter())
                .all(|(got, want)| {
                    let alpha = u16::from(want[3]);
                    got[3] == want[3]
                        && (0..3).all(|channel| {
                            let expected = ((u16::from(want[channel]) * alpha + 127) / 255) as u8;
                            let tolerance = if alpha == 255 { 0 } else { 2 };
                            got[channel].abs_diff(expected) <= tolerance
                        })
                });
            assert!(
                same,
                "{symbol:?} {scheme:?} {scale}x: not the neutral colours"
            );
        }
    }

    /// Every symbol the core has a picture for is on its node, in the core's colours and size,
    /// in the light and the dark appearance, at 1x and 2x.
    fn every_symbol_node_draws_the_neutral_picture(mtm: MainThreadMarker) {
        use objc2_app_kit::{NSBox, NSImageView, NSStackView};
        use tessera_ui::toolkit::app_glyph::AppGlyph;
        use tessera_ui::toolkit::component::{Level, Symbol};
        use tessera_ui::toolkit::realize::resolve_tree;

        let sections = SectionId::all().iter().copied().map(Symbol::Section);
        let levels = [Level::Info, Level::Success, Level::Warning, Level::Failure];
        let apps = [
            AppGlyph::Browser,
            AppGlyph::Terminal,
            AppGlyph::Editor,
            AppGlyph::Calculator,
            AppGlyph::Folder,
            AppGlyph::Music,
            AppGlyph::Window,
        ];
        let symbols = [
            Symbol::Copy,
            Symbol::StatusUnknown,
            Symbol::StatusGranted,
            Symbol::StatusDenied,
            Symbol::StatusRevoked,
            Symbol::Warning,
            Symbol::Permission,
            Symbol::Disclosure,
            Symbol::Remove,
            Symbol::Monitor,
            Symbol::Plus,
            Symbol::Edit,
            Symbol::Target,
            Symbol::Grip,
            Symbol::MoveEarlier,
            Symbol::MoveLater,
            Symbol::Search,
            Symbol::Clear,
            Symbol::BrandMark,
            Symbol::OwnApplication,
        ]
        .into_iter()
        .chain(sections)
        .chain(levels.map(Symbol::Level))
        .chain(apps.map(Symbol::Application));

        let page = NodeId::root(Surface::Preferences).child("page");
        let id = page.child("sign");
        for symbol in symbols {
            let tree = Tree::new(
                TreeNode::new(page.clone(), NodeKind::Group).with_child(
                    TreeNode::new(id.clone(), NodeKind::Diagram)
                        .with_symbol(symbol)
                        .with_decorative(true),
                ),
            )
            .expect("tree");
            let mut realizer = realizer(mtm);
            realize(&mut realizer, &tree, "en");
            let nodes = resolve_tree(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
                false,
            )
            .expect("resolves");
            let node = nodes.iter().find(|node| node.id == id).expect("the node");
            let object = record(&realizer, &id).object.expect("stack");
            let first = object
                .downcast_ref::<NSStackView>()
                .expect("stack")
                .arrangedSubviews()
                .objectAtIndex(0);
            // An application's glyph stands in its brand tile.
            let view = first
                .downcast_ref::<NSBox>()
                .and_then(|tile| tile.contentView())
                .unwrap_or_else(|| first.clone());
            let image = view
                .downcast_ref::<NSImageView>()
                .and_then(|view| view.image())
                .unwrap_or_else(|| panic!("{symbol:?} draws nothing"));

            assert_neutral(&image, node, symbol, false, 1.0);
            assert!(!view.isAccessibilityElement(), "{symbol:?} is decoration");

            // Retina: the picture follows the backing scale of the window its view is in.
            let window = retina_window(mtm);
            window.contentView().expect("content").addSubview(&view);
            assert_neutral(&image, node, symbol, false, 2.0);
        }
    }

    /// In a right-to-left view the disclosure arrow is the neutral mirrored raster.
    fn a_right_to_left_view_draws_the_mirrored_symbol(mtm: MainThreadMarker) {
        use objc2_app_kit::{NSImageView, NSStackView, NSUserInterfaceLayoutDirection};
        use tessera_ui::toolkit::component::Symbol;
        use tessera_ui::toolkit::realize::resolve_tree;

        let page = NodeId::root(Surface::Preferences).child("page");
        let id = page.child("sign");
        let tree = |symbol| {
            Tree::new(
                TreeNode::new(page.clone(), NodeKind::Group).with_child(
                    TreeNode::new(id.clone(), NodeKind::Diagram)
                        .with_symbol(symbol)
                        .with_decorative(true),
                ),
            )
            .expect("tree")
        };
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree(Symbol::Copy), "en");
        let view = record(&realizer, &id)
            .object
            .expect("stack")
            .downcast_ref::<NSStackView>()
            .expect("stack")
            .arrangedSubviews()
            .objectAtIndex(0)
            .downcast::<NSImageView>()
            .expect("image view");
        view.setUserInterfaceLayoutDirection(NSUserInterfaceLayoutDirection::RightToLeft);
        let tree = tree(Symbol::Disclosure);
        realize(&mut realizer, &tree, "en");
        let nodes = resolve_tree(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
            false,
        )
        .expect("resolves");
        let node = nodes.iter().find(|node| node.id == id).expect("the node");
        let image = view.image().expect("a picture");
        assert_neutral(&image, node, Symbol::Disclosure, true, 1.0);
    }

    /// A symbol button keeps the name its node gives it; the picture adds none of its own.
    fn a_symbol_button_keeps_its_accessible_name(mtm: MainThreadMarker) {
        use tessera_ui::toolkit::component::Symbol;

        let page = NodeId::root(Surface::Preferences).child("page");
        let id = page.child("remove");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(id.clone(), NodeKind::Button)
                    .with_symbol(Symbol::Remove)
                    .with_accessible_name(TextRef::verbatim("Remove Firefox")),
            ),
        )
        .expect("tree");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let object = record(&realizer, &id).object.expect("a button");
        let button = object.downcast_ref::<NSButton>().expect("a button");
        assert!(button.image().is_some(), "the symbol is drawn");
        assert_eq!(
            button.accessibilityLabel().expect("a name").to_string(),
            "Remove Firefox"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let cases: [Case; 18] = [
            (
                "every_symbol_node_draws_the_neutral_picture",
                every_symbol_node_draws_the_neutral_picture,
            ),
            (
                "a_right_to_left_view_draws_the_mirrored_symbol",
                a_right_to_left_view_draws_the_mirrored_symbol,
            ),
            (
                "a_symbol_button_keeps_its_accessible_name",
                a_symbol_button_keeps_its_accessible_name,
            ),
            (
                "icon_tile_wraps_a_tinted_image",
                icon_tile_wraps_a_tinted_image,
            ),
            (
                "choice_item_announces_its_full_name",
                choice_item_announces_its_full_name,
            ),
            (
                "a_language_switch_changes_the_text_and_keeps_the_native_object",
                a_language_switch_changes_the_text_and_keeps_the_native_object,
            ),
            (
                "a_card_is_drawn_with_the_card_values",
                a_card_is_drawn_with_the_card_values,
            ),
            (
                "a_window_peer_presents_and_closes",
                a_window_peer_presents_and_closes,
            ),
            ("the_title_of_a_card_is_drawn", the_title_of_a_card_is_drawn),
            (
                "a_radio_takes_the_height_of_the_role_its_node_names",
                a_radio_takes_the_height_of_the_role_its_node_names,
            ),
            (
                "a_menu_button_draws_the_button_face",
                a_menu_button_draws_the_button_face,
            ),
            (
                "a_menu_button_is_as_wide_as_the_core_declares",
                a_menu_button_is_as_wide_as_the_core_declares,
            ),
            (
                "a_dialog_peer_reports_whether_it_is_open",
                a_dialog_peer_reports_whether_it_is_open,
            ),
            (
                "a_group_is_realized_framed_or_bare_as_the_node_declares_it",
                a_group_is_realized_framed_or_bare_as_the_node_declares_it,
            ),
            (
                "a_dialog_peer_takes_its_window_from_the_behavior_the_node_carries",
                a_dialog_peer_takes_its_window_from_the_behavior_the_node_carries,
            ),
            (
                "escape_and_return_in_a_question_press_the_buttons_the_node_names",
                escape_and_return_in_a_question_press_the_buttons_the_node_names,
            ),
            (
                "a_button_and_an_unchecked_box_draw_the_control_face",
                a_button_and_an_unchecked_box_draw_the_control_face,
            ),
            (
                "a_disabled_control_shows_the_reason_the_core_gives_as_its_tooltip",
                a_disabled_control_shows_the_reason_the_core_gives_as_its_tooltip,
            ),
        ];
        // Cases that present a window or a dialog.
        const SHOWN: &[&str] = &[
            "a_window_peer_presents_and_closes",
            "a_dialog_peer_reports_whether_it_is_open",
            "a_dialog_peer_takes_its_window_from_the_behavior_the_node_carries",
        ];
        let failed = cases
            .into_iter()
            .filter(|(name, case)| {
                let passed = if SHOWN.contains(name) {
                    crate::common::run_shown_case(mtm, name, || case(mtm))
                } else {
                    run_case(mtm, name, || case(mtm))
                };
                !passed
            })
            .count();
        assert_eq!(failed, 0, "{failed} case(s) failed");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
