// SPDX-License-Identifier: Elastic-2.0
//! Discovery when a session opens.

/// The official extensions bring the custom-layout engine: a session it opens
/// offers the scripts beside the configuration, which the core build does not.
#[test]
fn the_official_extensions_discover_the_custom_layouts_beside_the_configuration() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").expect("configuration");
    std::fs::create_dir(dir.path().join("layouts")).expect("layouts directory");
    std::fs::write(dir.path().join("layouts/spiral.js"), "function layout() {}").expect("script");
    let registry = tessera_backend::BackendRegistry::new()
        .register(&tessera_app_test_support::ISOLATED_FACTORY);
    let open = |extensions| {
        tessera_app::wiring::App::load_with_registry_and_env(
            config.clone(),
            "en",
            &registry,
            Box::new(tessera_app::wiring::SystemClock),
            tessera_app::wiring::StartupEnv {
                extensions,
                ..tessera_app::wiring::StartupEnv::hermetic()
            },
        )
        .expect("session")
        .0
    };

    // A licence in the temporary folder: the user's own key and seat stay unread.
    let license = tessera_pro::ProLicense::new(tessera_pro::LicenseSource {
        path: Some(dir.path().join("license.key")),
        trusted: tessera_license::TRUSTED,
        seats: None,
    });

    assert_eq!(
        open(tessera_pro::extensions().with_license(license)).available_custom_layouts(),
        vec!["spiral"]
    );
    assert!(
        open(tessera_app::Extensions::none())
            .available_custom_layouts()
            .is_empty()
    );
}

/// The engine loads the script again from its file, so the restarted session runs it.
#[test]
fn a_custom_layout_chosen_before_a_restart_is_loaded_and_in_force_after_it() {
    use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
    use tessera_app_test_support::extension::FakeLicense;
    use tessera_app_test_support::harness::{free, pro};

    let dir = tempfile::tempdir().expect("temporary directory");
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").expect("configuration");
    let script = dir.path().join("layouts/spiral.js");
    std::fs::create_dir(script.parent().unwrap()).expect("layouts directory");
    std::fs::write(&script, "function layout() {}").expect("script");
    let registry = tessera_backend::BackendRegistry::new()
        .register(&tessera_app_test_support::ISOLATED_FACTORY);
    let open = |access| {
        App::load_with_registry_and_env(
            config.clone(),
            "en",
            &registry,
            Box::new(SystemClock),
            StartupEnv {
                extensions: tessera_pro::extensions().with_license(FakeLicense(access)),
                ..StartupEnv::hermetic()
            },
        )
        .expect("session")
        .0
    };
    let in_force = |session: &App| {
        session
            .custom_layout_of(session.state().command_output())
            .map(|layout| layout.source.clone())
    };

    let mut first = open(pro());
    first
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .expect("the custom layout applies");
    first
        .handle(Input::Shutdown)
        .result
        .expect("the session ends");

    assert_eq!(
        in_force(&open(pro())).as_deref(),
        Some("function layout() {}")
    );

    let mut unlicensed = open(free());
    assert_eq!(in_force(&unlicensed), None);
    assert_eq!(
        unlicensed
            .stored_custom_key(unlicensed.state().command_output())
            .as_deref(),
        Some("spiral")
    );
    let notices = unlicensed.drain_feedback();
    assert!(
        matches!(notices.as_slice(), [notice] if notice.text.contains("spiral")),
        "{notices:?}"
    );

    std::fs::remove_file(&script).expect("the script goes");
    let mut gone = open(pro());
    assert_eq!(gone.stored_custom_key(gone.state().command_output()), None);
    let notices = gone.drain_feedback();
    assert!(
        matches!(notices.as_slice(), [notice] if notice.text.contains("spiral")),
        "{notices:?}"
    );
}
