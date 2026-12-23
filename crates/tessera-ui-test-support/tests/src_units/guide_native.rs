// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare desktop inspector observations on the system whose key names they use.
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::panel::Panel;
use tessera_ui_test_support::conformance::check_guide_dump;

fn check(provider: &str) {
    let root = std::path::PathBuf::from(
        std::env::var_os("TESSERA_NODE_DUMP_DIR").expect("native dump directory"),
    );
    let path = root.join(provider).join("shortcuts-panel.json");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let observed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(observed["provider"], provider);
    let l = Localizer::with_locale("en");
    let panel = Panel::build(&PreferencesModel::new(&l), &l, 3, 4, "tall", [10, 132, 255]);
    assert_eq!(observed["role"], "dialog");
    assert_eq!(observed["title"], panel.title);
    check_guide_dump(&panel, &observed).unwrap_or_else(|e| panic!("{provider}: {e}"));
}

macro_rules! native {
    ($($provider:ident),+) => {$(
        #[test]
        #[ignore = "requires independent native guide observations"]
        fn $provider() {
            check(stringify!($provider));
        }
    )+};
}

native!(macos, adwaita, gtk, qt, winui, iced);
