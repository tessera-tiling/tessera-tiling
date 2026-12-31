// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::toolkit::component::{NodeState, TextRef};
use tessera_ui::toolkit::layout::Compact;
use tessera_ui::toolkit::realize::{Placement, Realizer};

#[test]
fn dark_pill_rules_are_well_formed_selectors() {
    let css = pill_rules(&DrawnValues::DEFAULT);
    assert!(css.contains(".tessera-dark .tessera-pill-muted {"));
    assert!(!css.contains(".."));
}

/// The dim label of the theme reads too faint for a text as small as a tag on a light card.
#[test]
fn a_muted_tag_is_stronger_in_the_light_scheme() {
    let css = pill_rules(&DrawnValues::DEFAULT);
    for (class, ink) in [
        (".tessera-pill-muted", "@tessera_small_muted"),
        (
            ".tessera-dark .tessera-pill-muted",
            "@tessera_secondary_text",
        ),
    ] {
        let rule = css
            .lines()
            .rfind(|line| line.starts_with(&format!("{class} {{")))
            .expect("the rule of the tag");
        assert!(rule.ends_with(&format!("color: {ink}; }}")), "{rule}");
    }
}

#[test]
fn a_failure_tag_tints_its_ground_and_writes_in_the_ink_of_the_core() {
    let css = pill_rules(&DrawnValues::DEFAULT);
    for (selector, scheme) in [
        (
            ".tessera-pill-failure",
            tessera_ui::toolkit::names::ColorScheme::Light,
        ),
        (
            ".tessera-dark .tessera-pill-failure",
            tessera_ui::toolkit::names::ColorScheme::Dark,
        ),
    ] {
        let ink = TagTone::failure_ink(&crate::preferences::style::GtkThemePalette, scheme);
        let hex = format!("#{:02x}{:02x}{:02x}", ink.red, ink.green, ink.blue);
        let rule = css
            .lines()
            .rfind(|line| line.starts_with(&format!("{selector} {{")))
            .expect("the rule of the failure tag");
        assert!(rule.contains("border-color: transparent;"), "{rule}");
        assert!(
            rule.contains("background-color: alpha(@error_color, 0.16);"),
            "{rule}"
        );
        assert!(rule.ends_with(&format!("color: {hex}; }}")), "{rule}");
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn only_a_tag_that_asks_for_it_takes_the_text_ink() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let root = NodeId::root(TreeSurface::Preferences);
        let tag = |name: &'static str, ink| {
            TreeNode::new(root.child(name), NodeKind::Info)
                .with_text(TextRef::verbatim(name))
                .with_look(Look::Tag(TagTone::Muted))
                .with_layout(LayoutSpec {
                    ink,
                    ..LayoutSpec::of(NodeKind::Info)
                })
        };
        let tree = Tree::new(
            TreeNode::new(root.clone(), NodeKind::Group)
                .with_child(tag("muted", None))
                .with_child(tag("status", Some(Color::Text))),
        )
        .expect("unique ids");
        let mut realizer = Realizer::new(GtkFactory::new(
            &test_app(),
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        for (name, asks) in [("muted", false), ("status", true)] {
            let label = realizer.factory().native(&root.child(name)).expect("a tag");
            assert_eq!(label.has_css_class("tessera-pill-ink"), asks, "{name}");
        }
    });
}

#[test]
fn the_desktop_button_layout_loses_only_its_icon_button() {
    assert_eq!(
        without_icon_button("icon,menu:minimize,maximize,close"),
        "menu:minimize,maximize,close"
    );
    assert_eq!(without_icon_button("appmenu:close"), "appmenu:close");
    assert_eq!(without_icon_button(":close,icon"), ":close");
    assert_eq!(without_icon_button(""), "");
}

fn test_app() -> gtk4::Application {
    gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.PeersFactoryUnit")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

fn line_children(row_widget: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let line = row_widget
        .first_child()
        .and_downcast::<gtk4::Box>()
        .expect("list row starts with its line box");
    let mut children = Vec::new();
    let mut next = line.first_child();
    while let Some(child) = next {
        next = child.next_sibling();
        children.push(child);
    }
    children
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn list_row_places_before_title_diagram_before_the_title_label() {
    if !crate::preferences::display_available(
        "list_row_places_before_title_diagram_before_the_title_label",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = test_app();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let page = NodeId::root(TreeSurface::Preferences).child("page");
        let row_id = page.keyed("row", "mouse.focus-follows-mouse");
        let diagram_id = row_id.child("diagram");
        let control_id = row_id.child("control");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(row_id.clone(), NodeKind::ListRow)
                    .with_text(TextRef::new(
                        tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE,
                    ))
                    .with_child(
                        TreeNode::new(control_id.clone(), NodeKind::Switch)
                            .with_text(TextRef::new(
                                tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE,
                            ))
                            .with_state(NodeState::Checked(false)),
                    )
                    .with_child(
                        TreeNode::new(diagram_id.clone(), NodeKind::Diagram)
                            .with_text(TextRef::new(
                                tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE,
                            ))
                            .with_diagram(RowDiagram::FocusFollowsPointer.geometry())
                            .with_layout(LayoutSpec {
                                compact: Compact::Hide,
                                before_title: true,
                                ..LayoutSpec::of(NodeKind::Diagram)
                            }),
                    ),
            ),
        )
        .expect("unique ids");

        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");

        let row_widget = realizer.factory().native(&row_id).expect("row peer");
        let children = line_children(&row_widget);
        assert_eq!(
            children.len(),
            3,
            "line holds diagram, title, and control flow"
        );
        assert!(
            children[0].is::<gtk4::DrawingArea>(),
            "before_title diagram sits first"
        );
        assert!(
            children[1]
                .downcast_ref::<gtk4::Box>()
                .and_then(|texts| texts.first_child())
                .is_some_and(|w| w.is::<gtk4::Label>()),
            "row title sits after the before_title diagram"
        );
        assert!(
            children[2].is::<gtk4::Box>(),
            "control flow sits after the title"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn sidebar_applies_core_sidebar_width_floor_and_max_percent_cap() {
    use tessera_ui::toolkit::names::ControlSize;

    if !crate::preferences::display_available(
        "sidebar_applies_core_sidebar_width_floor_and_max_percent_cap",
    ) {
        return;
    }
    struct CustomSidebarTable;
    impl TranslationTable for CustomSidebarTable {
        fn spacing(&self, name: Spacing) -> u32 {
            GnomeHig.spacing(name)
        }
        fn control_size(&self, name: ControlSize) -> u32 {
            GnomeHig.control_size(name)
        }
        fn text(&self, name: Text) -> u32 {
            GnomeHig.text(name)
        }
        fn metric(&self, name: Measure) -> u32 {
            match name {
                Measure::SidebarWidth => 150,
                Measure::SidebarMaxPercent => 120,
                _ => GnomeHig.metric(name),
            }
        }

        fn rule_row_step(&self) -> u32 {
            self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
                + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
        }
        fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
            false
        }
        fn row_cards(&self) -> bool {
            false
        }
        fn page_head_in_list(&self) -> bool {
            true
        }
        fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
            match role {
                tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
                tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                    self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
                }
                tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
                | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
            }
        }
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = test_app();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let window_id = NodeId::root(TreeSurface::Preferences).child("window");
        let sidebar_id = window_id.child("sidebar");
        let tree = Tree::new(
            TreeNode::new(window_id, NodeKind::Window)
                .with_child(TreeNode::new(sidebar_id.clone(), NodeKind::Sidebar)),
        )
        .expect("unique ids");

        let factory = GtkFactory::new(&app, Rc::clone(&localizer), Rc::new(|_| {}))
            .with_table(CustomSidebarTable);
        let mut realizer = Realizer::new(factory);
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");

        let sidebar_widget = realizer
            .factory()
            .native(&sidebar_id)
            .expect("sidebar peer");
        let scroller = sidebar_widget
            .first_child()
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("sidebar root holds its width-clamping ScrolledWindow");
        assert!(!scroller.propagates_natural_width());
        assert_eq!(scroller.min_content_width(), 150);
        assert_eq!(scroller.max_content_width(), 180);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unnamed_card_is_an_unfocusable_group_and_cycle_row_is_a_focusable_row() {
    use tessera_ui::toolkit::component::{Look, NodeState, TextRef};

    if !crate::preferences::display_available(
        "unnamed_card_is_an_unfocusable_group_and_cycle_row_is_a_focusable_row",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = test_app();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let window = NodeId::root(TreeSurface::Preferences).child("window");
        let page = window.child("content");
        let plain_card = page.child("container-card");
        let list = page.child("cycle");
        let row_id = list.keyed("card", "tall");
        let identity = page.child("identity-card");
        let nodes = [
            TreeNode::new(plain_card.clone(), NodeKind::Card),
            TreeNode::new(identity.clone(), NodeKind::Card)
                .with_look(Look::Identity)
                .with_accessible_name(TextRef::verbatim("Tessera")),
            TreeNode::new(list, NodeKind::List).with_child(
                TreeNode::new(row_id.clone(), NodeKind::ListRow)
                    .with_look(Look::CycleRow)
                    .with_accessible_name(TextRef::verbatim("1. Tall"))
                    .with_state(NodeState::Checked(true)),
            ),
        ];
        let tree = Tree::new(
            TreeNode::new(window, NodeKind::Window)
                .with_child(TreeNode::new(page, NodeKind::Page).with_children(nodes)),
        )
        .expect("unique ids");
        let events: Rc<RefCell<Vec<UiEvent>>> = Rc::default();
        let sink: EventSink = {
            let events = Rc::clone(&events);
            Rc::new(move |event| events.borrow_mut().push(event))
        };
        let mut realizer = Realizer::new(GtkFactory::new(&app, Rc::clone(&localizer), sink));
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");

        let card_widget = realizer
            .factory()
            .native(&plain_card)
            .expect("container card");
        assert!(!card_widget.is_focusable());
        assert_eq!(card_widget.accessible_role(), gtk4::AccessibleRole::Group);
        let identity_widget = realizer.factory().native(&identity).expect("identity card");
        assert!(
            !identity_widget.is_focusable(),
            "a named card that only holds is no Tab stop"
        );

        let row_widget = realizer.factory().native(&row_id).expect("cycle row");
        assert!(row_widget.is::<gtk4::ListBoxRow>());
        assert!(row_widget.is_focusable());
        assert!(row_widget.has_css_class("tessera-area-current"));
        let release = row_widget
            .observe_controllers()
            .into_iter()
            .flatten()
            .find_map(|controller| controller.downcast::<gtk4::GestureClick>().ok())
            .expect("cycle row carries a click gesture");
        release.emit_by_name::<()>("released", &[&1_i32, &0.0_f64, &0.0_f64]);
        assert!(events.borrow().iter().any(
            |event| matches!(event, UiEvent::Control { node, input: Edit::Press } if *node == row_id)
        ));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_cycle_row_dragged_onto_another_reports_the_drop_and_marks_where_it_lands() {
    use tessera_ui::toolkit::component::Look;

    if !crate::preferences::display_available(
        "a_cycle_row_dragged_onto_another_reports_the_drop_and_marks_where_it_lands",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = test_app();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let window = NodeId::root(TreeSurface::Preferences).child("window");
        let page = window.child("content");
        let list = page.child("cycle");
        let ids: Vec<NodeId> = ["tall", "wide", "grid"]
            .iter()
            .map(|key| list.keyed("card", *key))
            .collect();
        let tree = Tree::new(TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(list, NodeKind::List).with_children(ids.iter().map(|id| {
                    TreeNode::new(id.clone(), NodeKind::ListRow).with_look(Look::CycleRow)
                })),
            ),
        ))
        .expect("unique ids");
        let events: Rc<RefCell<Vec<UiEvent>>> = Rc::default();
        let sink: EventSink = {
            let events = Rc::clone(&events);
            Rc::new(move |event| events.borrow_mut().push(event))
        };
        let mut realizer = Realizer::new(GtkFactory::new(&app, Rc::clone(&localizer), sink));
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let rows: Vec<gtk4::Widget> = ids
            .iter()
            .map(|id| realizer.factory().native(id).expect("cycle row"))
            .collect();
        let controller = |row: &gtk4::Widget, kind: gtk4::glib::Type| {
            row.observe_controllers()
                .into_iter()
                .flatten()
                .find(|controller| controller.type_().is_a(kind))
                .expect("the row carries the controller")
        };
        let dragged = controller(&rows[1], gtk4::DragSource::static_type())
            .emit_by_name::<Option<gtk4::gdk::ContentProvider>>("prepare", &[&0.0_f64, &0.0_f64])
            .expect("the row offers itself to drag");
        // "drop" takes the carried value boxed in a `GValue`.
        let value = gtk4::glib::BoxedValue(
            dragged
                .value(gtk4::glib::BoxedAnyObject::static_type())
                .expect("the drag carries the row"),
        );

        // A row under the pointer shows the line before its drop target has read the carried
        // value, which a native drag loads only after the pointer enters the row.
        controller(&rows[2], gtk4::DropTarget::static_type())
            .emit_by_name::<gtk4::gdk::DragAction>("motion", &[&0.0_f64, &0.0_f64]);
        assert!(
            rows[2].has_css_class(DROP_BELOW),
            "the row under the pointer marks where the dragged row lands"
        );

        // The row above the dragged one marks its top edge; the row below, its bottom edge.
        mark_drop(&rows[0], &rows[1]);
        mark_drop(&rows[2], &rows[1]);
        mark_drop(&rows[1], &rows[1]);
        assert!(rows[0].has_css_class(DROP_ABOVE) && !rows[0].has_css_class(DROP_BELOW));
        assert!(rows[2].has_css_class(DROP_BELOW) && !rows[2].has_css_class(DROP_ABOVE));
        assert!(!rows[1].has_css_class(DROP_ABOVE) && !rows[1].has_css_class(DROP_BELOW));

        let target = controller(&rows[2], gtk4::DropTarget::static_type());
        assert!(target.emit_by_name::<bool>("drop", &[&value, &0.0_f64, &0.0_f64]));
        assert!(
            events.borrow().iter().any(|event| matches!(
                event,
                UiEvent::Drop { node, onto } if *node == ids[1] && *onto == ids[2]
            )),
            "the drop reports the dragged row and the row it lands on"
        );
        assert!(
            !rows[2].has_css_class(DROP_BELOW),
            "the drop clears the line"
        );

        let own = controller(&rows[1], gtk4::DropTarget::static_type());
        let before = events.borrow().len();
        assert!(!own.emit_by_name::<bool>("drop", &[&value, &0.0_f64, &0.0_f64]));
        assert_eq!(
            events.borrow().len(),
            before,
            "a row dropped on itself moves nothing"
        );

        controller(&rows[1], gtk4::DragSource::static_type())
            .emit_by_name::<Option<gtk4::gdk::ContentProvider>>("prepare", &[&0.0_f64, &0.0_f64])
            .expect("the row offers itself to drag again");
        assert!(super::cancel_row_drag(), "a row drag is in progress");
        assert!(
            !target.emit_by_name::<bool>("drop", &[&value, &0.0_f64, &0.0_f64]),
            "a cancelled drag is not dropped"
        );
        assert_eq!(
            events.borrow().len(),
            before,
            "a cancelled drag moves nothing"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_navigation_row_is_at_least_the_table_row_height_whatever_the_font() {
    if !crate::preferences::display_available(
        "a_navigation_row_is_at_least_the_table_row_height_whatever_the_font",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = test_app();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let window_id = NodeId::root(TreeSurface::Preferences).child("window");
        let sidebar_id = window_id.child("sidebar");
        let item_id = sidebar_id.child("nav-item");
        let tree = Tree::new(
            TreeNode::new(window_id, NodeKind::Window).with_child(
                TreeNode::new(sidebar_id, NodeKind::Sidebar).with_child(
                    TreeNode::new(item_id.clone(), NodeKind::NavItem)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_LABEL_GENERAL)),
                ),
            ),
        )
        .expect("unique ids");
        let mut realizer = Realizer::new(
            GtkFactory::new(&app, Rc::clone(&localizer), Rc::new(|_| {})).with_table(GnomeHig),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");

        let row = realizer
            .factory()
            .native(&item_id)
            .expect("navigation row peer");
        let least = i32::try_from(GnomeHig.metric(Measure::NavRowHeight)).expect("fits");
        let height = row.measure(gtk4::Orientation::Vertical, -1).0;
        assert!(
            height >= least,
            "a navigation row is {height} px, under the table's {least} px"
        );
    });
}

#[test]
#[ignore = "live session: requires a display"]
fn icon_tile_centres_an_ignored_glyph() {
    gtk4::test_synced(|| {
        use tessera_ui::toolkit::component::{Look, Symbol};
        use tessera_ui::toolkit::id::Surface;
        gtk4::init().expect("GTK");
        let app = test_app();
        let factory = GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
        let mut realizer = Realizer::new(factory);
        let page = NodeId::root(Surface::Preferences);
        let id = page.child("tile");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(id.clone(), NodeKind::Diagram)
                    .with_look(Look::IconTile)
                    .with_symbol(Symbol::Edit)
                    .with_decorative(true),
            ),
        )
        .expect("tree");
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("realize");
        let tile = realizer.factory().native(&id).expect("tile");
        assert!(tile.has_css_class("tessera-icon-tile"));
        assert_eq!((tile.width_request(), tile.height_request()), (32, 32));
        let icon = tile.last_child().expect("glyph");
        assert_eq!(icon.halign(), gtk4::Align::Center);
        assert_eq!(icon.accessible_role(), gtk4::AccessibleRole::Presentation);
    });
}

/// A text that only pictures what stands beside it (the order number of a profile, the arrow of
/// the swap offer) is not read.
#[test]
#[ignore = "live session: requires a display"]
fn a_decorative_text_is_not_read() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK");
        let page = NodeId::root(TreeSurface::Preferences);
        let text = |name: &str, decorative: bool| {
            TreeNode::new(page.child(name), NodeKind::Info)
                .with_text(TextRef::verbatim(name))
                .with_decorative(decorative)
        };
        let tree = Tree::of(
            TreeNode::new(page.clone(), NodeKind::Page)
                .with_children([text("7", true), text("docked", false)])
                .with_children(
                    [("arrow", true), ("detail", false)].map(|(name, decorative)| {
                        text(name, decorative)
                            .with_drawn_text(tessera_ui::toolkit::names::DrawnText::HudDetail)
                    }),
                ),
        );
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut realizer = Realizer::new(GtkFactory::new(
            &test_app(),
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        for (name, role) in [
            ("7", gtk4::AccessibleRole::Presentation),
            ("docked", gtk4::AccessibleRole::Label),
            ("arrow", gtk4::AccessibleRole::Presentation),
            ("detail", gtk4::AccessibleRole::Label),
        ] {
            let label = realizer.factory().native(&page.child(name)).expect(name);
            assert_eq!(label.accessible_role(), role, "{name}");
        }
    });
}

/// Tab passes the shortcut lines of the first window: a list of plain text has nothing to press.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcut_lines_of_the_first_window_are_no_tab_stops() {
    use tessera_ui::preferences::{PreferencesModel, Welcome, welcome};

    if !crate::preferences::display_available(
        "the_shortcut_lines_of_the_first_window_are_no_tab_stops",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let tree = Tree::of(welcome::tree(&model).expect("the first window"));
        let mut realizer = Realizer::new(GtkFactory::new(
            &test_app(),
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let lines: Vec<_> = tree
            .nodes()
            .filter(|node| node.look == Look::ReadRow)
            .filter_map(|node| realizer.factory().native(&node.id))
            .filter_map(|line| line.ancestor(gtk4::ListBoxRow::static_type()))
            .collect();
        assert_eq!(lines.len(), 5, "the five lines stand in rows");
        for row in lines {
            assert!(!row.is_focusable(), "Tab stops on a line of text");
        }
    });
}

/// Shows `widgets` one under another and lets GTK lay them out.
fn shown_window(widgets: &[gtk4::Widget]) -> gtk4::Window {
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    for widget in widgets {
        column.append(widget);
    }
    let window = gtk4::Window::builder().child(&column).build();
    window.present();
    let context = gtk4::glib::MainContext::default();
    while context.iteration(false) {}
    window
}

/// A button, a wrapping line of text with `copy` in it, and a button.
fn line_between_buttons(copy: Option<(bool, bool)>) -> Tree {
    let root = NodeId::root(TreeSurface::Preferences);
    let line = root.child("line");
    let button = |id: NodeId, text: &str, enabled: bool| {
        TreeNode::new(id, NodeKind::Button)
            .with_text(TextRef::verbatim(text))
            .with_enabled(enabled)
    };
    let mut parts: Vec<_> = ["Alt", "+"]
        .into_iter()
        .map(|text| {
            TreeNode::new(line.child(text), NodeKind::Info).with_text(TextRef::verbatim(text))
        })
        .collect();
    if let Some((first, enabled)) = copy {
        let at = if first { 0 } else { parts.len() };
        parts.insert(at, button(line.child("copy"), "copy", enabled));
    }
    let wrap = TreeNode::new(line.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(parts);
    Tree::of(TreeNode::new(root.clone(), NodeKind::Group).with_children([
        button(root.child("before"), "before", true),
        wrap,
        button(root.child("after"), "after", true),
    ]))
}

/// Tab and Shift+Tab pass a wrapping line of text, and stop in it once it holds a control: one
/// that arrives later, one that was there first, one that is off.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wrapping_line_of_text_is_passed_until_it_holds_a_control() {
    use tessera_ui_linux_test_support::gtk::audit::stop_labels;

    if !crate::preferences::display_available(
        "a_wrapping_line_of_text_is_passed_until_it_holds_a_control",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        // Each order of arrival, on a window of its own.
        for (copies, stops) in [
            (
                vec![None, Some((false, true)), Some((false, false))],
                [
                    vec!["before", "after"],
                    vec!["before", "Alt", "+", "copy", "after"],
                    vec!["before", "Alt", "+", "copy", "after"],
                ],
            ),
            (
                vec![Some((true, false)), Some((true, true)), None],
                [
                    vec!["before", "copy", "Alt", "+", "after"],
                    vec!["before", "copy", "Alt", "+", "after"],
                    vec!["before", "after"],
                ],
            ),
        ] {
            let mut realizer = Realizer::new(GtkFactory::new(
                &test_app(),
                Rc::clone(&localizer),
                Rc::new(|_| {}),
            ));
            let mut window = None;
            for (copy, mut expected) in copies.into_iter().zip(stops) {
                let tree = line_between_buttons(copy);
                realizer
                    .realize(
                        &tree,
                        &DrawnValues::DEFAULT,
                        &localizer,
                        Placement::Containers,
                    )
                    .expect("realize succeeds");
                let window = window.get_or_insert_with(|| {
                    let root = realizer.factory().native(&tree.root().id).expect("root");
                    shown_window(&[root])
                });
                while gtk4::glib::MainContext::default().iteration(false) {}
                assert_eq!(
                    stop_labels(window, gtk4::DirectionType::TabForward),
                    expected,
                    "Tab with {copy:?}"
                );
                expected.reverse();
                assert_eq!(
                    stop_labels(window, gtk4::DirectionType::TabBackward),
                    expected,
                    "Shift+Tab with {copy:?}"
                );
            }
            if let Some(window) = window {
                window.destroy();
            }
        }
    });
}

/// The keyboard meets only the controls of the first window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_stops_only_on_the_controls_of_the_first_window() {
    use tessera_ui::preferences::{PreferencesModel, Welcome, welcome};
    use tessera_ui_linux_test_support::gtk::audit::stop_labels;

    if !crate::preferences::display_available("tab_stops_only_on_the_controls_of_the_first_window")
    {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let (body, answers, _) =
            welcome::split(welcome::tree(&model).expect("the first window")).expect("its answers");
        let app = test_app();
        let (realizers, parts): (Vec<_>, Vec<_>) = [Tree::of(body), Tree::of(answers)]
            .into_iter()
            .map(|tree| {
                let mut realizer = Realizer::new(GtkFactory::new(
                    &app,
                    Rc::clone(&localizer),
                    Rc::new(|_| {}),
                ));
                realizer
                    .realize(
                        &tree,
                        &DrawnValues::DEFAULT,
                        &localizer,
                        Placement::Containers,
                    )
                    .expect("realize succeeds");
                let root = realizer.factory().native(&tree.root().id).expect("root");
                (realizer, root)
            })
            .unzip();
        let window = shown_window(&parts);
        assert_eq!(
            stop_labels(&window, gtk4::DirectionType::TabForward),
            [
                "Open Tessera when I log in",
                "Not now",
                "Arrange my windows"
            ]
        );
        window.destroy();
        drop(realizers);
    });
}

/// Tab and Shift+Tab pass a line of text that wraps inside a row of a list.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wrapping_line_of_text_in_a_list_row_takes_no_focus() {
    use tessera_ui_linux_test_support::gtk::audit::{stop_labels, text_flow_in_a_row};

    if !crate::preferences::display_available(
        "a_wrapping_line_of_text_in_a_list_row_takes_no_focus",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let tree = text_flow_in_a_row();
        let mut realizer = Realizer::new(GtkFactory::new(
            &test_app(),
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let window = shown_window(&[realizer.factory().native(&tree.root().id).expect("root")]);
        assert_eq!(
            stop_labels(&window, gtk4::DirectionType::TabForward),
            ["before", "link", "after"]
        );
        assert_eq!(
            stop_labels(&window, gtk4::DirectionType::TabBackward),
            ["after", "link", "before"]
        );
        window.destroy();
    });
}

/// The keyboard reaches each card of the add-layout catalog once, and Return and Space add it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_layout_card_is_one_stop_that_adds_the_layout() {
    use tessera_ui_linux_test_support::gtk::audit::{add_layout_catalog, press_card_stops};

    let test = "each_layout_card_is_one_stop_that_adds_the_layout";
    if !crate::preferences::display_available(test) {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (tree, cards) = add_layout_catalog();
        let app = test_app();
        let presses = Rc::new(std::cell::Cell::new(0));
        let counted = Rc::clone(&presses);
        let sink = Rc::new(move |_| counted.set(counted.get() + 1));
        let mut realizer = Realizer::new(GtkFactory::new(&app, Rc::clone(&localizer), sink));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let window = gtk4::Window::builder()
            .child(&realizer.factory().native(&tree.root().id).expect("root"))
            .default_width(900)
            .build();
        window.present();
        while gtk4::glib::MainContext::default().iteration(false) {}
        assert_eq!(press_card_stops(&window), cards, "each card is a stop");
        assert_eq!(presses.get(), 2 * cards, "Return and Space each press");
        let stops = tessera_ui_linux_test_support::gtk::audit::tab_stops(
            &window,
            gtk4::DirectionType::TabForward,
        );
        assert_eq!(stops.len(), cards, "no other stop beside a card");
        window.destroy();
    });
}
