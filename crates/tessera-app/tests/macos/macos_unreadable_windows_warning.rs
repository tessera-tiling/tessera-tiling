// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS: with Accessibility granted but the window list of every other app unreadable, the
//! preferences snapshot says so instead of presenting an empty, active organization.

use std::sync::{Arc, LazyLock};

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_backend::BackendRegistry;
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::mock::MockAxClient;

type Factory = LazyLock<MacOsAxFactory<MockAxClient>>;

fn session_over(factory: &'static Factory) -> (App, Arc<MockAxClient>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").expect("config");
    let registry = BackendRegistry::new().register(&**factory);
    let (session, _) = App::load_with_registry(path, "en", &registry).expect("session");
    (session, factory.client().clone(), dir)
}

static UNREADABLE: Factory = LazyLock::new(|| {
    let client = MockAxClient::new();
    client.set_foreign_windows_unreadable(true);
    MacOsAxFactory::new(Arc::new(client))
});

#[test]
fn unreadable_window_lists_replace_the_active_state_until_a_read_succeeds() {
    let (mut session, client, _dir) = session_over(&UNREADABLE);

    assert!(session.handle(Input::Tick).result.is_ok());
    let model = preferences_model(&session);
    assert!(model.window_lists_unreadable);
    let failures = model
        .debug
        .diagnostic_summary
        .expect("summary")
        .observation_failures;
    assert!(
        failures
            .iter()
            .any(|row| row.message_id == tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_LIST),
        "{failures:?}"
    );

    client.set_foreign_windows_unreadable(false);
    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(!preferences_model(&session).window_lists_unreadable);
}

static READABLE: Factory = LazyLock::new(|| MacOsAxFactory::new(Arc::new(MockAxClient::new())));

#[test]
fn a_session_that_reads_its_apps_shows_no_warning() {
    let (mut session, _client, _dir) = session_over(&READABLE);

    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(!preferences_model(&session).window_lists_unreadable);
}

static BECOMES_UNREADABLE: Factory =
    LazyLock::new(|| MacOsAxFactory::new(Arc::new(MockAxClient::new())));

/// An open window rebuilds its header from `preferences_model` on every session-changed
/// refresh (its 1 s poll), so the flag must follow the tick that starts or stops failing.
#[test]
fn the_flag_follows_ticks_that_start_and_stop_failing_after_the_window_opened() {
    let (mut session, client, _dir) = session_over(&BECOMES_UNREADABLE);
    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(!preferences_model(&session).window_lists_unreadable);

    client.set_foreign_windows_unreadable(true);
    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(preferences_model(&session).window_lists_unreadable);

    client.set_foreign_windows_unreadable(false);
    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(!preferences_model(&session).window_lists_unreadable);
}

static WITHOUT_GRANT: Factory = LazyLock::new(|| {
    let client = MockAxClient::new();
    client.set_trusted(false);
    client.set_foreign_windows_unreadable(true);
    MacOsAxFactory::new(Arc::new(client))
});

#[test]
fn without_the_grant_the_permission_says_it_not_this_warning() {
    let (mut session, _client, _dir) = session_over(&WITHOUT_GRANT);

    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(!preferences_model(&session).window_lists_unreadable);
}

#[test]
fn the_failed_window_list_row_names_the_pane_of_the_running_macos() {
    use tessera_app::wiring::observation_stage_message_id_in;
    use tessera_backend::ObservationStage::WindowList;
    use tessera_ui::preferences::pages::permission::PermissionPane;

    for ((major, minor), id) in [
        (
            (27, 2),
            tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_LIST,
        ),
        (
            (27, 3),
            tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_LIST_OVERRIDE,
        ),
    ] {
        assert_eq!(
            observation_stage_message_id_in(WindowList, PermissionPane::for_macos(major, minor)),
            id
        );
    }
}
