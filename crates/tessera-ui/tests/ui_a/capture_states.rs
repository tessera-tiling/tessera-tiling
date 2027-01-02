// SPDX-License-Identifier: GPL-3.0-or-later
//! The capture table every provider preview shares: names are unique, a state's page is a real
//! section, its steps name catalog messages, and the first control a state drives is in the
//! page tree its prepared model builds.

use std::collections::HashSet;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::capture::{STATES, State, Step, Text, find};
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::areas_state::{AreasPageState, AreasSnapshot};
use tessera_ui::preferences::pages::layouts::{detail_id, page_id};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::pages::state::Snapshot;
use tessera_ui::preferences::{
    AboutState, ChangeFailure, OpenWindows, PreferencesModel, RulesState, message_ids,
};
use tessera_ui::toolkit::component::{NodeKind, TextArg, TextRef, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::session::Rig;

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window_id().child("content")
}

fn localizer() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn page_tree(section: SectionId, model: &PreferencesModel) -> Tree {
    let draft = || -> Snapshot {
        let model = model.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(model.locale);
            ui.preferences = model.clone();
            PreferencesDraft::from_model(ui)
        })
    };
    let snapshot = || {
        let model = model.clone();
        Box::new(move || model.clone()) as Box<dyn Fn() -> PreferencesModel>
    };
    match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => {
            SettingsState::<Plain>::new(content(), section, localizer(), draft())
                .expect("settings page builds")
                .tree()
                .clone()
        }
        SectionId::Session => {
            let model = model.clone();
            let snapshot =
                Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))) as AreasSnapshot;
            AreasPageState::new(content(), snapshot).tree().clone()
        }
        SectionId::Rules => {
            let rules = RulesState::new(
                model.clone(),
                localizer(),
                Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
            );
            RulesPageState::new(window_id(), rules, snapshot())
                .tree()
                .clone()
        }
        SectionId::Shortcuts => ShortcutsPageState::new(content(), localizer(), snapshot())
            .tree()
            .clone(),
        SectionId::Layouts => LayoutsPageState::<Plain>::new(content(), localizer(), draft())
            .expect("layouts page builds")
            .tree()
            .clone(),
        SectionId::About => {
            let state = AboutState::new(model.clone(), localizer());
            Tree::new(about::page(&content(), &state, model)).expect("about page builds")
        }
        SectionId::Contributed(_) => unreachable!("no section is registered in this test"),
    }
}

fn catalog_id(text: &Text) -> Option<&'static str> {
    match text {
        Text::Id(id) | Text::Named(id, _) => Some(id),
        Text::Lit(_) => None,
    }
}

fn step_text(step: &Step) -> Option<&Text> {
    match step {
        Step::Press(text, _)
        | Step::Keyboard(text, _)
        | Step::Flip(text, _)
        | Step::Choose(text, _)
        | Step::Segment(text)
        | Step::Type(text, _) => Some(text),
        Step::Wait(_) => None,
    }
}

fn prepared(state: &State) -> PreferencesModel {
    // The richest wiring (the Mac's shows the overlay notices the states drive).
    let mut model = tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model(
        &Localizer::with_locale("en"),
    );
    tessera_ui::preferences::capture::reference(&mut model);
    (state.prepare)(&mut model);
    model
}

#[test]
fn state_names_are_unique_and_found() {
    let mut seen = HashSet::new();
    for state in STATES {
        assert!(seen.insert(state.name), "duplicate state {}", state.name);
        assert_eq!(find(state.name).map(|s| s.name), Some(state.name));
    }
    assert!(find("no-such-state").is_none());
}

#[test]
fn every_state_opens_a_real_page_and_names_catalog_messages() {
    let ids: HashSet<&str> = message_ids().into_iter().collect();
    for state in STATES {
        assert!(
            SectionId::all().contains(&state.page),
            "{}: page is no section",
            state.name
        );
        for id in state
            .steps
            .iter()
            .filter_map(step_text)
            .filter_map(catalog_id)
        {
            assert!(ids.contains(id), "{}: `{id}` is no catalog id", state.name);
        }
        if let tessera_ui::preferences::capture::Shot::Sheet(title) = state.shot {
            assert!(ids.contains(title), "{}: sheet `{title}`", state.name);
        }
    }
}

#[test]
fn the_first_control_of_a_state_is_in_its_prepared_page() {
    for state in STATES {
        let Some(
            Step::Press(text, _)
            | Step::Keyboard(text, _)
            | Step::Flip(text, _)
            | Step::Segment(text)
            | Step::Type(text, _),
        ) = state
            .steps
            .iter()
            .find(|step| !matches!(step, Step::Wait(_)))
        else {
            continue;
        };
        let Some(id) = catalog_id(text) else { continue };
        // The window adds the foot of a page, which this tree does not have.
        if id == "ui-restore-page" {
            continue;
        }
        // These pages list the windows of the host, which a state does not carry.
        if matches!(state.page, SectionId::Session | SectionId::Rules) {
            continue;
        }
        let tree = page_tree(state.page, &prepared(state));
        // A filter chip names its count once it has one: "Conflicts" becomes "Conflicts (1)".
        let counted = id.replace("-group-", "-filter-");
        let found = tree.nodes().any(|node| {
            [&node.text, &node.accessible_name]
                .into_iter()
                .flatten()
                .any(|text| text.id == id || text.id == counted)
                || node.options.iter().any(|option| option.text.id == id)
        }) || tree.nodes().any(|node| node.id.to_string().contains(id));
        assert!(
            found,
            "{}: `{id}` is not in the {:?} page",
            state.name, state.page
        );
    }
}

/// A press goes to something a click activates: a group of the page stands open (a heading over
/// its rows) and takes no press, so a state that names one drives nothing.
#[test]
fn a_press_never_names_an_open_group() {
    for state in STATES {
        for step in state.steps {
            let (Step::Press(text, _) | Step::Keyboard(text, _)) = step else {
                continue;
            };
            let Some(id) = catalog_id(text) else { continue };
            // The window adds the foot of a page, which this tree does not have.
            if id == "ui-restore-page" {
                continue;
            }
            if matches!(state.page, SectionId::Session | SectionId::Rules) {
                continue;
            }
            let tree = page_tree(state.page, &prepared(state));
            let kinds: Vec<NodeKind> = tree
                .nodes()
                .filter(|node| {
                    [&node.text, &node.accessible_name]
                        .into_iter()
                        .flatten()
                        .any(|text| text.id == id)
                })
                .map(|node| node.kind)
                .collect();
            assert!(
                kinds.iter().any(|kind| *kind != NodeKind::Group),
                "{}: `{id}` names only an open group ({kinds:?}), which takes no press",
                state.name
            );
        }
    }
}

/// The reference model carries the one conflict of the prototype, on a command that moves a window
/// between areas: the Shortcuts tab counts it and About warns of it where the session has areas, and
/// neither does where it has none. The conflicts state shows one in every session.
#[test]
fn the_reference_conflict_shows_only_where_the_session_has_areas() {
    let counted = |model: &PreferencesModel| {
        [
            (SectionId::Shortcuts, "ui-shortcuts-filter-conflicts"),
            (SectionId::About, "hud-problem-keys"),
            (SectionId::About, "ui-about-health-shortcuts-collision"),
        ]
        .map(|(section, id)| {
            page_tree(section, model)
                .nodes()
                .filter_map(|node| node.text.as_ref())
                .any(|text| text.id == id)
        })
    };
    let mut model = tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model(
        &Localizer::with_locale("en"),
    );
    tessera_ui::preferences::capture::reference(&mut model);
    assert_eq!(counted(&model), [false; 3], "no areas");

    let conflicts = find("atalhos-conflitos").expect("the conflicts state");
    assert_eq!(counted(&prepared(conflicts)), [true; 3], "the state");

    model.general.unavailable.remove("workspaces.assignments");
    assert_eq!(counted(&model), [true; 3], "with areas");
}

/// The reference model carries the prototype's sample data, so every page the prototype draws
/// is offered and lists the same rows: the Pro pages, the custom scripts, the saved sessions,
/// and the two monitors by name and connector.
#[test]
fn the_reference_model_offers_every_prototype_page_with_its_sample_rows() {
    let mut model = tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model(
        &Localizer::with_locale("en"),
    );
    tessera_ui::preferences::preview_monitors(&mut model);
    tessera_ui::preferences::capture::reference(&mut model);

    assert!(
        model
            .features
            .shows(Some(tessera_ui::extension::Feature::CUSTOM_LAYOUTS)),
        "the custom layouts are granted"
    );
    let names = |rows: Vec<&str>| rows.join(", ");
    assert_eq!(
        names(
            model
                .layouts
                .custom_layouts
                .iter()
                .map(|r| r.name.as_str())
                .collect()
        ),
        "foco-central.js, grade-assimetrica.js"
    );
    assert_eq!(model.monitors[0].1, "Primary");
    assert_eq!(
        names(
            model
                .layout_suggestions
                .iter()
                .map(|r| r.name.as_str())
                .collect()
        ),
        "Primary (DP-2), Vertical (DP-0)"
    );
    let pending: Vec<_> = model.layout_suggestions.iter().map(|r| r.layout).collect();
    assert_eq!(
        pending,
        [Some(tessera_core::layout::LayoutId::Centered), None],
        "the prototype offers Centered for the primary monitor"
    );
}

#[test]
fn broken_configuration_and_stopped_on_every_page() {
    use tessera_ui::preferences::{
        ChangeFailure, ConfigurationFault, PreferencesChange as Change, SessionTerms,
        edit::Edit,
        pages::{
            notices::{
                state::{NoticesRequest, NoticesState},
                with_band,
            },
            shell,
        },
    };
    use tessera_ui::toolkit::component::{Look, NodeState};
    let l = localizer();
    for stopped in [false, true] {
        for (title, code) in [
            ("Line 14", Some("14  gap: ]")),
            ("Invalid gap", None),
            ("Cannot read", None),
            ("", None),
        ] {
            if title.is_empty() && !stopped {
                continue;
            }
            let mut model = PreferencesModel::new(&l);
            tessera_ui::preferences::capture::reference(&mut model);
            model.stopped = stopped;
            model.configuration_fault = (!title.is_empty()).then(|| ConfigurationFault {
                title: title.into(),
                code: code.map(str::to_owned),
                reason: "Invalid input".into(),
            });
            let mut notices = NoticesState::new(window_id(), content(), false, false);
            notices.follow_configuration(&model);
            let status = l.text(model.organization_warning().unwrap());
            let shell = shell::shell_with(
                |_| true,
                SectionId::Application,
                Some(false),
                &shell::ShellOptions {
                    pause_reason: model.pause_reason(),
                    ..Default::default()
                },
            );
            assert!(shell.get(&shell::paused_resume_id()).is_none());
            assert!(shell.nodes().any(|n| n.kind == NodeKind::Switch
                && !n.enabled
                && n.state == NodeState::Checked(false)));
            assert!(
                shell
                    .nodes()
                    .any(|n| n.text.as_ref().is_some_and(|s| s.resolve(&l) == status))
            );
            for &section in SectionId::all() {
                let tree = with_band(&page_tree(section, &model), &notices);
                let bands: Vec<_> = tree
                    .nodes()
                    .filter(|n| {
                        n.kind == NodeKind::Banner
                            && matches!(n.id.key("banner"), Some("configuration" | "stopped"))
                    })
                    .collect();
                assert_eq!(
                    bands.len(),
                    usize::from(stopped) + usize::from(!title.is_empty()),
                    "{section:?}"
                );
                if stopped {
                    let band = bands.last().unwrap();
                    assert_eq!(band.id.key("banner"), Some("stopped"));
                    assert_eq!(
                        notices.on_event(&band.children[1].id, Edit::Press),
                        Some(NoticesRequest::Resend(vec![Change::Relaunch]))
                    );
                }
                if !title.is_empty() {
                    let band = bands[0];
                    let lines = &band.children[0].children;
                    assert_eq!(lines[0].text.as_ref().unwrap().resolve(&l), title);
                    assert!(
                        lines
                            .iter()
                            .any(|n| n.text.as_ref().unwrap().resolve(&l) == "Invalid input")
                    );
                    assert_eq!(
                        lines.iter().find(|n| n.look == Look::Command).map(|n| n
                            .text
                            .as_ref()
                            .unwrap()
                            .resolve(&l)),
                        code.map(str::to_owned)
                    );
                    for (button, change) in
                        [(1, Change::OpenConfigFile), (2, Change::RetryConfiguration)]
                    {
                        assert_eq!(
                            notices.on_event(&band.children[button].id, Edit::Press),
                            Some(NoticesRequest::Resend(vec![change.clone()]))
                        );
                        notices.record(
                            &change,
                            &Err(ChangeFailure::Rejected("failed".into())),
                            SessionTerms::default(),
                        );
                        assert!(notices.toast().is_some());
                        notices.expire();
                    }
                }
                if section == SectionId::About {
                    let rows: Vec<_> = tree
                        .nodes()
                        .filter(|n| n.kind == NodeKind::ListRow)
                        .filter_map(|n| n.text.as_ref().map(|t| t.resolve(&l)))
                        .collect();
                    if stopped {
                        assert!(rows.contains(&l.text("ui-config-lost")), "{rows:?}");
                    }
                    if !title.is_empty() {
                        assert!(
                            rows.contains(&format!("{title} — Invalid input")),
                            "{rows:?}"
                        );
                    }
                    let health = l.text(if stopped {
                        "ui-config-no-contact"
                    } else {
                        "ui-config-state-paused"
                    });
                    assert!(
                        tree.nodes()
                            .any(|n| n.id.key("card") == Some("reconciliation")
                                && n.text.as_ref().is_some_and(|t| t.resolve(&l) == health))
                    );
                }
            }
        }
    }
}

/// A button that writes nothing helps the reader out of the state: it stays on.
#[test]
fn broken_configuration_leaves_the_buttons_that_write_nothing_on() {
    let l = localizer();
    let mut model = PreferencesModel::new(&l);
    tessera_ui::preferences::capture::reference(&mut model);
    model.configuration_fault = Some(tessera_ui::preferences::ConfigurationFault {
        title: "Line 14".into(),
        code: None,
        reason: "Invalid input".into(),
    });
    model.debug.log_folder = Some("/tmp/logs".into());
    model.debug.last_write_failure = Some("full".into());
    model.debug.file_warnings = vec![tessera_ui::preferences::FileWarning {
        row: "3  a - b".into(),
        ..Default::default()
    }];
    model.debug.first_arrangement_failure = Some("x".into());
    let mut on = std::collections::BTreeSet::new();
    let mut off = std::collections::BTreeSet::new();
    for &section in SectionId::all() {
        for node in page_tree(section, &model).nodes() {
            if node.kind == NodeKind::Button
                && let Some(text) = &node.text
            {
                let set = if node.enabled { &mut on } else { &mut off };
                set.insert(text.resolve(&l));
            }
        }
    }
    for text in [
        "Open the log folder",
        "View in Shortcuts",
        "View in the file",
        "View license",
        "Third-party licenses",
        "Quit Tessera",
        "Restart Tessera",
        "Refresh diagnostics",
        "Test notice",
        "Open folder",
        "Shortcut guide",
        "Register again",
    ] {
        assert!(on.contains(text), "{text} is off; on: {on:?}");
    }
    for text in ["Restore layouts…", "Try again", "Arrange again", "New rule"] {
        assert!(off.contains(text), "{text} is on; off: {off:?}");
    }
}

#[test]
fn new_version_captures_represent_one_time_checks_without_daily_consent() {
    use tessera_ui::preferences::{Updates, VersionAnswer};

    let offline = find("aplicativo-lista-de-versoes-nao-lida").expect("offline answer");
    assert_eq!(offline.page, SectionId::Application);
    assert_eq!(
        prepared(offline).general.updates,
        Updates {
            answer: VersionAnswer::Failed,
            ..Updates::default()
        }
    );

    let card = find("sobre-versao-nova").expect("release card");
    assert_eq!(card.page, SectionId::About);
    assert_eq!(
        prepared(card).general.updates,
        Updates {
            checked: true,
            available: Some("1.1".into()),
            ..Updates::default()
        }
    );
}

#[test]
fn areas_capture_shows_the_missing_integration_and_install_action() {
    let state = find("areas-sem-integracao").expect("missing integration capture");
    assert_eq!(state.page, SectionId::Session);
    let model = prepared(state);
    assert!(!model.debug.window_manager_reachable());
    let mut gnome = model.clone();
    gnome.about.window_manager = tessera_ui::preferences::WindowManagerId::GnomeShell;
    tessera_ui::preferences::capture::missing_integration(&mut gnome);
    for (model, title) in [
        (model, "ui-integration-script-missing"),
        (gnome, "ui-integration-shell-missing"),
    ] {
        let tree = page_tree(state.page, &model);
        for id in [title, "ui-integration-action-install"] {
            assert!(
                tree.nodes()
                    .any(|node| node.text.as_ref().is_some_and(|text| text.id == id)),
                "missing {id} on Areas and windows"
            );
        }
    }
}

#[test]
fn the_states_of_the_first_start_open_its_window_and_say_what_is_missing() {
    use tessera_ui::preferences::welcome;
    let [ready, missing] = ["boas-vindas", "boas-vindas-sem-integracao"].map(|name| {
        let state = find(name).expect("a state of the first start");
        assert_eq!(state.action(), tessera_ui::PREFERENCES_ACTION);
        state
    });
    let mut linux = prepared(ready);
    linux.about.window_manager = tessera_ui::preferences::WindowManagerId::KWin;
    (missing.prepare)(&mut linux);
    for (model, notice) in [
        (prepared(ready), None),
        (linux, Some("integration")),
        (prepared(missing), Some("missing")),
    ] {
        let tree = Tree::of(welcome::tree(&model).expect("the first question is open"));
        let main = tree.get(&welcome::main_button()).expect("the main button");
        assert!(main.enabled, "{notice:?}");
        for part in ["integration", "missing"] {
            let shown = tree.get(&welcome::id().child(part)).is_some();
            assert_eq!(shown, notice == Some(part), "{part} for {notice:?}");
        }
    }
}

#[test]
fn integration_old_and_disabled_states_show_their_texts_on_gnome_and_kde() {
    // The Areas page offers the integration band with the reason the session gives
    // (like the missing test checks `missing`), not the state sentence the About
    // group shows: outdated/off differ per desktop.
    for (name, gnome_id, kde_id) in [
        (
            "areas-integracao-antiga",
            "ui-integration-shell-old",
            "ui-integration-script-old",
        ),
        (
            "areas-integracao-desligada",
            "ui-integration-shell-off",
            "ui-integration-script-off",
        ),
    ] {
        let state = find(name).expect(name);
        for (wm, expected_id) in [
            (
                tessera_ui::preferences::WindowManagerId::GnomeShell,
                gnome_id,
            ),
            (tessera_ui::preferences::WindowManagerId::KWin, kde_id),
        ] {
            let mut model = prepared(state);
            model.about.window_manager = wm;
            (state.prepare)(&mut model);
            let tree = page_tree(state.page, &model);
            assert!(
                tree.nodes()
                    .any(|node| node.text.as_ref().is_some_and(|t| t.id == expected_id)),
                "{name} missing {expected_id}"
            );
        }
    }
}

#[test]
fn core_empty_error_and_problem_states_show_their_texts() {
    for (name, expected) in [
        ("areas-erro-na-configuracao", "ui-config-paused"),
        ("areas-contato-perdido", "ui-config-stopped"),
        ("sobre-erro-na-configuracao", "ui-config-paused"),
        ("sobre-problemas", "ui-about-warning-save-failed-title"),
        ("sobre-tamanhos-nao-guardados", "hud-problem-sizes"),
        ("regras-nenhuma", "ui-rules-empty-action"),
    ] {
        let state = find(name).expect(name);
        let model = prepared(state);
        let tree = page_tree(state.page, &model);
        let shown = tree
            .nodes()
            .any(|node| node.text.as_ref().is_some_and(|t| t.id == expected))
            || model
                .organization_warning()
                .is_some_and(|id| id.as_str() == expected);
        assert!(shown, "{name} missing {expected}");
    }
    // The layouts-full notice is a refusal: the page shows it only after the
    // session refuses a main-pane count for lack of room, so drive that here.
    {
        let state = find("layouts-nao-cabe-mais-uma").expect("layouts-nao-cabe-mais-uma");
        let model = prepared(state);
        let draft: Snapshot = {
            let model = model.clone();
            Box::new(move || {
                let mut ui = UiModel::for_locale(model.locale);
                ui.preferences = model.clone();
                PreferencesDraft::from_model(ui)
            })
        };
        let mut rig = Rig::new(
            LayoutsPageState::<Plain>::new(content(), localizer(), draft)
                .expect("layouts page builds"),
            |_| {
                Err(ChangeFailure::NoRoom {
                    message: "no room".to_owned(),
                    output: "DP-2".to_owned(),
                })
            },
        );
        let count = detail_id(&page_id(&content()))
            .child("main-area")
            .keyed("row", ControlId::MainPaneCount.id())
            .child("control");
        rig.on_event(&count, Edit::Number(2));
        let reason = rig.tree().nodes().find_map(|node| {
            node.text
                .clone()
                .filter(|t| t.id == "ui-layouts-count-no-room-on")
        });
        assert_eq!(
            reason,
            Some(
                TextRef::new(tessera_i18n::ids::UI_LAYOUTS_COUNT_NO_ROOM_ON)
                    .arg("count", TextArg::Count(2))
                    .arg("output", TextArg::Data("DP-2".to_owned()))
            ),
            "layouts-nao-cabe-mais-uma missing its count refusal"
        );
    }
    // Tiling off lives in the window header, not page content: keep its coverage
    // here via the shell instead of dropping the state.
    {
        let state = find("areas-organizacao-desativada").expect("areas-organizacao-desativada");
        let model = prepared(state);
        assert!(
            !model.tiling_enabled,
            "organization off prepares tiling off"
        );
        let shell = tessera_ui::preferences::pages::shell::shell_with(
            |_| true,
            SectionId::Session,
            Some(model.tiling_enabled),
            &Default::default(),
        );
        assert!(
            shell.nodes().any(|node| node
                .text
                .as_ref()
                .is_some_and(|t| t.id == "ui-header-tiling-off")),
            "areas-organizacao-desativada missing ui-header-tiling-off"
        );
    }
}
