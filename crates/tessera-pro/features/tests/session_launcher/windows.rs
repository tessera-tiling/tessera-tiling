// SPDX-License-Identifier: Elastic-2.0
use tessera_app_test_support::launcher::assert_launcher_contract;
use tessera_core::{
    model::IdentityField,
    saved_session::{AppKey, LaunchError, Launcher, Resolution},
};
use tessera_pro::launcher::windows::{Applications, Installed, WindowsLauncher};

struct Fake;
impl Applications for Fake {
    fn entries(&self) -> Vec<Installed> {
        [
            ("pack!one", "mail.exe"),
            ("pack!two", "chat.exe"),
            ("pack!three", "chat.exe"),
            ("tessera", "tessera.exe"),
        ]
        .into_iter()
        .map(|(id, program)| Installed {
            id: id.into(),
            program: program.into(),
        })
        .collect()
    }
    fn activate(&self, _: &str) -> Result<(), LaunchError> {
        Err(LaunchError::Failed(std::io::ErrorKind::PermissionDenied))
    }
}
fn key(value: &str) -> AppKey {
    AppKey {
        field: IdentityField::AppUserModelId,
        value: value.into(),
    }
}
#[test]
fn windows_session_resolves_only_unique_installed_identities() {
    let launcher = WindowsLauncher(Fake);
    assert_launcher_contract(&launcher, &key("pack!one"));
    let Resolution::Launchable(handle) = launcher.resolve(&key("mail.exe")) else {
        panic!("installed")
    };
    assert!(matches!(
        launcher.launch(&handle),
        Err(LaunchError::Failed(_))
    ));
    for value in [
        "absent",
        "chat.exe",
        "tessera.exe",
        "tessera",
        "mail.exe --run",
        "C:\\mail.exe",
    ] {
        assert_eq!(launcher.resolve(&key(value)), Resolution::NotFound);
    }
}

#[test]
fn a_session_cannot_supply_a_command_line() {
    assert!(matches!(
        WindowsLauncher(Fake).resolve(&key("editor.exe /open other")),
        Resolution::NotFound
    ));
}

#[test]
fn working_set_enumerates_once_per_launch_batch() {
    #[derive(Default)]
    struct Counting(std::cell::Cell<usize>);
    impl Applications for Counting {
        fn entries(&self) -> Vec<Installed> {
            self.0.set(self.0.get() + 1);
            Fake.entries()
        }
        fn activate(&self, _: &str) -> Result<(), LaunchError> {
            Ok(())
        }
    }
    let launcher = WindowsLauncher(Counting::default());
    for pass in 1..=2 {
        let batch = launcher.batch().unwrap();
        for app in ["mail.exe", "pack!two"] {
            let Resolution::Launchable(handle) = batch.resolve(&key(app)) else {
                panic!("installed")
            };
            batch.launch(&handle).unwrap();
        }
        assert_eq!(launcher.0.0.get(), pass);
    }
}
