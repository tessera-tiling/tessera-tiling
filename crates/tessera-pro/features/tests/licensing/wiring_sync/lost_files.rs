// SPDX-License-Identifier: Elastic-2.0
//! A settings file, a synced folder or a file name that is gone from one computer without the
//! user removing it: the other computers keep what they have, and it comes back.
use super::*;
use tessera_app_test_support::assert_eq;

/// How the settings file is lost while Tessera runs.
#[rstest::rstest]
#[case::gone_then_a_setting_saved_on_the_page(None, true)]
#[case::gone_and_nothing_saved(None, false)]
#[case::empty(Some(""), false)]
#[case::empty_then_a_setting_saved_on_the_page(Some(""), true)]
#[case::blank_then_a_setting_saved_on_the_page(Some("\n \n"), true)]
fn a_lost_settings_file_resets_no_computer(
    #[case] left: Option<&str>,
    #[case] saved: bool,
    #[values(false, true)] imports: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.edit("window-margin-size: 13\ntheme: dark\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    match left {
        // What a full disk leaves of a file that a program was writing.
        Some(text) => std::fs::write(&laptop.config_file, text).unwrap(),
        None => std::fs::remove_file(&laptop.config_file).unwrap(),
    }
    if saved {
        let change = PreferencesChange::SetFocusFollowsMouse(true);
        laptop
            .app
            .handle(Input::Preferences(change))
            .result
            .unwrap();
    } else if left.is_some() && !imports {
        laptop.app.handle(Input::Reload).result.unwrap();
    }
    if imports {
        desk.edit("window-margin-size: 13\ntheme: dark\nhud-duration-ms: 2500\n");
    }
    laptop.after(60);
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        // The session holds the settings while the file is gone; a save writes them all.
        if left.is_none() && !saved && !imports && !machine.config_file.exists() {
            assert_eq!(machine.app.config().window_margin_size, 13);
            continue;
        }
        let text = machine.config_text();
        assert!(text.contains("window-margin-size: 13"), "{text}");
        assert!(text.contains("theme: dark"), "{text}");
        assert_eq!(text.contains("focus-follows-mouse: true"), saved, "{text}");
        assert_eq!(text.contains("hud-duration-ms: 2500"), imports, "{text}");
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}
