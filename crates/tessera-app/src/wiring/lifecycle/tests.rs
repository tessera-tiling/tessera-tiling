// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::StartupConfig;
use crate::wiring::diagnostics::CONFIG_RULE_SELECTOR_UNSUPPORTED;
use crate::wiring::session_helpers::*;

#[test]
fn session_uses_the_config_read_for_provider_selection() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "window-margins: true\n").unwrap();
    let overrides = ConfigOverrides::default();
    let startup = StartupConfig::load(path.clone(), &overrides).unwrap();
    assert!(startup.config().window_margins);

    std::fs::write(&path, "window-margins: false\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (session, _) =
        App::load_from_startup_config(startup, "en", &registry, StartupEnv::hermetic()).unwrap();

    assert!(session.config().window_margins);
}

#[test]
fn startup_discovery_reads_the_native_config_and_preserves_bad_source_error() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let config_home = dir.path().join("xdg");
    let native = config_home.join("tessera/tessera.yml");
    std::fs::create_dir_all(native.parent().unwrap()).unwrap();

    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let defaults = ConfigOverrides::default();
    std::fs::write(&native, "window-margins: true\n").unwrap();
    let (session, _) = App::load_with_overrides(
        native.clone(),
        "en",
        &defaults,
        &registry,
        StartupEnv::hermetic(),
    )
    .expect("load native configuration");
    assert!(session.config().window_margins);

    std::fs::write(&native, "window-margins: false\n").unwrap();
    let (session, _) = App::load_with_overrides(
        native.clone(),
        "en",
        &defaults,
        &registry,
        StartupEnv::hermetic(),
    )
    .expect("native config is read on every start");
    assert!(!session.config().window_margins);

    std::fs::write(&native, "window-margins: [invalid]\n").unwrap();
    assert!(
        App::load_with_overrides(native, "en", &defaults, &registry, StartupEnv::hermetic())
            .unwrap()
            .0
            .store
            .fault
            .is_some()
    );
}

/// Startup and reload read the configuration through one resolver:
/// a configuration directory holding only custom layouts and no
/// `tessera.yml` is a missing file, never an error, in both.
#[test]
fn startup_and_reload_read_the_configuration_the_same_way() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let config_home = dir.path().join("xdg");
    let native = config_home.join("tessera/tessera.yml");
    std::fs::create_dir_all(native.parent().unwrap()).unwrap();
    std::fs::write(native.with_file_name("columns.js"), "").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);

    let (mut session, at_startup) = App::load_with_overrides(
        native,
        "en",
        &ConfigOverrides::default(),
        &registry,
        StartupEnv::hermetic(),
    )
    .expect("a missing file is never an error at startup");
    let on_reload = session.reload_config().expect("reload");

    let codes = |diagnostics: &[ConfigDiagnostic]| {
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(&at_startup), codes(&on_reload));
    assert_eq!(codes(&at_startup), [message_ids::CONFIG_DEFAULTS.as_str()]);
}

/// A command-line override governs the run but is never written into the
/// file, and a reload keeps it.
#[test]
fn a_command_line_override_is_never_saved_and_survives_a_reload() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let config_home = dir.path().join("xdg");
    let native = config_home.join("tessera/tessera.yml");
    std::fs::create_dir_all(native.parent().unwrap()).unwrap();
    std::fs::write(&native, "window-max-count: 9\ntiling-enabled: true\n").unwrap();
    let overrides = ConfigOverrides {
        window_max_count: Some(3),
        tiling_enabled: Some(false),
        ..ConfigOverrides::default()
    };
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (mut session, _) = App::load_with_overrides(
        native.clone(),
        "en",
        &overrides,
        &registry,
        StartupEnv::hermetic(),
    )
    .expect("load with overrides");
    assert_eq!(session.config().window_max_count, 3);

    session.save().expect("save");
    let (on_disk, _) = tessera_config::load_config(&native).expect("read back");
    assert_eq!(on_disk.window_max_count, 9, "the override was written");
    assert!(on_disk.tiling_enabled, "the override was written");

    session.reload_config().expect("reload");
    assert_eq!(
        session.config().window_max_count,
        3,
        "the reload dropped the override"
    );
    assert!(
        !session.config().tiling_enabled,
        "the reload dropped the override"
    );
    assert_eq!(session.state().policy.window_max_count, 3);
}

/// The unsupported-selector diagnostics among `diagnostics`.
fn selector_diagnostics(diagnostics: &[ConfigDiagnostic]) -> Vec<&ConfigDiagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == CONFIG_RULE_SELECTOR_UNSUPPORTED.as_str())
        .collect()
}

/// Loads `yaml` over `factory` and reloads it once, returning the backend
/// name and the diagnostics each step returned.
fn load_then_reload(
    yaml: &str,
    factory: &'static dyn tessera_backend::BackendFactory,
) -> (&'static str, Vec<ConfigDiagnostic>, Vec<ConfigDiagnostic>) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, yaml).unwrap();
    let registry = BackendRegistry::new().register(factory);
    let (mut session, on_load) = App::load_with_registry(path, "en", &registry).expect("load");
    let on_reload = session.reload_config().expect("reload");
    (session.backend.id().as_str(), on_load, on_reload)
}

/// The rendered text names the selector field and the backend, in the
/// English and the Brazilian Portuguese catalogs.
fn assert_names_field_and_backend(diagnostic: &ConfigDiagnostic, field: &str, backend: &str) {
    for locale in ["en", "pt-BR"] {
        let text = diagnostic.text(&Localizer::with_locale(locale));
        assert!(
            text.contains(field) && text.contains(backend),
            "{locale}: {text}"
        );
    }
}

#[test]
fn a_bundle_id_rule_on_an_x11_backend_is_reported_once_across_a_reload() {
    let (backend, on_load, on_reload) = load_then_reload(
        "floating:\n  - bundle_id: org.example.App\n",
        &ISOLATED_FACTORY,
    );
    let [diagnostic] = selector_diagnostics(&on_load)[..] else {
        panic!("one selector diagnostic expected on load: {on_load:?}");
    };
    assert_names_field_and_backend(diagnostic, "bundle_id", backend);
    assert_eq!(
        selector_diagnostics(&on_reload),
        Vec::<&ConfigDiagnostic>::new(),
        "the same rule warned again"
    );
}

#[test]
fn a_wm_class_rule_on_the_macos_backend_is_reported() {
    let (backend, on_load, _) = load_then_reload(
        "floating:\n  - identity:\n      wm_class: Terminal\n",
        &MACOS_LIKE_FACTORY,
    );
    let [diagnostic] = selector_diagnostics(&on_load)[..] else {
        panic!("one selector diagnostic expected on load: {on_load:?}");
    };
    assert_names_field_and_backend(diagnostic, "wm_class", backend);
}

#[test]
fn a_selector_the_backend_produces_or_a_legacy_id_is_not_reported() {
    for (yaml, factory) in [
        (
            "floating:\n  - identity:\n      wm_class: Terminal\n",
            &ISOLATED_FACTORY as &'static dyn tessera_backend::BackendFactory,
        ),
        (
            "floating:\n  - bundle_id: org.example.App\n",
            &MACOS_LIKE_FACTORY,
        ),
        // Red if WindowRule::new/with_titles (core rules.rs:127/141) set a ProcessName selector.
        ("floating:\n  - id: Terminal\n", &ISOLATED_FACTORY),
        ("floating:\n  - Terminal\n", &MACOS_LIKE_FACTORY),
    ] {
        let (_, on_load, _) = load_then_reload(yaml, factory);
        assert_eq!(
            selector_diagnostics(&on_load),
            Vec::<&ConfigDiagnostic>::new(),
            "{yaml}"
        );
    }
}

#[test]
fn a_selector_no_backend_produces_is_reported_everywhere() {
    let (_, on_load, _) = load_then_reload(
        "floating:\n  - identity:\n      wm_class: Terminal\n",
        &MACOS_LIKE_FACTORY,
    );
    assert_eq!(selector_diagnostics(&on_load).len(), 1, "{on_load:?}");
}

const PORTABLE_ENTRY: &str =
    "  - identity:\n      wm_class: Firefox\n      bundle_id: org.mozilla.firefox\n";

/// One entry with several selectors matches as alternatives: it is
/// portable when the backend fills any of them, so no selector of it warns.
#[test]
fn a_portable_entry_the_backend_can_match_by_one_selector_is_not_reported() {
    for factory in [
        &ISOLATED_FACTORY as &'static dyn tessera_backend::BackendFactory,
        &MACOS_LIKE_FACTORY,
    ] {
        let yaml = format!("floating:\n{PORTABLE_ENTRY}");
        let (_, on_load, on_reload) = load_then_reload(&yaml, factory);
        assert_eq!(
            selector_diagnostics(&on_load),
            Vec::<&ConfigDiagnostic>::new(),
            "load"
        );
        assert_eq!(
            selector_diagnostics(&on_reload),
            Vec::<&ConfigDiagnostic>::new(),
            "reload"
        );
    }
}

#[test]
fn an_entry_whose_only_selector_the_backend_never_fills_is_reported_once() {
    let (backend, on_load, _) = load_then_reload(
        "floating:\n  - identity:\n      bundle_id: org.mozilla.firefox\n",
        &ISOLATED_FACTORY,
    );
    let [diagnostic] = selector_diagnostics(&on_load)[..] else {
        panic!("one selector diagnostic expected: {on_load:?}");
    };
    assert_names_field_and_backend(diagnostic, "bundle_id", backend);
}

/// Entries are judged independently: a portable neighbour does not hide an
/// unreachable entry, and an unreachable one does not taint a portable one.
#[test]
fn entries_are_judged_independently() {
    let yaml = format!(
        "floating:\n{PORTABLE_ENTRY}  - bundle_id: org.example.App\n  - identity:\n      app_id: org.example.Other\n      bundle_id: org.example.Another\n"
    );
    let (_, on_load, _) = load_then_reload(&yaml, &ISOLATED_FACTORY);
    let details: Vec<&str> = selector_diagnostics(&on_load)
        .iter()
        .map(|diagnostic| diagnostic.detail.as_str())
        .collect();
    assert_eq!(
        details,
        [
            "org.example.App",
            "org.example.Another",
            "org.example.Other"
        ],
        "{on_load:?}"
    );
}

#[test]
fn a_rule_added_by_a_reload_is_reported_once() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "floating:\n  - id: Terminal\n").unwrap();
    let mut session = isolated_session(path.clone());
    std::fs::write(&path, "floating:\n  - bundle_id: org.example.App\n").unwrap();
    let first = session.reload_config().expect("reload");
    assert_eq!(selector_diagnostics(&first).len(), 1, "{first:?}");
    let second = session.reload_config().expect("reload");
    assert_eq!(selector_diagnostics(&second).len(), 0, "{second:?}");
}

/// The Debug tab lists the selector a rule uses and the backend never
/// fills, for as long as the rule stays in the configuration.
#[test]
fn the_debug_tab_lists_the_unsupported_selector_in_every_locale() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "floating:\n  - bundle_id: org.example.App\n").unwrap();
    let session = isolated_session(path);
    let summary = crate::wiring::preferences_model(&session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary");
    let [row] = summary.config_warnings.as_slice() else {
        panic!("one config warning expected: {:?}", summary.config_warnings);
    };
    assert_eq!(row.message_id, CONFIG_RULE_SELECTOR_UNSUPPORTED);
    for locale in tessera_i18n::shipped_locales() {
        let text = tessera_ui::preferences::diagnostic_text(row, &Localizer::with_locale(locale));
        assert!(
            text.contains("bundle_id") && text.contains(session.backend.id().as_str()),
            "{locale}: {text}"
        );
    }
}

#[test]
fn broken_configuration_refuses_changes_and_sync_before_any_side_effect() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let bytes = "window-max-count: 8px";
    std::fs::write(&path, bytes).unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (mut app, _) = App::load_with_registry(path.clone(), "en", &registry).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    app.open_sync(Some(state.path().into()));
    app.follow_sync().unwrap();
    for error in [
        app.set_sync_folder(folder.path()),
        app.sync_now(),
        app.resolve_sync_conflict("layouts", true),
        app.resolve_sync_conflict("layouts", false),
    ] {
        assert_eq!(
            error.unwrap_err().message_id().as_str(),
            "error-config-paused"
        );
    }
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    for cmd in [
        Command::ToggleTiling,
        Command::EnableTiling,
        Command::ToggleNewWindowsToMain,
        Command::ToggleFocusFollowsMouse,
        Command::SelectLayout(tessera_core::layout::LayoutId::Tall),
    ] {
        assert_eq!(
            app.apply(cmd).unwrap_err().message_id().as_str(),
            "error-config-paused"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bytes);
    }
    app.tile_as_the_backend_allows();
    assert!(!app.state.policy.tiling_enabled);
    assert!(app.reload_config().is_err());
    assert!(app.select_custom_layout("example").is_err());
    app.disable_sync().unwrap();
    app.handle(Input::Shutdown).result.unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), bytes);
}

#[test]
fn broken_configuration_publishes_no_snapshot_until_a_real_correction() {
    use std::collections::BTreeMap;
    use tessera_config::sync_state::{SyncSettings, SyncState};
    use tessera_core::sync::folder::{FileNames, SyncFolder, SyncFolderError};
    struct Folder(PathBuf);
    impl SyncFolder for Folder {
        fn machines(&self) -> Result<Vec<String>, SyncFolderError> {
            Ok(vec![])
        }
        fn clean_stale(&self) -> Result<(), SyncFolderError> {
            Ok(())
        }
        fn read(&self, _: &str, _: &str) -> Result<Option<Vec<u8>>, SyncFolderError> {
            Ok(None)
        }
        fn file_names(&self) -> FileNames {
            FileNames::Any
        }
        fn is_one_place(&self, _: &str, _: &str, _: &str) -> Result<bool, SyncFolderError> {
            Ok(false)
        }
        fn publish(
            &self,
            files: &BTreeMap<String, Vec<u8>>,
            _: &[u8],
        ) -> Result<(), SyncFolderError> {
            std::fs::write(
                self.0.join("published"),
                files.values().flatten().copied().collect::<Vec<_>>(),
            )
            .unwrap();
            Ok(())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "window-max-count: ]").unwrap();
    let folder = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let sync = SyncState::open(state.path()).unwrap();
    sync.save_settings(&SyncSettings {
        enabled: true,
        folder: Some(folder.path().into()),
        machine_label: "local".into(),
    })
    .unwrap();
    let env = StartupEnv {
        sync_state: Some(state.path().into()),
        sessions_dir: Some(state.path().join("sessions")),
        extensions: crate::Extensions::none()
            .with_sync_folder(|dir, _| Some(Box::new(Folder(dir.into())))),
        ..StartupEnv::hermetic()
    };
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (mut app, _) = App::load_with_overrides(
        path.clone(),
        "en",
        &ConfigOverrides::default(),
        &registry,
        env,
    )
    .unwrap();
    app.follow_sync().unwrap();
    assert!(app.sync_now().is_err());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    std::fs::write(&path, "layouts: [tall]\nwindow-max-count: 7\n").unwrap();
    app.reload_config().unwrap();
    app.sync_now().unwrap();
    let published = std::fs::read_to_string(folder.path().join("published")).unwrap();
    assert!(published.contains("tall"), "{published}");
}

#[test]
fn broken_configuration_correction_matches_clean_start_and_preserves_offline_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let document = "layouts: [tall]\ntessera-layout-suggestions:\n  DP-2: [portrait]\ntopology-profiles:\n  first: {gap: 9}\n  second: {gap: 23}\n";
    std::fs::write(&path, format!("{document}window-max-count: ]")).unwrap();
    let (mut app, _) = App::load_with_registry(path.clone(), "en", &registry).unwrap();
    assert_eq!(app.layout_suggestions.pending_count(), 0);
    app.handle(Input::Tick).result.unwrap();
    std::fs::write(&path, document).unwrap();
    let result = app.handle(Input::Reload);
    result.result.unwrap();
    assert_eq!(
        result
            .feedback
            .iter()
            .filter(|n| n.text.contains("Configuration read"))
            .count(),
        1
    );
    let (clean, _) = App::load_with_registry(path.clone(), "en", &registry).unwrap();
    assert_eq!(app.state.policy, clean.state.policy);
    assert_eq!(app.state.layouts(), clean.state.layouts());
    assert_eq!(app.state.presets, clean.state.presets);
    assert_eq!(
        app.layout_suggestions.dismissed(),
        clean.layout_suggestions.dismissed()
    );
    assert_eq!(app.layout_suggestions.dismissed().len(), 1);
    assert_eq!(app.topology_profiles, clean.topology_profiles);
    assert_eq!(app.topology_profiles.len(), 2);
    app.save().unwrap();
    let (saved, _) = App::load_with_registry(path, "en", &registry).unwrap();
    assert_eq!(saved.topology_profiles, clean.topology_profiles);
}

mod paused;

#[test]
fn integration_changes_refresh_values_once_even_with_tiling_off() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.yml");
    std::fs::write(&path, "tiling-enabled: false\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (mut app, _) = App::load_with_registry(path, "en", &registry).unwrap();
    app.take_preferences_changes();
    for (reached, waiting) in [
        (false, false),
        (true, false),
        (false, false),
        (false, true),
        (false, false),
    ] {
        for changed in [true, false] {
            app.compare_integration_values(reached, waiting);
            assert_eq!(
                app.preferences_changes
                    .take()
                    .contains(SessionChange::Values),
                changed
            );
            assert!(!app.state.policy.tiling_enabled);
        }
    }
}

#[test]
fn rejected_scope_batch_keeps_the_monitor_record() {
    use tessera_core::{OutputId, OutputKey, TilingScope};
    let (_dir, mut app) = session_with_config("");
    app.current_topology_key = Some(tessera_core::model::TopologyKey::from_outputs([
        OutputKey::new("dock".to_owned()),
    ]));
    let previous = TilingScope::Output(OutputId::new(1));
    app.state.update_policy(|policy| policy.scope = previous);
    let profiles = app.topology_profiles.clone();
    let select = Command::SelectScope(TilingScope::AllOutputs);
    let invalid = Command::SelectScope(TilingScope::Output(OutputId::new(999)));
    assert!(
        app.apply_control_commands(vec![select.clone(), invalid], None)
            .is_err()
    );
    assert_eq!(app.state.policy.scope, previous);
    assert_eq!(app.topology_profiles, profiles);
    assert!(
        !app.store
            .config
            .extra
            .contains_key(tessera_config::TOPOLOGY_PROFILES_KEY)
    );
    app.apply_control_commands(vec![select], None).unwrap();
    assert_ne!(app.topology_profiles, profiles);
}
