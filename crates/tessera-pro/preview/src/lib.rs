// SPDX-License-Identifier: Elastic-2.0
//! The Pro composition of the provider preferences previews, for the prototype parity gate.
//!
//! Each provider example uses [`for_capture`] to run with the Pro sections, icons and catalog.
//! Only Activate uses Free. Feature pages show the licensed sample data.

use tessera_core::profiles::{
    Finding, LocalMinute, LocalTime, TimeCondition, Trigger, UnknownReason, Verdict, Weekday,
};
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::profiles_pane::{ProfileRow, ProfilesPaneModel};
use tessera_pro::preferences::sync_pane::SyncPaneModel;
use tessera_pro::preferences::window_sessions_pane::{WindowSessionRow, WindowSessionsPaneModel};
use tessera_pro::preferences::{self, agents, profiles, sync, window_sessions};
use tessera_ui::extension::set_page_state;
use tessera_ui::preferences::capture::{self, Mode, State, Step};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel, SessionKind};
use tessera_ui_test_support::test_support::extension::PreviewExtension;

/// The capture states of the Pro pages. The table of the core cannot name them.
static STATES: &[State] = &[
    capture::with(
        agents_on,
        capture::on("agentes-de-ia-ligado", agents::SECTION, Mode::Reject, &[]),
    ),
    capture::with(
        agents_on,
        capture::sheet(
            "ui-mcp-connect-title",
            capture::on(
                "agentes-de-ia-conectar-um-agente",
                agents::SECTION,
                Mode::Reject,
                &[capture::press("ui-mcp-connect-button"), Step::Wait(1000)],
            ),
        ),
    ),
    capture::with(
        agents_on,
        capture::sheet(
            "ui-mcp-connect-title",
            capture::on(
                "agentes-de-ia-conectar-codex",
                agents::SECTION,
                Mode::Reject,
                &[
                    capture::press("ui-mcp-connect-button"),
                    Step::Wait(500),
                    Step::Press(capture::Text::Lit("Codex"), 0),
                ],
            ),
        ),
    ),
    capture::with(
        agents_on,
        capture::sheet(
            "ui-mcp-connect-title",
            capture::on(
                "agentes-de-ia-conectar-claude-desktop",
                agents::SECTION,
                Mode::Reject,
                &[
                    capture::press("ui-mcp-connect-button"),
                    Step::Wait(500),
                    Step::Press(capture::Text::Lit("Claude Desktop"), 0),
                ],
            ),
        ),
    ),
    capture::with(
        agents_on,
        capture::sheet(
            "ui-mcp-connect-title",
            capture::on(
                "agentes-de-ia-conectar-other",
                agents::SECTION,
                Mode::Reject,
                &[
                    capture::press("ui-mcp-connect-button"),
                    Step::Wait(500),
                    capture::press("ui-mcp-other"),
                ],
            ),
        ),
    ),
    capture::with(
        agents_on,
        capture::sheet(
            "ui-mcp-connect-title",
            capture::on(
                "agentes-de-ia-conectar-other-json",
                agents::SECTION,
                Mode::Reject,
                &[
                    capture::press("ui-mcp-connect-button"),
                    Step::Wait(500),
                    capture::press("ui-mcp-other"),
                    Step::Wait(300),
                    capture::press("ui-mcp-connect-format-json"),
                ],
            ),
        ),
    ),
    capture::with(
        agents_two,
        capture::on(
            "agentes-de-ia-dois-agentes",
            agents::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        agents_two,
        capture::sheet(
            "ui-mcp-activity-title",
            capture::on(
                "agentes-de-ia-atividade",
                agents::SECTION,
                Mode::Reject,
                &[capture::press("ui-mcp-see-all"), Step::Wait(1000)],
            ),
        ),
    ),
    capture::with(
        agents_failed,
        capture::on(
            "agentes-de-ia-conexao-nao-abriu",
            agents::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        sessions_empty,
        capture::on(
            "sessoes-de-janelas-nenhuma-salva",
            window_sessions::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::on(
        "sessoes-de-janelas-salvar",
        window_sessions::SECTION,
        Mode::Reject,
        &[capture::press("ui-working-choose"), Step::Wait(500)],
    ),
    capture::on(
        "sessoes-de-janelas-renomear",
        window_sessions::SECTION,
        Mode::Reject,
        &[capture::press("ui-window-sessions-rename"), Step::Wait(500)],
    ),
    capture::on(
        "sessoes-de-janelas-excluir",
        window_sessions::SECTION,
        Mode::Reject,
        &[capture::press("ui-window-sessions-delete"), Step::Wait(500)],
    ),
    capture::on(
        "sessoes-de-janelas-gravando-atalho",
        window_sessions::SECTION,
        Mode::Reject,
        &[
            Step::Press(capture::Text::Named("ui-working-set-for", &["name"]), 0),
            Step::Wait(500),
        ],
    ),
    capture::with(
        sync_empty,
        capture::on("sincronizacao-sem-pasta", sync::SECTION, Mode::Reject, &[]),
    ),
    capture::with(
        sync_lost,
        capture::on(
            "sincronizacao-pasta-sumiu",
            sync::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        sync_update,
        capture::on(
            "sincronizacao-outro-desatualizado",
            sync::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        sync_outdated,
        capture::on(
            "sincronizacao-este-desatualizado",
            sync::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        sync_clean,
        capture::on(
            "sincronizacao-sem-conflito",
            sync::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        profiles_empty,
        capture::on(
            "perfis-de-contexto-nenhum",
            profiles::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        profiles_manual,
        capture::on(
            "perfis-de-contexto-escolhido-a-mao",
            profiles::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        profiles_evening,
        capture::on(
            "perfis-de-contexto-noite",
            profiles::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        profiles_meeting,
        capture::on(
            "perfis-de-contexto-reuniao",
            profiles::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::sheet(
        "ui-pe-new",
        capture::on(
            "perfis-de-contexto-novo",
            profiles::SECTION,
            Mode::Reject,
            &[capture::press("ui-pe-new"), Step::Wait(1000)],
        ),
    ),
    capture::sheet(
        "ui-pe-edit",
        capture::on(
            "perfis-de-contexto-editar",
            profiles::SECTION,
            Mode::Reject,
            &[capture::press("ui-pe-edit"), Step::Wait(1000)],
        ),
    ),
    capture::sheet(
        "ui-pe-confirm",
        capture::on(
            "perfis-de-contexto-apagar",
            profiles::SECTION,
            Mode::Reject,
            &[
                capture::press("ui-pe-edit"),
                Step::Wait(500),
                capture::press("ui-pe-delete"),
                Step::Wait(1000),
            ],
        ),
    ),
    capture::with(
        pro_active,
        capture::on(
            "pro-ativo",
            tessera_pro::preferences::pro::SECTION,
            Mode::Reject,
            &[],
        ),
    ),
    capture::with(
        pro_active,
        capture::sheet(
            "ui-pro-remove-confirm",
            capture::on(
                "pro-remover-chave",
                tessera_pro::preferences::pro::SECTION,
                Mode::Reject,
                &[
                    capture::press("ui-preferences-license-remove"),
                    Step::Wait(1000),
                ],
            ),
        ),
    ),
];

/// The agents can connect, and none did yet.
fn agents_on(model: &mut PreferencesModel) {
    capture::keep(model, &PreferencesChange::SetMcpEnabled(true));
}

fn agents_two(model: &mut PreferencesModel) {
    use tessera_core::mcp::activity::{Action, ActionResult, Agent};
    agents_on(model);
    let now = std::time::Instant::now();
    model.general.agent_activity.agents = vec![
        Agent {
            name: "Claude Code".to_owned(),
            connected: true,
            seen: now,
        },
        Agent {
            name: "Codex".to_owned(),
            connected: false,
            seen: now,
        },
    ];
    model.general.agent_activity.actions = vec![Action {
        number: 1,
        agent: "Claude Code".to_owned(),
        permission: "read",
        result: ActionResult::Done,
        at: now,
    }];
}

fn agents_failed(model: &mut PreferencesModel) {
    model.general.mcp_enabled = true;
    model.general.mcp_listener = tessera_ui::preferences::McpListenerState::Failed;
    model.general.mcp_listener_failure = Some("address already in use".to_owned());
}

fn sessions_empty(model: &mut PreferencesModel) {
    set_page_state(
        model,
        window_sessions::SECTION,
        &WindowSessionsPaneModel::default(),
    );
}

fn sync_empty(model: &mut PreferencesModel) {
    set_page_state(model, sync::SECTION, &SyncPaneModel::default());
}

fn sync_lost(model: &mut PreferencesModel) {
    let mut pane: SyncPaneModel = tessera_ui::extension::page_state(model, sync::SECTION);
    pane.unreachable = true;
    pane.conflicts.clear();
    set_page_state(model, sync::SECTION, &pane);
}

fn sync_update(model: &mut PreferencesModel) {
    let mut pane: SyncPaneModel = tessera_ui::extension::page_state(model, sync::SECTION);
    pane.conflicts.clear();
    if let Some(computer) = pane.machines.first_mut() {
        computer.format = 1;
    }
    set_page_state(model, sync::SECTION, &pane);
}

fn sync_outdated(model: &mut PreferencesModel) {
    let mut pane: SyncPaneModel = tessera_ui::extension::page_state(model, sync::SECTION);
    pane.conflicts.clear();
    if let Some(computer) = pane.machines.first_mut() {
        computer.format = 99;
    }
    set_page_state(model, sync::SECTION, &pane);
}

fn sync_clean(model: &mut PreferencesModel) {
    let mut pane: SyncPaneModel = tessera_ui::extension::page_state(model, sync::SECTION);
    pane.conflicts.clear();
    set_page_state(model, sync::SECTION, &pane);
}

fn profiles_empty(model: &mut PreferencesModel) {
    set_page_state(model, profiles::SECTION, &ProfilesPaneModel::default());
}

fn profiles_manual(model: &mut PreferencesModel) {
    let mut pane: ProfilesPaneModel = tessera_ui::extension::page_state(model, profiles::SECTION);
    pane.manual = true;
    pane.active = Some("evening".to_owned());
    set_page_state(model, profiles::SECTION, &pane);
}

fn profiles_evening(model: &mut PreferencesModel) {
    let mut pane: ProfilesPaneModel = tessera_ui::extension::page_state(model, profiles::SECTION);
    pane.active = Some("evening".to_owned());
    set_page_state(model, profiles::SECTION, &pane);
}

fn profiles_meeting(model: &mut PreferencesModel) {
    let mut pane: ProfilesPaneModel = tessera_ui::extension::page_state(model, profiles::SECTION);
    pane.active = Some("meeting".to_owned());
    set_page_state(model, profiles::SECTION, &pane);
}

fn pro_active(model: &mut PreferencesModel) {
    preferences::set_access(
        model,
        &FeatureAccess::offered(ProStatus::Licensed {
            holder: Some("Alex Exemplo".to_owned()),
        }),
    );
}
/// Selects the state for a provider capture from `TESSERA_PREVIEW_PAGE`.
#[must_use]
pub fn for_capture() -> PreviewExtension {
    let page = std::env::var("TESSERA_PREVIEW_PAGE").unwrap_or_default();
    let switch_to = std::env::var("TESSERA_PREVIEW_SWITCH_TO").ok();
    for_capture_page(capture_page(&page, switch_to.as_deref()))
}

fn capture_page<'a>(page: &'a str, switch_to: Option<&'a str>) -> &'a str {
    switch_to
        .filter(|target| !target.is_empty())
        .unwrap_or(page)
}

/// The capture state for one page, with the sample rows kept.
#[must_use]
pub fn for_capture_page(page: &str) -> PreviewExtension {
    let reference = match page {
        "pro" => reference_free,
        _ => reference,
    };
    with_reference(reference)
}

fn with_reference(reference: fn(&mut PreferencesModel)) -> PreviewExtension {
    tessera_pro::i18n::register();
    // A second registration in one process is refused; the first one stays.
    let _ = tessera_ui::register_sections(&preferences::SECTIONS);
    let _ = tessera_ui::extension::register_icons(preferences::ICONS);
    capture::register_states(STATES);
    PreviewExtension {
        sections: preferences::pages(),
        reference,
    }
}

/// The licensed state and the prototype's sample rows of the Pro pages.
pub fn reference(model: &mut PreferencesModel) {
    model.program_license = tessera_pro::PROGRAM_LICENSE;
    preferences::set_access(
        model,
        &FeatureAccess::offered(ProStatus::Licensed {
            holder: Some("Alex Exemplo".to_owned()),
        }),
    );
    reference_profiles(model);

    let five_minutes_ago = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_secs() - 5 * 60);
    let (folder, own, other) = match model.about.session {
        SessionKind::MacosAqua { .. } => ("~/Sync/tessera", "desk · macOS", "Windows"),
        SessionKind::Windows { .. } => (r"C:\Users\ana\Sync\tessera", "desk · Windows", "macOS"),
        SessionKind::Desktop { .. } | SessionKind::Unreported => {
            ("~/Sync/tessera", "desk · Linux", "macOS")
        }
    };
    set_page_state(
        model,
        sync::SECTION,
        &SyncPaneModel {
            enabled: true,
            folder: Some(folder.to_owned()),
            machine: Some(own.to_owned()),
            last_export_minutes: Some(3),
            last_import_minutes: Some(5),
            machines: vec![tessera_pro::preferences::sync_pane::SyncComputer {
                label: "laptop".into(),
                machine: "8c41d07e".into(),
                system: Some(other.into()),
                format: 2,
                imported_at: Some(five_minutes_ago),
                ..Default::default()
            }],
            conflicts: [
                (
                    "window-margin-size",
                    serde_json::json!(10),
                    serde_json::json!(16),
                ),
                (
                    "layouts",
                    serde_json::json!(["tall", "wide", "column", "maximized"]),
                    serde_json::json!(["tall", "column"]),
                ),
            ]
            .into_iter()
            .map(
                |(key, local, remote)| tessera_pro::preferences::sync_pane::SyncConflict {
                    key: key.into(),
                    label: "laptop".into(),
                    local: Some(local),
                    remote: Some(remote),
                    ..Default::default()
                },
            )
            .collect(),
            ..SyncPaneModel::default()
        },
    );
    set_page_state(
        model,
        window_sessions::SECTION,
        &WindowSessionsPaneModel {
            sessions: [("work", 7, "12/12 09:14"), ("writing", 2, "10/12 18:40")]
                .map(|(name, entries, saved_at)| WindowSessionRow {
                    name: name.to_owned(),
                    entries,
                    saved_at: saved_at.to_owned(),
                })
                .to_vec(),
            misnamed_files: Vec::new(),
            restoring: false,
            report: None,
            windows: vec![(9, "Editor".into())],
            shortcuts: [("work".to_owned(), "<Control><Alt>1".to_owned())].into(),
            ..Default::default()
        },
    );
    model.general.mcp_tools = tessera_pro::mcp::tool_rows().collect();
}

/// Activate before a key is entered.
fn reference_free(model: &mut PreferencesModel) {
    model.program_license = tessera_pro::PROGRAM_LICENSE;
    for section in [
        sync::SECTION,
        profiles::SECTION,
        window_sessions::SECTION,
        preferences::agents::SECTION,
    ] {
        model.pages.remove(section.id());
    }
    preferences::set_access(
        model,
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
}

/// The profiles of the prototype, in the words that the session gives the page.
fn reference_profiles(model: &mut PreferencesModel) {
    let minute =
        |hour, minute| LocalMinute::from_hm(hour, minute).expect("sample profile time is valid");
    let owned = |items: &[&str]| items.iter().map(|item| (*item).to_owned()).collect();
    // What the network source of each system says of a Wi-Fi name.
    let wifi = match std::env::consts::OS {
        "linux" => None,
        "macos" => Some(UnknownReason::PermissionMissing),
        _ => Some(UnknownReason::Unsupported),
    };
    set_page_state(
        model,
        profiles::SECTION,
        &ProfilesPaneModel {
            active: Some("docked".to_owned()),
            reason: tessera_pro::preferences::profiles_pane::ProfileReason::Matched,
            rows: vec![
                ProfileRow {
                    name: "docked".to_owned(),
                    priority: 30,
                    changes: owned(&[
                        "DP-0: Rows",
                        "DP-2: Main on left",
                        "Gap between windows (px): 12",
                        "float-small-dialogs: off",
                    ]),
                    error: None,
                },
                ProfileRow {
                    name: "evening".to_owned(),
                    priority: 20,
                    changes: owned(&["Gap between windows (px): 4"]),
                    error: None,
                },
                ProfileRow {
                    name: "meeting".to_owned(),
                    priority: 10,
                    changes: owned(&["Your cycle: Maximized"]),
                    error: None,
                },
                ProfileRow {
                    name: "broken".to_owned(),
                    error: Some("priority must be between 0 and 100, not 140.".to_owned()),
                    ..ProfileRow::default()
                },
            ],
            verdicts: vec![
                Verdict::Active,
                Verdict::Failed(vec![(Trigger::Time, None)]),
                Verdict::Failed(vec![(Trigger::FocusedApp, None), (Trigger::Network, wifi)]),
            ],
            findings: vec![
                vec![Finding::Connected(owned(&["DP-2", "DP-0"]))],
                vec![Finding::OutOfTime {
                    now: LocalTime {
                        day: Weekday::Tue,
                        minute: minute(14, 32),
                    },
                    when: TimeCondition {
                        days: Weekday::ALL.iter().copied().collect(),
                        from: minute(18, 0),
                        to: minute(23, 30),
                    },
                }],
                vec![
                    Finding::NotInFocus("zoom*".to_owned()),
                    wifi.map_or_else(
                        || Finding::OtherNetwork("Office*".to_owned()),
                        |why| Finding::NameUnknown("Office*".to_owned(), why),
                    ),
                ],
            ],
            ..ProfilesPaneModel::default()
        },
    );
}

#[cfg(test)]
mod profile_capture {
    use super::*;
    use tessera_pro::preferences::profiles_pane::ProfileReason;

    #[test]
    fn docked_is_active_because_its_conditions_hold() {
        let extension = for_capture_page("profiles");
        let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        let pane: ProfilesPaneModel = tessera_ui::extension::page_state(&model, profiles::SECTION);

        assert_eq!(pane.active.as_deref(), Some("docked"));
        assert_eq!(pane.reason, ProfileReason::Matched);
        assert!(!pane.manual);
    }
}

#[cfg(test)]
mod iced_capture;

#[cfg(test)]
mod tests {
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;

    /// The gate photographs every Pro page: each one is offered in the preview's state.
    #[test]
    fn every_pro_page_is_offered_in_the_preview_state() {
        let extension = super::with_reference(super::reference);
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        for slug in ["pro", "sync", "agents", "window-sessions", "profiles"] {
            let section = SectionId::from_id(slug).unwrap_or_else(|| panic!("{slug} registered"));
            assert!(section.offered(&model), "{slug} is not offered");
        }
        assert_eq!(extension.sections.len(), 5);
    }

    /// The page of the agents has the button that the sheet state presses, and the press opens the sheet.
    #[test]
    fn the_connect_state_opens_its_sheet_from_the_agents_page() {
        use tessera_pro::preferences::agents_state::AgentsPageState;
        use tessera_ui::preferences::capture::{Shot, Step, find};
        use tessera_ui::preferences::{edit::Edit, pages::driver::PreferencesPage};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        let extension = super::for_capture_page("agents");
        let localizer = Localizer::with_locale("en");
        let state = find("agentes-de-ia-conectar-um-agente").expect("a contributed state");
        assert_eq!(state.page.id(), "agents");
        let mut model = PreferencesModel::new(&localizer);
        (state.prepare)(&mut model);
        (extension.reference)(&mut model);
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let mut page = AgentsPageState::new(content, std::rc::Rc::new(move || model.clone()))
            .expect("the page builds");
        let ([Step::Press(button, 0), Step::Wait(_)], Shot::Sheet(title)) =
            (state.steps, state.shot)
        else {
            panic!("the state presses one button and shows a sheet");
        };
        let needle = button.needle(&localizer);
        let buttons: Vec<NodeId> = page
            .tree()
            .nodes()
            .filter(|node| {
                node.text
                    .as_ref()
                    .is_some_and(|text| needle.matches(&text.resolve(&localizer), false))
            })
            .map(|node| node.id.clone())
            .collect();
        assert_eq!(buttons.len(), 1);
        page.handle_event(&buttons[0], Edit::Press)
            .expect("a press");
        let sheet = page.dialog().expect("the sheet is open");
        assert!(sheet.nodes().any(|node| {
            node.text
                .as_ref()
                .is_some_and(|text| text.resolve(&localizer) == localizer.text(title))
        }));
    }

    /// The merged default stays licensed with the licensed Sync pane, so the gate's
    /// non-capture uses keep the licensed fixture.
    #[test]
    fn default_reference_stays_licensed_with_seeded_sync() {
        let extension = super::with_reference(super::reference);
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        assert_eq!(
            tessera_pro::preferences::access(&model)
                .access(tessera_pro::access::ProFeature::ContextProfiles),
            tessera_pro::access::Access::Available
        );
        let sync: tessera_pro::preferences::sync_pane::SyncPaneModel =
            tessera_ui::extension::page_state(&model, tessera_pro::preferences::sync::SECTION);
        assert_eq!(sync.folder.as_deref(), Some("~/Sync/tessera"));
        assert_eq!(sync.machine.as_deref(), Some("desk · Linux"));
        assert_eq!(sync.machines[0].label, "laptop");
        assert_eq!(sync.conflicts.len(), 2);
    }

    /// The folder and the computers are the ones the prototype shows on that system.
    #[test]
    fn the_sync_sample_follows_the_system_of_the_session() {
        use tessera_ui::preferences::SessionKind;
        for (session, wanted) in [
            (
                SessionKind::Windows { major: 11 },
                [r"C:\Users\ana\Sync\tessera", "desk · Windows", "macOS"],
            ),
            (
                SessionKind::MacosAqua { major: 27 },
                ["~/Sync/tessera", "desk · macOS", "Windows"],
            ),
        ] {
            let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
            model.about.session = session;
            super::reference(&mut model);
            let sync: tessera_pro::preferences::sync_pane::SyncPaneModel =
                tessera_ui::extension::page_state(&model, tessera_pro::preferences::sync::SECTION);
            assert_eq!(
                [sync.folder, sync.machine, sync.machines[0].system.clone()],
                wanted.map(|text| Some(text.to_owned()))
            );
        }
    }

    /// A switch back to Activate also drops the seeded feature pages.
    #[test]
    fn only_activate_uses_the_free_state() {
        for page in ["pro", "profiles", "sync", "window-sessions", "agents"] {
            let extension = super::for_capture_page(page);
            let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
            super::reference(&mut model);
            (extension.reference)(&mut model);
            for descriptor in tessera_pro::preferences::SECTIONS {
                assert_eq!(
                    descriptor.id.offered(&model),
                    page != "pro" || descriptor.slug == "pro",
                    "{page} / {}",
                    descriptor.slug
                );
            }
            for feature in tessera_pro::access::ProFeature::ALL {
                assert_eq!(
                    model.features.shows(Some(feature.feature())),
                    page != "pro",
                    "{page}"
                );
            }
        }
    }

    /// The switch-target selection needs no process environment: a non-empty target wins,
    /// anything else falls back to the page.
    #[test]
    fn capture_page_prefers_non_empty_switch_target() {
        for (page, switch_to, expected) in [
            ("shortcuts", Some("profiles"), "profiles"),
            ("profiles", Some("sync"), "sync"),
            ("shortcuts", Some(""), "shortcuts"),
            ("sync", None, "sync"),
            ("pro", None, "pro"),
        ] {
            assert_eq!(super::capture_page(page, switch_to), expected);
        }
    }

    /// The support page the gate photographs carries every string the prototype's checklist expects
    /// (`support-*.checklist.json`, rule `copy`). This is the tree the providers realize, not a dump.
    #[test]
    fn support_preview_matches_the_prototype_copy() {
        let extension = super::for_capture_page("pro");
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        (extension.reference)(&mut model);
        let page = tessera_pro::preferences::pro::page(
            &tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences),
            &model,
            &tessera_pro::preferences::pro::KeyDraft::default(),
        );
        let mut found = Vec::new();
        fn walk(
            node: &tessera_ui::toolkit::component::TreeNode,
            localizer: &Localizer,
            found: &mut Vec<String>,
        ) {
            if let Some(text) = &node.text {
                found.push(text.resolve(localizer));
            }
            for child in &node.children {
                walk(child, localizer, found);
            }
        }
        walk(&page, &localizer, &mut found);
        for expected in [
            "Free mode",
            "Buy Tessera Pro",
            "Write your own rules for placing windows.",
            "Save combinations of layouts to reuse.",
            "Switch settings as your work context changes.",
            "Activate",
            "Recover key",
        ] {
            assert!(
                found.iter().any(|text| text == expected),
                "{expected}: {found:?}"
            );
        }
    }

    /// The sync page the gate photographs carries every string the prototype's checklist expects
    /// (`sync-*.checklist.json`, rule `copy`). This is the tree the providers realize, not a dump.
    #[test]
    fn sync_preview_matches_the_prototype_copy() {
        let extension = super::for_capture_page("sync");
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        (extension.reference)(&mut model);
        let page = tessera_pro::preferences::sync::page(
            &tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences),
            &model,
        );
        let mut found = Vec::new();
        fn walk(
            node: &tessera_ui::toolkit::component::TreeNode,
            localizer: &Localizer,
            found: &mut Vec<String>,
        ) {
            if let Some(text) = &node.text {
                found.push(text.resolve(localizer));
            }
            for child in &node.children {
                walk(child, localizer, found);
            }
        }
        walk(&page, &localizer, &mut found);
        for expected in [
            "Use the same settings on macOS, Windows and Linux through a folder of yours.",
            "Change folder…",
            "Turn off",
            "Last change received 5 min ago",
            "Goes to every computer",
            "Stays on this computer",
            "Window sessions and context profiles",
            "Preferences style",
            "The folder holds your settings as plain, unencrypted files. Saved sessions name the applications you use.",
        ] {
            assert!(
                found.iter().any(|text| text == expected),
                "{expected}: {found:?}"
            );
        }
    }

    /// The window sessions page the gate photographs carries every string the prototype's
    /// checklist expects (`sessions-*.checklist.json`, rule `copy`).
    #[test]
    fn sessions_preview_matches_the_prototype_copy() {
        let extension = super::for_capture_page("window-sessions");
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        (extension.reference)(&mut model);
        let page = tessera_pro::preferences::window_sessions::page(
            &tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences),
            &model,
            &Default::default(),
        );
        let tree = tessera_ui::toolkit::component::Tree::new(page).expect("one page");
        let found: Vec<String> = tree
            .nodes()
            .filter_map(|node| node.text.as_ref())
            .map(|text| text.resolve(&localizer))
            .collect();
        for expected in [
            "Save your open applications and where each window is, and restore them later.",
            "Open windows",
            "Save what is open now…",
            "When restoring, opens installed applications that are not running.",
            "7 windows · saved 12/12 09:14",
            "Change",
            "Remove",
            "Open",
            "Set shortcut",
            "Rename",
            "Delete",
            "2 windows · saved 10/12 18:40",
        ] {
            assert!(
                found.iter().any(|text| text == expected),
                "{expected}: {found:?}"
            );
        }
    }

    #[test]
    fn profiles_capture_grants_access_without_losing_sample_rows() {
        let extension = super::for_capture_page("profiles");
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        let section =
            SectionId::from_id("profiles").unwrap_or_else(|| panic!("profiles registered"));
        assert!(
            section.offered(&model),
            "the licensed Profiles page stays offered"
        );
        assert_eq!(
            tessera_pro::preferences::access(&model)
                .access(tessera_pro::access::ProFeature::ContextProfiles),
            tessera_pro::access::Access::Available
        );
        let profiles: tessera_pro::preferences::profiles_pane::ProfilesPaneModel =
            tessera_ui::extension::page_state(&model, tessera_pro::preferences::profiles::SECTION);
        assert_eq!(profiles.rows.len(), 4);
        assert_eq!(profiles.verdicts.len(), 3, "one for each valid profile");
        assert_eq!(
            profiles.findings.len(),
            3,
            "one list for each valid profile"
        );

        let extension = super::for_capture_page("sync");
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        assert_eq!(
            tessera_pro::preferences::access(&model)
                .access(tessera_pro::access::ProFeature::ContextProfiles),
            tessera_pro::access::Access::Available
        );
    }

    #[test]
    fn gate_switch_target_selects_profiles_and_direct_preview_falls_back_to_page() {
        let page = super::capture_page("shortcuts", Some("profiles"));
        assert_eq!(page, "profiles");

        let extension = super::for_capture_page(page);
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        assert_eq!(
            tessera_pro::preferences::access(&model)
                .access(tessera_pro::access::ProFeature::ContextProfiles),
            tessera_pro::access::Access::Available
        );

        assert_eq!(super::capture_page("profiles", None), "profiles");
        assert_eq!(super::capture_page("shortcuts", None), "shortcuts");
    }
    #[test]
    fn for_capture_reads_page_and_switch_target_from_its_process_environment() {
        let executable = std::env::current_exe().expect("test binary path");
        for (page, switch_to, expected_access) in [
            ("shortcuts", Some("profiles"), "available"),
            ("shortcuts", Some(""), "available"),
            ("sync", None, "available"),
            ("pro", None, "locked"),
            ("shortcuts", Some("sync"), "available"),
        ] {
            let mut command = std::process::Command::new(&executable);
            command
                .args([
                    "--exact",
                    "tests::for_capture_observes_process_environment",
                    "--ignored",
                    "--nocapture",
                ])
                .env("TESSERA_PREVIEW_PAGE", page)
                .env("TESSERA_PREVIEW_EXPECT_ACCESS", expected_access);
            if let Some(switch_to) = switch_to {
                command.env("TESSERA_PREVIEW_SWITCH_TO", switch_to);
            } else {
                command.env_remove("TESSERA_PREVIEW_SWITCH_TO");
            }
            let output = command.output().expect("spawn capture test process");
            let child_runs = String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter(|line| *line == "TESSERA_CAPTURE_ENV_CHILD_RAN")
                .count();
            assert_eq!(
                child_runs,
                1,
                "child test did not run for {page} / {switch_to:?}; stdout: {}; stderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                output.status.success(),
                "capture failed for {page} / {switch_to:?}; stdout: {}; stderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[test]
    #[ignore = "runs in an isolated subprocess with capture environment set"]
    fn for_capture_observes_process_environment() {
        println!("TESSERA_CAPTURE_ENV_CHILD_RAN");
        let extension = super::for_capture();
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        (extension.reference)(&mut model);
        let access = tessera_pro::preferences::access(&model)
            .access(tessera_pro::access::ProFeature::ContextProfiles);
        let expected = match std::env::var("TESSERA_PREVIEW_EXPECT_ACCESS").as_deref() {
            Ok("locked") => tessera_pro::access::Access::Locked,
            Ok("available") => tessera_pro::access::Access::Available,
            other => panic!("unexpected expected-access marker: {other:?}"),
        };
        assert_eq!(access, expected);
    }
}
