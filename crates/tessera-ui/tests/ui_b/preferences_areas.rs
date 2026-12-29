// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Areas and windows" page model: grouping, filters, search, selection,
//! the move plan and its undo. No toolkit, no display.

use tessera_ui::preferences::{
    AreaFilter, AreaMoveOutcome, AreasState, OpenWindowRow, PreferencesModel, WindowPlacement,
    empty_list_hint, empty_list_text, heading_text, monitor_resolution_text,
    session_description_id,
};

fn row(app: &str, title: Option<&str>, window: u64, area: u32, floating: bool) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: title.map(str::to_owned),
        placement: Some(WindowPlacement {
            output: None,
            state: if floating {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

fn areas() -> Vec<(u32, String)> {
    vec![
        (0, "Work".to_owned()),
        (1, "Dev".to_owned()),
        (2, "Home".to_owned()),
    ]
}

fn rows() -> Vec<OpenWindowRow> {
    vec![
        row("Firefox", Some("Docs"), 10, 0, false),
        row("Terminal", Some("tessera"), 11, 0, false),
        row("Editor", Some("Prefs"), 12, 1, true),
        row("Firefox", Some("Inbox"), 13, 2, false),
    ]
}

#[test]
fn windows_without_a_placement_are_not_listed() {
    let mut list = rows();
    list.push(OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: "Ghost".into(),
        instance: String::new(),
        title: None,
        placement: None,
        workspace: None,
    });
    let state = AreasState::new(areas(), &list, 0);
    assert_eq!(state.total(), 4);
}

#[test]
fn filter_counts_list_every_area_and_the_total() {
    let state = AreasState::new(areas(), &rows(), 0);
    assert_eq!(
        state.filter_counts(),
        vec![
            (AreaFilter::All, 4),
            (AreaFilter::Area(0), 2),
            (AreaFilter::Area(1), 1),
            (AreaFilter::Area(2), 1),
        ]
    );
}

#[test]
fn groups_follow_the_area_order_and_the_filter() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    let names: Vec<_> = state.groups().iter().map(|g| g.name.clone()).collect();
    assert_eq!(names, ["Work", "Dev", "Home"]);

    state.set_filter(AreaFilter::Area(1));
    let groups = state.groups();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].windows.len(), 1);
    assert_eq!(groups[0].windows[0].app, "Editor");
}

#[test]
fn search_matches_application_or_title_ignoring_case() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.set_query("fire");
    assert_eq!(state.visible_count(), 2);
    state.set_query("PREFS");
    assert_eq!(state.visible_count(), 1);
    state.set_query("");
    assert_eq!(state.visible_count(), 4);
}

#[test]
fn a_window_in_an_area_the_list_does_not_name_gets_its_own_group() {
    let mut list = rows();
    list.push(row("Late", None, 14, 7, false));
    let state = AreasState::new(areas(), &list, 0);
    let last = state.groups().pop().expect("a group");
    assert_eq!(last.area, 7);
    assert_eq!(last.windows.len(), 1);
}

#[test]
fn move_needs_a_selection_and_a_different_destination() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    assert!(!state.can_move());
    state.toggle(tessera_core::layout::WindowId::new(10));
    assert_eq!(state.selected_count(), 1);
    assert!(!state.can_move(), "no destination yet");
    state.set_destination(Some(0));
    assert!(!state.can_move(), "the window is already there");
    state.set_destination(Some(1));
    assert!(state.can_move());
    state.toggle(tessera_core::layout::WindowId::new(10));
    assert!(!state.can_move());
}

#[test]
fn the_plan_skips_windows_already_in_the_destination() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.toggle(tessera_core::layout::WindowId::new(12));
    state.set_destination(Some(1));
    let plan = state.plan_move();
    assert_eq!(plan.len(), 1);
    assert_eq!((plan[0].window.raw(), plan[0].from, plan[0].to), (10, 0, 1));
}

#[test]
fn a_partial_move_keeps_the_failed_windows_selected_and_offers_undo() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.toggle(tessera_core::layout::WindowId::new(11));
    state.set_destination(Some(2));
    let plan = state.plan_move();
    let outcome = state.record_move(&plan, &[tessera_core::layout::WindowId::new(11)]);
    assert_eq!(
        outcome,
        AreaMoveOutcome {
            moved: 1,
            failed: 1,
            destination: 2,
            app: Some("Firefox".to_owned()),
            reason: None,
        }
    );
    assert!(state.is_selected(tessera_core::layout::WindowId::new(11)));
    assert!(!state.is_selected(tessera_core::layout::WindowId::new(10)));

    let undo = state.take_undo().expect("one window can be put back");
    assert_eq!(undo.len(), 1);
    assert_eq!((undo[0].window.raw(), undo[0].to), (10, 0));
    assert!(state.take_undo().is_none(), "undo is offered once");
}

#[test]
fn refreshing_drops_selection_of_windows_that_closed() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.toggle(tessera_core::layout::WindowId::new(13));
    let remaining: Vec<_> = rows()
        .into_iter()
        .filter(|r| r.placement.unwrap().window.raw() != 13)
        .collect();
    state.refresh(&remaining);
    assert!(state.is_selected(tessera_core::layout::WindowId::new(10)));
    assert!(!state.is_selected(tessera_core::layout::WindowId::new(13)));
    assert_eq!(state.selected_count(), 1);
}

#[test]
fn the_context_area_starts_on_the_active_one_and_falls_back_to_the_first() {
    let state = AreasState::new(areas(), &rows(), 1);
    assert_eq!(state.context_area(), Some(1));
    let state = AreasState::new(areas(), &rows(), 9);
    assert_eq!(state.context_area(), Some(0));
    let state = AreasState::new(Vec::new(), &[], 0);
    assert_eq!(state.context_area(), None);
}

#[test]
fn a_card_counts_tiled_and_floating_windows_of_its_area() {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::{AreaCard, PreferencesModel};

    let rows = vec![
        row("Firefox", Some("Docs"), 10, 0, false),
        row("Terminal", Some("tessera"), 11, 0, false),
        row("Editor", Some("Prefs"), 12, 0, true),
        row("Firefox", Some("Inbox"), 13, 2, false),
    ];
    let state = AreasState::new(areas(), &rows, 0);
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.selected_layout = LayoutId::ALL[0];

    let cards = state.cards(&model);
    assert_eq!(cards.len(), 3);
    assert_eq!(
        cards[0],
        AreaCard {
            area: 0,
            name: "Work".to_owned(),
            here: true,
            layout: LayoutId::ALL[0],
            tiled: 2,
            floating: 1,
        }
    );
    assert!(!cards[1].here);
    assert_eq!((cards[2].tiled, cards[2].floating), (1, 0));
}

#[test]
fn moving_one_window_needs_no_selection() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    assert_eq!(state.selected_count(), 0);

    let plan = state.plan_move_one(tessera_core::layout::WindowId::new(10), 2);
    assert_eq!(
        plan,
        [tessera_ui::preferences::MoveStep {
            window: tessera_core::layout::WindowId::new(10),
            from: 0,
            to: 2
        }]
    );
    assert!(
        state
            .plan_move_one(tessera_core::layout::WindowId::new(10), 0)
            .is_empty(),
        "already in that area"
    );
    assert!(
        state
            .plan_move_one(tessera_core::layout::WindowId::new(99), 2)
            .is_empty(),
        "unknown window"
    );

    let outcome = state.record_move(&plan, &[]);
    assert_eq!(outcome.moved, 1);
    assert!(state.has_undo());
    let undo = state.take_undo().expect("undo offered");
    assert_eq!((undo[0].window.raw(), undo[0].from, undo[0].to), (10, 2, 0));
}

#[test]
fn a_card_shows_its_own_layout_only_when_workspaces_keep_one() {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::{PreferencesModel, WorkspaceLayoutRow};

    let state = AreasState::new(areas(), &rows(), 0);
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.selected_layout = LayoutId::Tall;
    model.workspace_layout_rows = vec![WorkspaceLayoutRow {
        workspace: 1,
        name: "Web".to_owned(),
        layout: LayoutId::Bsp,
    }];

    model.per_workspace_layouts = false;
    assert_eq!(state.cards(&model)[1].layout, LayoutId::Tall);
    model.per_workspace_layouts = true;
    assert_eq!(state.cards(&model)[1].layout, LayoutId::Bsp);
}

/// A window on `output`, the way a session that cannot move between areas
/// reports it.
fn monitor_row(app: &str, title: Option<&str>, window: u64, output: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: title.map(str::to_owned),
        placement: Some(WindowPlacement {
            output: Some(output),
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), 0)
        }),
        workspace: Some(0),
    }
}

fn monitors() -> Vec<(u32, String)> {
    vec![(7, "Left".to_owned()), (9, "Right".to_owned())]
}

#[test]
fn the_card_of_the_focused_monitor_carries_its_size_and_the_here_mark() {
    use tessera_i18n::Localizer;

    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.monitor_sizes.insert(7, (2560, 1440));
    model.focused_output = Some(7);

    let rows = vec![monitor_row("Firefox", Some("Docs"), 10, 7)];
    let mut state = AreasState::new(areas(), &rows, 0);
    state.use_monitors(monitors());

    let cards = state.cards(&model);
    assert_eq!(cards.len(), 2, "one card per monitor");
    assert!(cards[0].here, "the monitor the focus is on says so");
    assert!(!cards[1].here);
    assert_eq!(
        monitor_resolution_text(&model, cards[0].area, &localizer).as_deref(),
        Some("2560 × 1440")
    );
    assert_eq!(
        monitor_resolution_text(&model, cards[1].area, &localizer),
        None
    );
}

#[test]
fn choosing_a_card_leaves_only_its_own_windows_in_the_list() {
    let rows = vec![
        monitor_row("Firefox", Some("Docs"), 10, 7),
        monitor_row("Terminal", Some("tessera"), 11, 9),
    ];
    let mut state = AreasState::new(areas(), &rows, 0);
    state.use_monitors(monitors());

    assert_eq!(state.groups().len(), 2, "every card lists its own windows");

    state.set_filter(AreaFilter::Area(9));
    let groups = state.groups();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Right");
    assert_eq!(groups[0].windows.len(), 1);
    assert_eq!(groups[0].windows[0].app, "Terminal");
}

#[test]
fn the_destinations_leave_the_card_the_list_shows_out() {
    let rows = vec![monitor_row("Firefox", Some("Docs"), 10, 7)];
    let mut state = AreasState::new(areas(), &rows, 0);
    state.use_monitors(monitors());

    state.set_filter(AreaFilter::Area(7));
    let destinations: Vec<_> = state
        .destinations()
        .iter()
        .map(|(id, name)| (*id, name.clone()))
        .collect();
    assert_eq!(destinations, vec![(9, "Right".to_owned())]);

    let mut one = AreasState::new(areas(), &rows, 0);
    one.use_monitors(vec![(7, "Left".to_owned())]);
    assert!(
        one.destinations().is_empty(),
        "one monitor has nowhere to go"
    );
}

#[test]
fn the_report_of_a_single_window_names_the_app() {
    use tessera_i18n::Localizer;

    let localizer = Localizer::with_locale("en");
    let rows = vec![row("Firefox", Some("Docs"), 10, 0, false)];
    let mut state = AreasState::new(areas(), &rows, 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.set_destination(Some(1));
    let plan = state.plan_move();
    let outcome = state.record_move(&plan, &[]);

    use tessera_i18n::FluentArgs;
    let mut args = FluentArgs::new();
    args.set("moved", outcome.moved);
    args.set("failed", outcome.failed);
    args.set("area", "Dev");
    args.set("app", outcome.app.clone().unwrap_or_default());
    assert_eq!(
        outcome.message("Dev", &localizer),
        localizer.text_with(outcome.message_id().as_str(), &args)
    );
}

#[test]
fn the_report_of_a_single_window_names_the_display_name_not_the_id() {
    let mut text_edit = row("com.apple.TextEdit", Some("Doc"), 10, 0, false);
    text_edit.app_name = Some("TextEdit".to_owned());
    let mut state = AreasState::new(areas(), &[text_edit], 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.set_destination(Some(1));
    let plan = state.plan_move();
    let outcome = state.record_move(&plan, &[]);

    assert_eq!(outcome.app.as_deref(), Some("TextEdit"));
}

#[test]
fn the_empty_list_with_a_filter_brings_its_own_hint() {
    use tessera_i18n::Localizer;

    let localizer = Localizer::with_locale("en");
    assert_eq!(
        empty_list_text(true, &localizer),
        localizer.text("ui-areas-empty-search")
    );
    assert_eq!(
        empty_list_hint(true, &localizer),
        localizer.text("ui-areas-empty-search-hint")
    );
    assert_eq!(
        empty_list_text(false, &localizer),
        localizer.text("ui-areas-empty-area")
    );
    assert_eq!(
        empty_list_hint(false, &localizer),
        localizer.text("ui-areas-empty-hint")
    );
}

#[test]
fn the_card_says_its_organized_and_floating_windows_apart() {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::AreaCard;

    let localizer = Localizer::with_locale("en");
    let card = AreaCard {
        area: 0,
        name: "One".to_owned(),
        here: false,
        layout: LayoutId::Tall,
        tiled: 2,
        floating: 1,
    };
    use tessera_i18n::FluentArgs;
    let mut tiled_args = FluentArgs::new();
    tiled_args.set("count", card.tiled);
    tiled_args.set(
        "layout",
        tessera_ui::preferences::layout_label(card.layout, &localizer),
    );
    let mut floating_args = FluentArgs::new();
    floating_args.set("count", card.floating);
    assert_eq!(
        card.tiled_text(&localizer),
        localizer.text_with("ui-areas-card-tiled", &tiled_args)
    );
    assert_eq!(
        card.floating_text(&localizer),
        localizer.text_with("ui-areas-card-floating", &floating_args)
    );
}

#[test]
fn the_thumbnail_of_a_card_draws_the_initial_of_the_application_of_each_window() {
    let mut calculator = row("com.apple.calculator", Some("3"), 20, 0, false);
    calculator.app_name = Some("Calculator".to_owned());
    let mut terminal = row("org.gnome.Terminal", Some("tessera"), 21, 0, false);
    terminal.app_name = Some("Terminal".to_owned());
    let mut editor = row("com.apple.editor", Some("Prefs"), 22, 0, true);
    editor.app_name = Some("Editor".to_owned());
    let list = vec![
        calculator,
        terminal,
        editor,
        row("Firefox", Some("Docs"), 23, 1, false),
    ];
    let state = AreasState::new(areas(), &list, 0);

    let initials = state.card_initials(0, None);
    assert_eq!(
        initials
            .tiled
            .iter()
            .map(|i| i.letter.as_str())
            .collect::<Vec<_>>(),
        ["C", "T"],
        "the letter comes from the name of the application, not from the title of the window"
    );
    assert_eq!(
        initials
            .floating
            .iter()
            .map(|i| i.letter.as_str())
            .collect::<Vec<_>>(),
        ["E"],
        "a floating window has its own letter"
    );
    assert_eq!(
        state
            .card_initials(1, None)
            .tiled
            .iter()
            .map(|i| i.letter.as_str())
            .collect::<Vec<_>>(),
        ["F"],
        "the card of another area draws the letters of its own windows"
    );
}

#[test]
fn the_initial_falls_back_to_the_id_when_the_session_names_no_application() {
    let state = AreasState::new(areas(), &[row("firefox", Some("Docs"), 10, 0, false)], 0);

    assert_eq!(
        state
            .card_initials(0, None)
            .tiled
            .iter()
            .map(|i| i.letter.as_str())
            .collect::<Vec<_>>(),
        ["F"],
        "without a name of its own, the application is known by its id"
    );
}

#[test]
fn a_window_without_id_or_name_is_counted_and_drawn_with_the_fallback_letter() {
    use tessera_i18n::Localizer;

    use tessera_core::layout::WindowId;
    let list = [
        row("", None, 10, 0, false),
        row("firefox", None, 11, 0, false),
        row("", None, 12, 0, true),
    ];
    let state = AreasState::new(areas(), &list, 0);

    let card = &state.cards(&PreferencesModel::new(&Localizer::with_locale("en")))[0];
    let initials = state.card_initials(0, None);
    assert_eq!((card.tiled, card.floating), (2, 1));
    assert_eq!(
        initials
            .tiled
            .iter()
            .map(|i| i.letter.as_str())
            .collect::<Vec<_>>(),
        ["?", "F"]
    );
    assert_eq!(
        initials
            .floating
            .iter()
            .map(|i| i.letter.as_str())
            .collect::<Vec<_>>(),
        ["?"]
    );
    assert_eq!(
        initials.tiled.iter().map(|i| i.window).collect::<Vec<_>>(),
        [Some(WindowId::new(10)), Some(WindowId::new(11))]
    );
    assert_eq!(initials.floating[0].window, Some(WindowId::new(12)));
    assert_eq!(initials.tiled.len(), card.tiled);
    assert_eq!(initials.floating.len(), card.floating);
}

#[test]
fn the_list_title_names_the_card_and_the_session_page_has_a_monitors_phrase() {
    use tessera_i18n::Localizer;

    let localizer = Localizer::with_locale("en");
    assert_eq!(heading_text("Left", &localizer), "Windows in Left");

    let mut model = PreferencesModel::new(&localizer);
    assert_eq!(
        session_description_id(&model),
        tessera_i18n::ids::UI_HEADER_DESC_SESSION
    );
    model.monitor_move_targets = vec![(7, "Left".to_owned())];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    assert_eq!(
        session_description_id(&model),
        tessera_i18n::ids::UI_HEADER_DESC_SESSION_MONITORS
    );
}

#[test]
fn a_window_carries_the_readable_name_of_its_application() {
    let mut list = rows();
    list.push(OpenWindowRow {
        identity: Default::default(),
        app_name: Some("Terminal Emulator".into()),
        ..row("Xfce4-terminal", Some("~"), 14, 0, false)
    });
    let state = AreasState::new(areas(), &list, 0);
    let groups = state.groups();
    let windows: Vec<_> = groups.iter().flat_map(|group| &group.windows).collect();
    let name_of = |app: &str| {
        windows
            .iter()
            .find(|window| window.app == app)
            .map(|window| window.app_name.as_str())
    };
    assert_eq!(name_of("Xfce4-terminal"), Some("Terminal Emulator"));
    assert_eq!(
        name_of("Firefox"),
        Some("Firefox"),
        "no system name: the id"
    );
}

#[test]
fn the_map_node_is_a_scaled_logical_size_with_a_floor_and_a_second_line() {
    use tessera_ui::toolkit::component::MonitorRect;

    let monitor = |width, height, connector: Option<&str>| MonitorRect {
        id: 1,
        name: "Primary".to_owned(),
        connector: connector.map(str::to_owned),
        x: 0,
        y: 0,
        width,
        height,
        active: false,
        focused: false,
    };
    assert_eq!(monitor(2560, 1440, None).node_size(), (123.0, 69.0));
    // A tall monitor keeps the floor on its short side; an unreported size scales as 1920x1080.
    assert_eq!(monitor(1080, 1920, None).node_size(), (76.0, 92.0));
    assert_eq!(monitor(0, 0, None).node_size(), (92.0, 56.0));
    assert_eq!(monitor(800, 600, None).node_size(), (76.0, 56.0));
    assert_eq!(monitor(1, 1, Some("DP-2")).connector_line(), Some("DP-2"));
    // A connector equal to the name adds no second line.
    assert_eq!(monitor(1, 1, Some("Primary")).connector_line(), None);
    assert_eq!(monitor(1, 1, None).connector_line(), None);
}
