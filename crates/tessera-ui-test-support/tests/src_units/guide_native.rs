// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare desktop inspector observations on the system whose key names they use.
use tessera_ui_test_support::conformance::guide::{replay, strong};

fn check(provider: &str) {
    let root = std::path::PathBuf::from(
        std::env::var_os("TESSERA_NODE_DUMP_DIR").expect("native dump directory"),
    );
    // Windows reads the live system palette in the probe. It cannot be
    // reconstructed from another machine's environment.
    for mode in ["light", "dark", "contrast"] {
        if mode == "contrast" && matches!(provider, "winui" | "iced") {
            continue;
        }
        let path = root
            .join(provider)
            .join(format!("shortcuts-panel.{mode}.observed.json"));
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        replay(
            provider,
            mode,
            (mode == "contrast").then(strong),
            &serde_json::from_slice(&bytes).unwrap(),
        );
    }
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
