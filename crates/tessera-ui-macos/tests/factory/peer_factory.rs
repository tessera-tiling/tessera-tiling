// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit factory realizes the reference trees of `tessera-ui` as conformance: one native peer
//! per node, of the class the profile names, kept (not rebuilt) when the tree changes around it.
//!
#![doc = include_str!("harness.md")]
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("peer_factory_support_1.rs");
    include!("peer_factory_support_2.rs");

    fn every_reference_node_has_a_peer_of_its_profile_class(mtm: MainThreadMarker) {
        for tree in reference_trees() {
            let mut realizer = realizer(mtm);
            realize(&mut realizer, &tree, "en");

            let made: Vec<_> = realizer
                .factory()
                .peers()
                .into_iter()
                .map(|record| (record.id.clone(), record.kind, record))
                .collect();
            let nodes: Vec<_> = tree
                .realized_nodes(false)
                .map(|node| (&node.id, node.kind))
                .collect();
            assert_eq!(
                made.iter()
                    .map(|(id, kind, _)| (id, *kind))
                    .collect::<Vec<_>>(),
                nodes,
                "one peer per node, in tree order"
            );
            for (id, kind, record) in &made {
                let role = AppKitProfile::role_at(&RoleSite::of_tree(
                    tree.get(id).expect("the peer has a node"),
                    None,
                ));
                assert_eq!(record.role, role, "{id}");
                // A preview that declares no frame is a card its own nodes draw: a stack.
                let framed = *kind != NodeKind::Preview
                    || tree.get(id).is_some_and(|node| node.preview.is_some());
                match &record.object {
                    Some(object) if !framed => {
                        assert!(is_kind_of(object, "NSStackView"), "{id}: not a stack");
                    }
                    Some(object) => {
                        assert!(is_kind_of(object, role.class), "{id}: not a {}", role.class);
                        assert_eq!(
                            record.ax_role.as_deref(),
                            Some(role.ax_role.as_ax_str()),
                            "{id} ({kind:?}) reports another accessibility role than {role:?}"
                        );
                    }
                    None => assert!(is_backend(*kind), "{id} has no native object"),
                }
            }
        }
    }

    fn the_realized_preferences_tree_conforms_to_the_tree_it_declared(mtm: MainThreadMarker) {
        use tessera_ui_test_support::conformance::{
            assert_names_follow_tree, assert_peers_conform, assert_tolerance_ratchet,
        };
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.root().id == shell_window_id())
            .expect("the preferences reference tree");
        let inventory = window_inventory(mtm, &tree);
        assert_tolerance_ratchet("tessera-ui-macos", &inventory);
        assert_peers_conform::<AppKitProfile>(&tree, &AppKitTable, &inventory);
        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        assert_names_follow_tree(
            "tessera-ui-macos",
            &poisoned,
            &window_inventory(mtm, &poisoned),
        );
    }

    /// The window of every section, with its page as the core builds it, conforms: one peer per
    /// node, of the profile's role, named by the catalog and placed where the resolver says.
    fn every_preferences_page_conforms_to_the_tree_it_declared(mtm: MainThreadMarker) {
        use tessera_ui_test_support::conformance::peer_violations;
        // The core knows the platform accent the way the runtime gives it: through the port.
        tessera_ui::system_appearance::follow_system_appearance(std::rc::Rc::new(
            tessera_ui_macos::MacSystemAppearance,
        ));
        let mut violations = Vec::new();
        for section in SectionId::all().iter().copied() {
            let tree = crate::pages::window_with_page(section);
            let inventory = window_inventory(mtm, &tree);
            violations.extend(
                peer_violations::<AppKitProfile>(&tree, &AppKitTable, &inventory)
                    .into_iter()
                    .map(|violation| format!("{section:?}: {violation}")),
            );
        }
        assert!(
            violations.is_empty(),
            "native peers do not conform:\n{}",
            violations.join("\n")
        );
    }

    /// `page` realized in a window of its size and scheme, in the form its room declares.
    fn swept_window(
        mtm: MainThreadMarker,
        page: &tessera_ui_test_support::conformance::SweptPage,
    ) -> (Realizer<AppKitFactory>, Retained<NSWindow>) {
        use objc2_app_kit::{
            NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        };
        use objc2_foundation::NSSize;
        use tessera_ui::toolkit::names::ColorScheme;
        let mut realizer = realizer(mtm);
        // The narrow room realizes the compact form, as the window does live.
        realizer.set_compact(page.viewport.compact);
        realize(&mut realizer, &page.tree, "en");
        let window: Retained<NSWindow> = realizer
            .factory()
            .peers()
            .iter()
            .find(|record| record.id == page.tree.root().id)
            .and_then(|record| record.object.as_ref())
            .and_then(|object| object.downcast_ref::<NSWindow>().map(Retained::from))
            .expect("the preferences window");
        // SAFETY: the appearance name statics are valid on macOS.
        let name = unsafe {
            match page.scheme {
                ColorScheme::Light => NSAppearanceNameAqua,
                ColorScheme::Dark => NSAppearanceNameDarkAqua,
            }
        };
        window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        window.setContentSize(NSSize::new(
            f64::from(page.viewport.size.width),
            f64::from(page.viewport.size.height),
        ));
        (realizer, window)
    }

    /// The window list of the Areas page at the narrowest swept width stacks its head, the title
    /// over the search field, in the order the core declares.
    fn the_compact_window_list_head_stacks_the_title_over_the_search(mtm: MainThreadMarker) {
        use tessera_ui::preferences::navigation::SectionId;
        use tessera_ui_test_support::conformance::{PeerInventory, sweep};
        let page = sweep::<AppKitProfile>(tessera_ui::Platform::MacOs)
            .find(|page| page.section == SectionId::Session && page.viewport.compact)
            .expect("the sweep has the compact Areas page");
        let (realizer, window) = swept_window(mtm, &page);
        let inventory = realized_inventory(&realizer, &page.tree);
        let head = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .keyed("page", "session")
            .child("head");
        let rect = |id: NodeId| inventory.peer(&id).expect("a placed part of the head").rect;
        let (title, search) = (rect(head.child("title")), rect(head.child("search")));
        window.close();
        assert!(
            title.y + title.height <= search.y,
            "the title {title:?} stands over the search field {search:?}"
        );
    }

    /// Every swept page, realized in a window of the swept size and scheme, keeps the layout
    /// invariants and the reading order the tree declares.
    fn every_swept_page_keeps_the_layout_invariants(mtm: MainThreadMarker) {
        use tessera_ui_test_support::conformance::{
            dump_swept_page, layout_violations, order_violations, sweep,
        };
        let mut violations = Vec::new();
        for page in sweep::<AppKitProfile>(tessera_ui::Platform::MacOs) {
            let (realizer, window) = swept_window(mtm, &page);
            let mut inventory = realized_inventory(&realizer, &page.tree);
            // The window keeps the width the core declares, but the page is realized in the
            // form the sweep solved it in, so its compact rows stack as the core stacks them.
            inventory.viewport.compact = page.viewport.compact;
            // The window keeps the width the core declares for it, whatever the sweep asks.
            let place = format!(
                "{:?} at {} ({:?})",
                page.section, inventory.viewport.size.width, page.scheme
            );
            violations.extend(
                layout_violations::<AppKitProfile>(&page.tree, &AppKitTable, &inventory)
                    .into_iter()
                    .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
                    .chain(tessera_ui_test_support::conformance::drawn_violations(
                        &page.tree,
                        &AppKitTable,
                        &inventory,
                    ))
                    .chain(order_violations(&page.tree, &inventory))
                    .map(|violation| format!("{place}: {violation}")),
            );
            dump_swept_page("macos", &page, &page.tree, &inventory);
            window.close();
        }
        assert!(
            violations.is_empty(),
            "the realized pages break the layout invariants:\n{}",
            violations.join("\n")
        );
    }

    /// A window patched from one page to the next shows what a window built for the second page
    /// shows: the same peers with the same role, name, state and place.
    fn a_page_patched_through_each_transition_shows_what_a_fresh_one_shows(mtm: MainThreadMarker) {
        use objc2_foundation::NSSize;
        use tessera_ui_test_support::conformance::{assert_patched_equals_fresh, transitions};
        assert_patched_equals_fresh(&transitions::<AppKitProfile>(), |pages| {
            let mut realizer = realizer(mtm);
            let mut window = None;
            for page in pages {
                realize(&mut realizer, &page.tree, "en");
                let shell: Retained<NSWindow> = realizer
                    .factory()
                    .peers()
                    .iter()
                    .find(|record| record.id == shell_window_id())
                    .and_then(|record| record.object.as_ref())
                    .and_then(|object| object.downcast_ref::<NSWindow>().map(Retained::from))
                    .expect("the preferences window");
                shell.setContentSize(NSSize::new(
                    f64::from(page.viewport.size.width),
                    f64::from(page.viewport.size.height),
                ));
                window = Some(shell);
            }
            let last = pages.last().expect("a page");
            let inventory = realized_inventory(&realizer, &last.tree);
            window.expect("the preferences window").close();
            inventory
        });
    }

    /// The box-only limit of the small-window rule shows each text typed into it as the core
    /// declares it: the value it took, or the text it kept as a draft. The page conforms with
    /// each as it does with the value it opened with.
    fn a_box_only_number_shows_the_draft_the_core_keeps(mtm: MainThreadMarker) {
        use std::collections::HashSet;

        use tessera_ui::preferences::pages::rules::RulesPageState;
        use tessera_ui::preferences::{OpenWindows, RulesState};
        use tessera_ui::view_model::UiModel;
        use tessera_ui_test_support::conformance::peer_violations;

        let mut model = UiModel::for_locale("en").preferences;
        model.drawn = DrawnValues::for_design(Design::MacOs);
        let rules = RulesState::new(
            model.clone(),
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let mut page = Rig::new(
            RulesPageState::new(shell_window_id(), rules, Box::new(move || model.clone())),
            |_| Ok(()),
        );
        let window = crate::pages::window_with_page(SectionId::Rules);
        let violations = |tree: &Tree, inventory: &crate::common::Inventory| -> HashSet<String> {
            peer_violations::<AppKitProfile>(tree, &AppKitTable, inventory)
                .into_iter()
                .collect()
        };
        let opened = with_page(&window, page.tree().root());
        let before = violations(&opened, &window_inventory(mtm, &opened));
        let threshold = page
            .tree()
            .root()
            .id
            .child("others")
            .child("card")
            .child("small-windows")
            .child("threshold");
        assert!(
            opened.get(&threshold).is_some_and(|node| node.box_only),
            "the small-window limit is a box-only number"
        );
        let past = (u64::from(u32::MAX) + 1).to_string();
        let above = (SMALL_WINDOW_SIZE_MAX + 1).to_string();
        // A text that is no number, a number in the range, one past its top and one past `u32`.
        for (typed, draft) in [
            ("abc", true),
            ("640", false),
            (above.as_str(), true),
            (past.as_str(), true),
        ] {
            let (mut realizer, heard) = listening(mtm);
            realize(&mut realizer, &with_page(&window, page.tree().root()), "en");
            let field = record(&realizer, &threshold)
                .object
                .expect("a box-only number has its box")
                .downcast::<NSTextField>()
                .expect("the box is a text field");
            type_in(&field, typed);
            let events = heard.take();
            let [UiEvent::Control { node, input }] = events.as_slice() else {
                panic!("{typed}: one control event, not {events:?}");
            };
            page.on_event(node, input.clone());
            let tree = with_page(&window, page.tree().root());
            realize(&mut realizer, &tree, "en");
            let NodeState::Number(number) = &tree.get(&threshold).expect("the limit").state else {
                panic!("{typed}: the limit carries its number");
            };
            assert_eq!(number.draft.is_some(), draft, "{typed}");
            assert_eq!(
                field.stringValue().to_string(),
                number.shown_text(),
                "{typed}"
            );
            let after = violations(&tree, &realized_inventory(&realizer, &tree));
            assert_eq!(
                after, before,
                "{typed}: the box with it conforms as with the value"
            );
        }
    }

    fn containers_are_stacks_built_from_the_structure_names(mtm: MainThreadMarker) {
        let table = AppKitTable;
        let mut checked = 0;
        for tree in reference_trees() {
            let mut realizer = realizer(mtm);
            realize(&mut realizer, &tree, "en");
            for node in tree.realized_nodes(false) {
                let object = record(&realizer, &node.id).object;
                let Some(stack) = object
                    .as_ref()
                    .and_then(|object| object.downcast_ref::<NSStackView>())
                else {
                    continue;
                };
                let expected = match node.layout.axis {
                    Axis::Vertical => NSUserInterfaceLayoutOrientation::Vertical,
                    Axis::Horizontal => NSUserInterfaceLayoutOrientation::Horizontal,
                };
                assert_eq!(stack.orientation(), expected, "{}", node.id);
                // The pill of a toast is the drawn values of its own, not the structure names.
                let (gap, pad) = if node.kind == NodeKind::Toast {
                    let toast = DrawnValues::DEFAULT.toast;
                    (f64::from(toast.gap), f64::from(toast.padding_block))
                } else {
                    // What the core resolves for the node: the drawn look's box and the row's
                    // own padding, not only the names the layout declares.
                    let hint = container_hints(node, false, &DrawnValues::DEFAULT);
                    let pad = match hint.pad.filter(|_| node.kind != NodeKind::Card) {
                        None | Some(Inset::Start(_)) => 0,
                        // The page keeps the prototype's block padding on top, not the wider
                        // side space.
                        Some(Inset::Space(_)) if node.kind == NodeKind::Page => {
                            table.shell_frame(ShellFrame::PageBlock)
                        }
                        Some(Inset::Space(name)) => table.spacing(name),
                        Some(Inset::Metric(name)) => table.metric(name),
                        Some(Inset::Drawn { block, top, .. }) => block + top,
                    };
                    (
                        hint.drawn_gap.map_or_else(
                            || hint.gap.map_or(0.0, |name| f64::from(table.spacing(name))),
                            f64::from,
                        ),
                        f64::from(pad),
                    )
                };
                assert_eq!(stack.spacing(), gap, "{}", node.id);
                assert_eq!(stack.edgeInsets().top, pad, "{}", node.id);
                checked += 1;
            }
        }
        assert!(checked > 0, "the reference trees hold stacks");
    }

    fn the_sidebar_is_a_table_whose_rows_are_the_nav_items(mtm: MainThreadMarker) {
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.nodes().any(|node| node.kind == NodeKind::NavItem))
            .expect("a reference tree has a sidebar");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");

        let list = tree.get(&list_id()).expect("the list of the sidebar");
        // Every child of the list is a row: the nav items, the captions and the line.
        let rows = list.children.len();
        let object = record(&realizer, &list.id).object.expect("a table");
        let table = object
            .downcast_ref::<NSTableView>()
            .expect("an NSTableView");
        assert_eq!(
            table.numberOfRows(),
            isize::try_from(rows).expect("a few rows")
        );
        assert!(is_kind_of(&object, AppKitProfile::sidebar_role().class));
    }

    fn the_shell_window_opens_at_the_preferences_size_as_a_split_view(mtm: MainThreadMarker) {
        let (_realizer, window, split) = realized_shell(mtm);
        let spec = WindowSpec::PREFERENCES;

        let items: Vec<_> = split.splitViewItems().iter().collect();
        assert_eq!(items.len(), 2, "the sidebar and the detail column");
        assert_eq!(items[0].behavior(), NSSplitViewItemBehavior::Sidebar);
        assert_eq!(
            items[0].minimumThickness(),
            f64::from(AppKitTable.metric(Measure::SidebarWidth))
        );
        let least = window.contentMinSize();
        assert_eq!(least.height, f64::from(spec.min_height()));
        assert!(least.width > 0.0 && least.width <= f64::from(spec.width()));
        assert_eq!(
            window.contentMaxSize().width,
            least.width,
            "the width is fixed"
        );
        let content = window.contentRectForFrameRect(window.frame()).size;
        assert!((content.width - least.width).abs() < 0.5, "{content:?}");
        assert!(
            content.height >= least.height && content.height <= f64::from(spec.height()),
            "{content:?}"
        );
    }

    fn the_sidebar_is_a_column_with_the_search_above_the_rows(mtm: MainThreadMarker) {
        let (realizer, _window, split) = realized_shell(mtm);
        let sidebar = shell_window_id().child("sidebar");
        let table = record(&realizer, &list_id()).object.expect("a table");
        let table = table.downcast_ref::<NSTableView>().expect("an NSTableView");
        let scroll = table.enclosingScrollView().expect("the rows scroll");
        // SAFETY: reading the superview of a view is always valid.
        let column = unsafe { scroll.superview() }.expect("the scroll sits in the column");
        let column = column.downcast_ref::<NSStackView>().expect("a stack");
        assert_eq!(
            column.orientation(),
            NSUserInterfaceLayoutOrientation::Vertical
        );

        let arranged: Vec<_> = column.arrangedSubviews().iter().collect();
        assert_eq!(arranged.len(), 2, "the search, then the list");
        assert!(std::ptr::eq(&*arranged[1], &**scroll), "the rows come last");
        let search = record(&realizer, &sidebar.child("search"))
            .object
            .expect("a search field");
        let search = search.downcast_ref::<NSView>().expect("a view");
        assert!(
            search.isDescendantOf(&arranged[0]),
            "the search is above the rows"
        );
        assert!(
            !search.isDescendantOf(&scroll),
            "the search stays in place while the list scrolls"
        );

        let side = split
            .splitViewItems()
            .iter()
            .next()
            .expect("the sidebar item");
        assert!(
            column.isDescendantOf(&side.viewController(mtm).view()),
            "the column is the sidebar item's"
        );
    }

    fn the_nav_rows_carry_the_symbol_of_their_section(mtm: MainThreadMarker) {
        let (realizer, _window, _split) = realized_shell(mtm);
        let table = record(&realizer, &list_id()).object.expect("a table");
        let table = table.downcast_ref::<NSTableView>().expect("an NSTableView");
        // The table holds the pages and the captions of their groups, a row each; the page rows
        // are the ones that carry a symbol, in the order of the sections.
        let cells: Vec<_> = (0..table.numberOfRows())
            .map(|row| {
                table
                    .viewAtColumn_row_makeIfNecessary(0, row, true)
                    .and_then(|view| view.downcast::<NSTableCellView>().ok())
                    .expect("a row is a cell")
            })
            .collect();
        // SAFETY: reading the image view of a cell is always valid.
        let pages: Vec<_> = cells
            .iter()
            .filter(|cell| unsafe { cell.imageView() }.is_some())
            .collect();
        assert_eq!(pages.len(), SectionId::all().len());
        assert!(
            cells.len() > pages.len(),
            "the groups have their captions as rows"
        );
        let icon_of = |section: SectionId| {
            let row = SectionId::all()
                .iter()
                .position(|own| *own == section)
                .expect("a section of the table");
            // SAFETY: reading the image view of a cell is always valid.
            let icon = unsafe { pages[row].imageView() }.expect("a page row has its symbol");
            icon.image().expect("the symbol is set")
        };
        for section in SectionId::all().iter().copied() {
            icon_of(section);
        }
        // The glyph names are the AppKit table's own (`nav_symbol`): the core names only the glyph,
        // the SF Symbol is this backend's choice, so the test pins it.
        for (section, name) in [
            (SectionId::Session, "square.grid.2x2"),
            (SectionId::Spacing, "viewfinder"),
            (SectionId::Application, "sun.max"),
        ] {
            assert_eq!(
                icon_of(section).TIFFRepresentation(),
                symbol(name).TIFFRepresentation(),
                "{section:?} is drawn as {name}"
            );
        }
    }

    /// The height of a nav row and the width of its icon are the table's; the height of the
    /// icon is the source list's own (the system sizes the symbol of a row).
    fn a_nav_row_is_as_tall_and_its_icon_as_wide_as_the_table_says(mtm: MainThreadMarker) {
        let (realizer, _window, _split) = realized_shell(mtm);
        let table = record(&realizer, &list_id()).object.expect("a table");
        let table = table.downcast_ref::<NSTableView>().expect("an NSTableView");
        // Row 0 is the caption of the first group; the first page row follows it.
        let cell = table
            .viewAtColumn_row_makeIfNecessary(0, 1, true)
            .and_then(|view| view.downcast::<NSTableCellView>().ok())
            .expect("a row is a cell");
        cell.layoutSubtreeIfNeeded();

        let row = f64::from(AppKitTable.metric(Measure::NavRowHeight));
        let icon = f64::from(AppKitTable.metric(Measure::NavIconSize));
        assert!(cell.frame().size.height >= row, "{:?}", cell.frame());
        // SAFETY: reading the image view of a cell is always valid.
        let image = unsafe { cell.imageView() }.expect("a page row has its symbol");
        assert_eq!(image.frame().size.width, icon);
    }

    fn the_views_follow_the_tree_without_being_rebuilt(mtm: MainThreadMarker) {
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("page");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &switches(&["a", "b", "c"]), "en");
        let first = arranged(&realizer, &page);
        assert_eq!(first.len(), 3);
        let made = realizer.factory().peers().len();

        realize(&mut realizer, &switches(&["c", "a"]), "en");
        let second = arranged(&realizer, &page);
        assert_eq!(
            realizer.factory().peers().len(),
            made - 1,
            "the removed peer leaves the live records"
        );
        assert_eq!(second.len(), 2);
        assert_eq!(
            &*second[0] as *const NSView, &*first[2] as *const NSView,
            "c moved first"
        );
        assert_eq!(
            &*second[1] as *const NSView, &*first[0] as *const NSView,
            "a kept its view"
        );
        // SAFETY: reading the superview of a view is always valid.
        assert!(unsafe { first[1].superview() }.is_none(), "b left the page");
    }

    fn monitor_topology_image_tracks_monitor_count_and_proportions(mtm: MainThreadMarker) {
        use tessera_ui::toolkit::component::{MonitorRect, MonitorTopology, PreviewFrame};

        fn tree(scope: &NodeId, monitors: Vec<MonitorRect>) -> Tree {
            let topology = MonitorTopology { monitors };
            let children = topology
                .monitors
                .iter()
                .map(|monitor| {
                    TreeNode::new(
                        scope.keyed("monitor", monitor.id.to_string()),
                        NodeKind::Chip,
                    )
                    .with_text(TextRef::verbatim(monitor.name.clone()))
                })
                .collect::<Vec<_>>();
            Tree::new(
                TreeNode::new(scope.clone(), NodeKind::Group)
                    .with_preview(PreviewFrame::monitor_topology(topology.aspect()))
                    .with_monitor_topology(topology)
                    .with_children(children),
            )
            .expect("a monitor topology tree")
        }

        let scope = NodeId::root(Surface::Preferences).child("monitor-scope");
        let mut realizer = realizer(mtm);
        realize(
            &mut realizer,
            &tree(
                &scope,
                vec![
                    MonitorRect {
                        id: 1,
                        name: "Left".into(),
                        connector: None,
                        x: 0,
                        y: 0,
                        width: 100,
                        height: 100,
                        active: true,
                        focused: true,
                    },
                    MonitorRect {
                        id: 2,
                        name: "Right".into(),
                        connector: None,
                        x: 100,
                        y: 0,
                        width: 300,
                        height: 100,
                        active: false,
                        focused: false,
                    },
                ],
            ),
            "en",
        );
        let parts = arranged(&realizer, &scope);
        assert_eq!(parts.len(), 2, "picture and child stack");
        let picture = parts[0]
            .downcast_ref::<NSImageView>()
            .expect("monitor topology picture");
        let child_stack = parts[1]
            .downcast_ref::<NSStackView>()
            .expect("monitor topology children");
        assert_eq!(child_stack.arrangedSubviews().len(), 2);
        let first_image = crate::common::paint_offscreen(picture);
        let first_pixels = tessera_ui_test_support::macos::thumbnail::pixels(&first_image);

        realize(
            &mut realizer,
            &tree(
                &scope,
                vec![
                    MonitorRect {
                        id: 1,
                        name: "Left".into(),
                        connector: None,
                        x: 0,
                        y: 0,
                        width: 100,
                        height: 100,
                        active: true,
                        focused: true,
                    },
                    MonitorRect {
                        id: 2,
                        name: "Middle".into(),
                        connector: None,
                        x: 100,
                        y: 0,
                        width: 100,
                        height: 100,
                        active: false,
                        focused: false,
                    },
                    MonitorRect {
                        id: 3,
                        name: "Right".into(),
                        connector: None,
                        x: 200,
                        y: 0,
                        width: 200,
                        height: 100,
                        active: false,
                        focused: false,
                    },
                ],
            ),
            "en",
        );
        let updated = arranged(&realizer, &scope);
        assert_eq!(updated.len(), 2);
        assert!(
            std::ptr::eq(&*parts[0], &*updated[0]),
            "picture peer is reused"
        );
        let child_stack = updated[1]
            .downcast_ref::<NSStackView>()
            .expect("monitor topology children");
        assert_eq!(child_stack.arrangedSubviews().len(), 3);
        crate::common::wait_until("changed proportional boundary is redrawn", || {
            picture.image().is_some_and(|image| {
                tessera_ui_test_support::macos::thumbnail::pixels(&image) != first_pixels
            })
        });
        let updated_image = picture.image().expect("updated monitor topology");
        let size = updated_image.size();
        assert_eq!(size.width, 1000.0);
        let updated_pixels = tessera_ui_test_support::macos::thumbnail::pixels(&updated_image);
        assert_ne!(
            first_pixels[125 * 1000 + 500],
            updated_pixels[125 * 1000 + 500],
            "changed proportional boundary is redrawn"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let cases: [Case; 15] = [
            (
                "the_compact_window_list_head_stacks_the_title_over_the_search",
                the_compact_window_list_head_stacks_the_title_over_the_search,
            ),
            (
                "every_swept_page_keeps_the_layout_invariants",
                every_swept_page_keeps_the_layout_invariants,
            ),
            (
                "a_page_patched_through_each_transition_shows_what_a_fresh_one_shows",
                a_page_patched_through_each_transition_shows_what_a_fresh_one_shows,
            ),
            (
                "every_reference_node_has_a_peer_of_its_profile_class",
                every_reference_node_has_a_peer_of_its_profile_class,
            ),
            (
                "containers_are_stacks_built_from_the_structure_names",
                containers_are_stacks_built_from_the_structure_names,
            ),
            (
                "the_sidebar_is_a_table_whose_rows_are_the_nav_items",
                the_sidebar_is_a_table_whose_rows_are_the_nav_items,
            ),
            (
                "the_views_follow_the_tree_without_being_rebuilt",
                the_views_follow_the_tree_without_being_rebuilt,
            ),
            (
                "monitor_topology_image_tracks_monitor_count_and_proportions",
                monitor_topology_image_tracks_monitor_count_and_proportions,
            ),
            (
                "the_shell_window_opens_at_the_preferences_size_as_a_split_view",
                the_shell_window_opens_at_the_preferences_size_as_a_split_view,
            ),
            (
                "the_sidebar_is_a_column_with_the_search_above_the_rows",
                the_sidebar_is_a_column_with_the_search_above_the_rows,
            ),
            (
                "the_nav_rows_carry_the_symbol_of_their_section",
                the_nav_rows_carry_the_symbol_of_their_section,
            ),
            (
                "a_nav_row_is_as_tall_and_its_icon_as_wide_as_the_table_says",
                a_nav_row_is_as_tall_and_its_icon_as_wide_as_the_table_says,
            ),
            (
                "the_realized_preferences_tree_conforms_to_the_tree_it_declared",
                the_realized_preferences_tree_conforms_to_the_tree_it_declared,
            ),
            (
                "every_preferences_page_conforms_to_the_tree_it_declared",
                every_preferences_page_conforms_to_the_tree_it_declared,
            ),
            (
                "a_box_only_number_shows_the_draft_the_core_keeps",
                a_box_only_number_shows_the_draft_the_core_keeps,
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
