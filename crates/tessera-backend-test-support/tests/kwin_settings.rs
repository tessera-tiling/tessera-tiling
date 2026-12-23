// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use std::fs;
use tessera_backend_test_support::kwin_settings::ScriptSetting;

#[test]
#[ignore = "requires kwriteconfig6, no compositor"]
fn restores_only_the_script_key_even_on_unwind_or_interruption() {
    let dir = std::env::temp_dir().join(format!("kwin-settings-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("kwinrc");
    for original in [Some(true), Some(false), None] {
        let entry = original.map_or_else(String::new, |v| {
            format!("tessera-kwin-waylandEnabled={v}\n")
        });
        for unwind in [false, true] {
            fs::write(
                &file,
                format!("[Desktops]\nNumber=4\n[Plugins]\notherEnabled=true\n{entry}"),
            )
            .unwrap();
            let result = std::panic::catch_unwind(|| {
                let guard = ScriptSetting::offline(&dir);
                guard.set(original != Some(true));
                let current = fs::read_to_string(&file).unwrap();
                assert!(current.contains("Number=4"));
                fs::write(&file, current.replace("Number=4", "Number=5")).unwrap();
                assert!(!unwind, "deliberate unwind");
            });
            assert_eq!(result.is_err(), unwind);
            let restored = fs::read_to_string(&file).unwrap();
            assert!(restored.contains("[Desktops]\nNumber=5"));
            assert!(restored.contains("[Plugins]\notherEnabled=true"));
            assert_eq!(
                restored
                    .lines()
                    .find(|l| l.starts_with("tessera-kwin-waylandEnabled=")),
                entry.lines().next()
            );
        }
    }
    // A killed process leaves its saved key but releases its file lock.
    fs::write(dir.join(".tessera-kwin.saved"), "false").unwrap();
    drop(ScriptSetting::offline(&dir));
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("tessera-kwin-waylandEnabled=false")
    );
    assert!(!dir.join(".tessera-kwin.saved").exists());
    fs::remove_dir_all(dir).unwrap();
}
