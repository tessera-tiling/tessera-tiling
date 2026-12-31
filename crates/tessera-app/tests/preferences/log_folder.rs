// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_app_test_support::test_env::{is_rerun, rerun_with_env};
use tessera_app_test_support::{ISOLATED_FACTORY, assert_eq};
use tessera_backend::BackendRegistry;
use tessera_ui::{OpenError, OpenRequest, OpenTarget, Opener, PreferencesChange};

/// Takes the call in the place of the file manager.
struct FileManager(Arc<Mutex<Vec<OpenTarget>>>);

impl Opener for FileManager {
    fn open(&self, request: OpenRequest) -> Result<(), OpenError> {
        self.0.lock().unwrap().push(request.target);
        Ok(())
    }
}

/// The folder where this system keeps logs is opened, also before Tessera wrote a log there.
#[test]
fn open_the_log_folder_opens_the_folder_of_the_system() {
    if !is_rerun() {
        let test = "log_folder::open_the_log_folder_opens_the_folder_of_the_system";
        assert!(rerun_with_env(&["--exact", test], &[], &[]).success());
        return;
    }
    let (variable, below) = match std::env::consts::OS {
        "macos" => ("HOME", "Library/Logs/Tessera"),
        "windows" => ("LOCALAPPDATA", "Tessera/Logs"),
        _ => ("XDG_STATE_HOME", "tessera/logs"),
    };
    let base = std::env::var_os(variable).expect("the home of the child");
    let folder = std::path::Path::new(&base).join(below);
    assert!(!folder.exists(), "no log was written yet");

    let opened = Arc::default();
    let mut env = StartupEnv::hermetic();
    env.host.opener = Rc::new(FileManager(Arc::clone(&opened)));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = App::load_with_registry_and_env(
        dir.path().join("tessera.yml"),
        "en",
        &BackendRegistry::new().register(&ISOLATED_FACTORY),
        Box::new(SystemClock),
        env,
    )
    .unwrap();
    app.handle(Input::Preferences(PreferencesChange::OpenLogFolder))
        .result
        .unwrap();

    assert_eq!(
        *opened.lock().unwrap(),
        [OpenTarget::Folder(folder.clone())]
    );
    assert!(
        folder.is_dir(),
        "the file manager gets a folder that exists"
    );
}
