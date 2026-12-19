// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS: the open preferences window rebuilds `preferences_model` every second; building it
//! (About facts included) must read no Accessibility window list.

use std::sync::{Arc, LazyLock};

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_backend::BackendRegistry;
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::mock::MockAxClient;

static FACTORY: LazyLock<MacOsAxFactory<MockAxClient>> =
    LazyLock::new(|| MacOsAxFactory::new(Arc::new(MockAxClient::new())));

#[test]
fn mounting_the_preferences_model_never_reads_the_ax_window_list() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").expect("config");
    let registry = BackendRegistry::new().register(&*FACTORY);
    let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("session");
    let client = FACTORY.client();

    // Control: a tick reads the window list, so the counter does count.
    assert!(session.handle(Input::Tick).result.is_ok());
    let reads = client.windows_calls();
    assert!(reads > 0, "the tick reads windows through the mock");

    for _ in 0..25 {
        assert_eq!(
            preferences_model(&session).about.window_manager,
            tessera_ui::preferences::WindowManagerId::MacosWindowServer
        );
    }
    assert_eq!(
        client.windows_calls(),
        reads,
        "a snapshot reads no AX windows"
    );
}
