// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
fn the_overrides_take_accent_separator_card_and_shadow_from_the_table() {
    let css = super::overrides_css(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT);
    for placeholder in [
        "{ACCENT}",
        "{CARD}",
        "{SEPARATOR}",
        "{TEXT}",
        "{TITLEBAR_HEIGHT}",
        "{PAGE_BOTTOM}",
        "{PAGE_TAIL}",
        "{BARE_END}",
        "{ROW_BLOCK}",
        "{FORM_ROW_BLOCK}",
        "{ROW_GAP}",
        "{ROW_GAP_COMPACT}",
        "{COMPACT}",
    ] {
        assert!(!css.contains(placeholder), "unfilled {placeholder}");
    }
    assert!(
        css.contains("background-color: @card_bg_color; box-shadow: 0 1px 2px @tessera_separator"),
        "card/shadow"
    );
    assert!(
        css.contains("border: 1px solid @tessera_separator"),
        "separator"
    );
    assert!(css.contains("min-height: 47px"), "titlebar");
    assert!(css.contains("margin-bottom: 112px"), "page tail");
    assert!(
        css.contains("label.heading { color: @window_fg_color; }"),
        "group heading takes the table text ink"
    );
    assert!(
        css.contains("preferencespage.tessera-page-bare-end clamp > box { margin-bottom: 90px; }"),
        "bare end"
    );
    assert!(!css.contains("#0003"), "hard-coded shadow colour");
    assert!(
        css.contains("window.tessera-adw row:not(.entry) > box.header { border-spacing: 16px; }"),
        "the text of a row stands the core's row gap from its control"
    );
    assert!(
        css.contains(
            "window.tessera-adw.tessera-compact row:not(.entry) > box.header { border-spacing: 10px; }"
        ),
        "the compact form brings them closer"
    );
}

/// A chip that stands alone is a pill; a monitor of the map and a segment keep `--r-ctl`.
#[test]
fn a_chip_is_a_pill_and_a_monitor_or_a_segment_keeps_the_control_radius() {
    let css = super::overrides_css(&DrawnValues::for_design(Design::Gnome));
    let segment = format!(
        "{} .tessera-drawn-chip",
        tessera_ui::toolkit::names::AREA_SEGMENT_STYLE
    );
    for (target, radius) in [
        ("button.tessera-drawn-chip", "99px"),
        (".tessera-mon-nodes button.tessera-drawn-chip", "8px"),
        (segment.as_str(), "8px"),
    ] {
        let head = format!("window.tessera-adw {target} {{");
        let at = css.find(&head).expect("the rule");
        let rule = &css[at..at + css[at..].find('}').expect("closes")];
        assert!(
            rule.contains(&format!("border-radius: {radius};")),
            "{target}: {rule}"
        );
    }
}

use gtk4::gio;
use tessera_ui::Design;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::toolkit::component::{ChoiceOption, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{Anchor, EdgeGap, LayoutSpec};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::preferences::LookFactory;

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn controls_share_a_line_when_the_row_has_room() {
    if !crate::test_env::require_profile(
        "controls_share_a_line_when_the_row_has_room",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else { return };
        let app = test_app("ControlsFit");
        let factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("factory");
        let mut realizer = Realizer::new(factory);
        let list = NodeId::root(Surface::Preferences).child("list");
        let row = list.keyed("row", "conflict");
        let controls = row.child("controls");
        let first = controls.child("first");
        let second = controls.child("second");
        let group = TreeNode::new(controls, NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: tessera_ui::toolkit::layout::Axis::Horizontal,
                gap: Some(tessera_ui::toolkit::names::Spacing::OptionColumn),
                wrap: true,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(first.clone(), NodeKind::Button)
                    .with_text(TextRef::verbatim("Keep this one")),
            )
            .with_child(
                TreeNode::new(second.clone(), NodeKind::Button)
                    .with_text(TextRef::verbatim("Use the one from laptop")),
            );
        let copy = row.child("copy");
        let lines = [
            TreeNode::new(copy.child("key"), NodeKind::Info)
                .with_text(TextRef::verbatim("Your layout cycle")),
            TreeNode::new(copy.child("here"), NodeKind::Note).with_text(TextRef::verbatim(
                "Here: Main on left, Main on top, Columns, Maximized",
            )),
            TreeNode::new(copy.child("there"), NodeKind::Note)
                .with_text(TextRef::verbatim("laptop: Main on left, Columns")),
        ];
        let mut form = tessera_ui::preferences::pages::rows::form_row(row.clone(), lines, [group]);
        form.children[0].layout.give_way = tessera_ui::toolkit::layout::GiveWay::Early;
        form.layout.compact = tessera_ui::toolkit::layout::Compact::Stack;
        let tree = Tree::new(TreeNode::new(list, NodeKind::List).with_child(form)).expect("tree");
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("realize");
        let first = realizer.factory().native(&first).expect("first button");
        let second = realizer.factory().native(&second).expect("second button");
        let row = realizer.factory().native(&row).expect("row");
        for width in [670, 800] {
            let height = row.measure(gtk4::Orientation::Vertical, width).1;
            row.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
            let a = first.compute_bounds(&row).expect("first allocated");
            let b = second.compute_bounds(&row).expect("second allocated");
            assert_eq!(
                a.y(),
                b.y(),
                "width {width}: buttons should share the line: {a:?} {b:?}"
            );
        }
        realizer.factory().set_compact(true);
        let height = row.measure(gtk4::Orientation::Vertical, 430).1;
        row.size_allocate(&gtk4::Allocation::new(0, 0, 430, height), -1);
        let a = first
            .compute_bounds(&row)
            .expect("first allocated in compact form");
        let b = second
            .compute_bounds(&row)
            .expect("second allocated in compact form");
        assert!(a.width() > 0.0 && b.width() > 0.0);
        assert!(a.x() + a.width() <= 430.0 && b.x() + b.width() <= 430.0);
        assert!(a.y() + a.height() <= b.y() || a.x() + a.width() <= b.x());
    });
}

fn initialized() -> Option<Adw> {
    gtk4::init().expect("GTK display is available");
    let adw = crate::test_support::widget_suite_look_or_unrun("peers tests")?.adw();
    adw.init().expect("libadwaita initializes");
    Some(adw)
}

fn test_app(suffix: &str) -> gtk4::Application {
    gtk4::Application::builder()
        .application_id(format!("app.tesseratiling.Tessera.AdwPeers.{suffix}"))
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

fn resolve(node: &TreeNode, parent: Option<&NodeId>) -> ResolvedNode {
    ResolvedNode::of(
        node,
        parent.cloned(),
        0,
        tessera_ui::toolkit::factory::Position::Frame(tessera_ui::toolkit::layout::Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::for_design(Design::Gnome)),
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn segmented_chips_exclude_other_selection() {
    if !crate::test_env::require_profile(
        "segmented_chips_exclude_other_selection",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let app = test_app("SegmentedChips");
        let mut factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");
        let group_id = NodeId::root(Surface::Preferences).child("tabs");
        let group = TreeNode::new(group_id.clone(), NodeKind::Group).with_look(Look::Segmented);
        let _ = factory.group(&resolve(&group, None));
        let first_id = group_id.child("first");
        let first = TreeNode::new(first_id.clone(), NodeKind::Chip);
        let _ = factory.chip(&resolve(&first, Some(&group_id)));
        let second_id = group_id.child("second");
        let second = TreeNode::new(second_id.clone(), NodeKind::Chip);
        let _ = factory.chip(&resolve(&second, Some(&group_id)));

        let first = factory
            .native(&first_id)
            .and_downcast::<gtk4::ToggleButton>()
            .expect("first tab is a toggle button");
        let second = factory
            .native(&second_id)
            .and_downcast::<gtk4::ToggleButton>()
            .expect("second tab is a toggle button");
        first.set_active(true);
        second.set_active(true);
        assert!(
            !first.is_active(),
            "activating another tab deactivates the first"
        );
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn set_compact_stacks_and_unstacks_combo_rows() {
    if !crate::test_env::require_profile(
        "set_compact_stacks_and_unstacks_combo_rows",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let app = test_app("ComboCompact");
        let mut factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");
        let row_id = NodeId::root(Surface::Preferences)
            .child("page")
            .keyed("row", "app.language");
        let choice_id = row_id.child("control");
        let node = TreeNode::new(choice_id.clone(), NodeKind::Choice)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
            .with_options(
                vec![ChoiceOption {
                    key: "en".into(),
                    text: TextRef::new(tessera_i18n::ids::LANGUAGE_NAME),
                    accessible_name: None,
                }],
                Some(0),
            );
        let _peer = factory.choice(&resolve(&node, Some(&row_id)));
        let row = factory.native(&choice_id).expect("combo row exists");
        let header = find_widget_where::<gtk4::Box>(&row, &|b| b.has_css_class("header"))
            .expect("combo row has header box");
        assert!(!row.has_css_class(STACKED_CLASS));
        assert_eq!(header.orientation(), gtk4::Orientation::Horizontal);

        factory.set_compact(true);
        assert!(row.has_css_class(STACKED_CLASS));
        assert_eq!(header.orientation(), gtk4::Orientation::Vertical);

        factory.set_compact(false);
        assert!(!row.has_css_class(STACKED_CLASS));
        assert_eq!(header.orientation(), gtk4::Orientation::Horizontal);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn question_only_builds_alert_for_realizable_dialog_declaration() {
    if !crate::test_env::require_profile(
        "question_only_builds_alert_for_realizable_dialog_declaration",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let app = test_app("QuestionValidation");
        let mut factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");

        let valid_id = NodeId::root(Surface::Preferences).child("valid");
        let valid = TreeNode::new(valid_id.clone(), NodeKind::Question)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
            .with_child(TreeNode::new(valid_id.child("cancel"), NodeKind::Button));
        let _ = factory.question(&resolve(&valid, None));
        assert!(
            factory.dialog(&valid_id).is_some(),
            "centred modal fixed-size question becomes an AdwAlertDialog"
        );

        let anchored_id = NodeId::root(Surface::Preferences).child("anchored");
        let anchored = TreeNode::new(anchored_id.clone(), NodeKind::Question)
            .with_layout(LayoutSpec {
                anchor: Some(Anchor::BottomCenter(EdgeGap::Toast)),
                ..LayoutSpec::of(NodeKind::Question)
            })
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
            .with_child(TreeNode::new(anchored_id.child("cancel"), NodeKind::Button));
        let _ = factory.question(&resolve(&anchored, None));
        assert!(
            factory.dialog(&anchored_id).is_none(),
            "BottomCenter question falls back to plain GTK window"
        );

        let no_dialog_id = NodeId::root(Surface::Preferences).child("plain");
        let no_dialog = TreeNode::new(no_dialog_id.clone(), NodeKind::Question);
        let mut unresolved = resolve(&no_dialog, None);
        unresolved.dialog = None;
        let _ = factory.question(&unresolved);
        assert!(
            factory.dialog(&no_dialog_id).is_none(),
            "question without DialogBehavior falls back to plain GTK window"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn before_title_diagram_attaches_to_action_row_prefix_when_switch_replaces_row() {
    if !crate::test_env::require_profile(
        "before_title_diagram_attaches_to_action_row_prefix_when_switch_replaces_row",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let app = test_app("BeforeTitlePrefix");
        let factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let row = list.keyed("row", "mouse.focus");
        let diagram = row.child("diagram");
        let control = row.child("control");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(list, NodeKind::List).with_child(
                    TreeNode::new(row, NodeKind::ListRow)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
                        .with_child(
                            TreeNode::new(diagram.clone(), NodeKind::Diagram)
                                .with_diagram(RowDiagram::FocusFollowsPointer.geometry())
                                .with_layout(LayoutSpec {
                                    before_title: true,
                                    ..LayoutSpec::of(NodeKind::Diagram)
                                }),
                        )
                        .with_child(
                            TreeNode::new(control.clone(), NodeKind::Switch)
                                .with_state(NodeState::Checked(true)),
                        ),
                ),
            ),
        )
        .expect("tree builds");
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("tree realizes");
        let switch_row = realizer
            .factory()
            .native(&control)
            .expect("switch row built");
        let diagram_widget = realizer
            .factory()
            .native(&diagram)
            .expect("diagram widget built");
        assert!(
            diagram_widget.is_ancestor(&switch_row),
            "before_title diagram moves into the replacing AdwSwitchRow prefix"
        );
        let prefixes =
            find_widget_where::<gtk4::Box>(&switch_row, &|b| b.has_css_class("prefixes"))
                .expect("the row has a prefix box");
        assert!(
            prefixes.is_visible(),
            "a visible diagram keeps the prefix box"
        );
        diagram_widget.set_visible(false);
        assert!(
            !prefixes.is_visible(),
            "an empty prefix box takes no header spacing"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn new_toast_always_disables_libadwaita_timeout() {
    if !crate::test_env::require_profile(
        "new_toast_always_disables_libadwaita_timeout",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        if initialized().is_none() {
            return;
        }
        let plain = new_toast("Saved.", None, false);
        assert_eq!(plain.property::<u32>("timeout"), 0);
        let with_action = new_toast("Moved.", Some(("Undo", Rc::new(|| {}))), true);
        assert_eq!(with_action.property::<u32>("timeout"), 0);
    });
}

#[test]
#[ignore = "live session: requires a display"]
fn icon_tile_centres_an_ignored_glyph() {
    gtk4::test_synced(|| {
        use tessera_ui::toolkit::component::{Look, Symbol};
        use tessera_ui::toolkit::id::Surface;
        let adw = initialized().expect("adwaita");
        let app = test_app("IconTile");
        let factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("factory");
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
                &DrawnValues::for_design(tessera_ui::Design::Gnome),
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

#[test]
#[ignore = "live session: requires a display"]
fn layouts_command_and_copy_button_share_the_430_pixel_page_row() {
    use crate::AdwProfile;
    use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = UiModel::for_locale("en").preferences;
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        let snapshot = {
            let model = model.clone();
            Box::new(move || {
                let mut ui = UiModel::for_locale("en");
                ui.preferences = model.clone();
                PreferencesDraft::from_model(ui)
            })
        };
        let content = NodeId::root(Surface::Preferences).child("content");
        let tree = LayoutsPageState::<AdwProfile>::new(content, Rc::clone(&localizer), snapshot)
            .expect("layouts page builds")
            .tree()
            .clone();
        let command_node = tree
            .nodes()
            .find(|node| node.look == Look::Command)
            .expect("CLI command node");
        assert_eq!(
            command_node.layout.give_way,
            tessera_ui::toolkit::layout::GiveWay::Early,
            "the command yields its width before the copy control"
        );
        let row = tree
            .nodes()
            .find(|node| node.id.name() == Some("row") && command_node.id.is_child_of(&node.id))
            .expect("command row");
        let copy_id = row.id.child("copy");
        let app = test_app("LayoutsCommandRow");
        let mut realizer = Realizer::new(
            AdwFactory::new(adw, &app, Rc::clone(&localizer), Rc::new(|_| {})).expect("factory"),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &localizer,
                Placement::Containers,
            )
            .expect("realize layouts page");
        let factory = realizer.factory();
        let root = factory.native(&tree.root().id).expect("page root");
        let command = factory.native(&command_node.id).expect("command widget");
        let copy = factory.native(&copy_id).expect("copy button");
        let window = gtk4::Window::builder()
            .child(&root)
            .default_width(430)
            .default_height(780)
            .build();
        window.present();
        while gtk4::glib::MainContext::default().iteration(false) {}
        let height = root.measure(gtk4::Orientation::Vertical, 430).1;
        root.size_allocate(&gtk4::Allocation::new(0, 0, 430, height), -1);
        assert_eq!(root.width(), 430, "the page content is 430 px wide");
        let command = command.compute_bounds(&root).expect("command bounds");
        let copy = copy.compute_bounds(&root).expect("copy bounds");
        assert!(
            command.width() >= 160.0,
            "command is narrower than its minimum: {command:?}"
        );
        assert!(
            command.x() + command.width() <= copy.x(),
            "command overlaps copy: {command:?}, {copy:?}"
        );
        assert!(
            (copy.y() - command.y()).abs() <= 1.0 && copy.x() > command.x(),
            "command and copy must share a line: command {command:?}, copy {copy:?}"
        );
        assert!(
            copy.x() + copy.width() <= root.width() as f32,
            "copy button is outside the 430 px page: {copy:?}"
        );
        window.destroy();
    });
}

/// The keyboard meets only the controls of the first window: libadwaita leaves the list of a
/// group focusable, which is no control of the group.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_stops_only_on_the_controls_of_the_first_window() {
    use tessera_ui::preferences::{PreferencesModel, Welcome, welcome};
    use tessera_ui_linux_test_support::gtk::audit::stop_labels;

    let test = "tab_stops_only_on_the_controls_of_the_first_window";
    if !crate::test_env::require_profile(test, crate::DISPLAY_PROFILES) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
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
        let app = test_app("FirstWindowStops");
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let realizers: Vec<_> = [Tree::of(body), Tree::of(answers)]
            .into_iter()
            .map(|tree| {
                let mut realizer = Realizer::new(
                    AdwFactory::new(adw.clone(), &app, Rc::clone(&localizer), Rc::new(|_| {}))
                        .expect("libadwaita initializes"),
                );
                realizer
                    .realize(
                        &tree,
                        &DrawnValues::for_design(Design::Gnome),
                        &localizer,
                        Placement::Containers,
                    )
                    .expect("realize succeeds");
                column.append(&realizer.factory().native(&tree.root().id).expect("root"));
                realizer
            })
            .collect();
        let window = gtk4::Window::builder().child(&column).build();
        window.present();
        while gtk4::glib::MainContext::default().iteration(false) {}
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

    let test = "a_wrapping_line_of_text_in_a_list_row_takes_no_focus";
    if !crate::test_env::require_profile(test, crate::DISPLAY_PROFILES) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let localizer = Rc::new(Localizer::with_locale("en"));
        let tree = text_flow_in_a_row();
        let app = test_app("TextFlowStops");
        let mut realizer = Realizer::new(
            AdwFactory::new(adw, &app, Rc::clone(&localizer), Rc::new(|_| {}))
                .expect("libadwaita initializes"),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let window = gtk4::Window::builder()
            .child(&realizer.factory().native(&tree.root().id).expect("root"))
            .build();
        window.present();
        while gtk4::glib::MainContext::default().iteration(false) {}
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
    if !crate::test_env::require_profile(test, crate::DISPLAY_PROFILES) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (tree, cards) = add_layout_catalog();
        let app = test_app("CardStops");
        let presses = Rc::new(std::cell::Cell::new(0));
        let counted = Rc::clone(&presses);
        let sink = Rc::new(move |_| counted.set(counted.get() + 1));
        let mut realizer = Realizer::new(
            AdwFactory::new(adw, &app, Rc::clone(&localizer), sink)
                .expect("libadwaita initializes"),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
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

/// A card that only holds what it shows is no Tab stop, however it is named.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_named_card_that_only_holds_is_no_tab_stop() {
    use tessera_ui::toolkit::component::{Look, TextRef};

    let test = "a_named_card_that_only_holds_is_no_tab_stop";
    if !crate::test_env::require_profile(test, crate::DISPLAY_PROFILES) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(adw) = initialized() else {
            return;
        };
        let localizer = Rc::new(Localizer::with_locale("en"));
        let card = NodeId::root(Surface::Preferences).child("identity-card");
        let tree = Tree::of(
            TreeNode::new(card.clone(), NodeKind::Card)
                .with_look(Look::Identity)
                .with_accessible_name(TextRef::verbatim("Tessera")),
        );
        let app = test_app("IdentityCard");
        let mut realizer = Realizer::new(
            AdwFactory::new(adw, &app, Rc::clone(&localizer), Rc::new(|_| {}))
                .expect("libadwaita initializes"),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let widget = realizer.factory().native(&card).expect("the card");
        assert!(!widget.is_focusable());
        assert_eq!(widget.accessible_role(), gtk4::AccessibleRole::Group);
    });
}
