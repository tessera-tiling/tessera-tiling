// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests of the macOS LaunchAgent plist: its rendering and which plists count as Tessera's.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use tessera_ui::autostart::AUTOSTART_ARG;
use tessera_ui_platform_macos::autostart::agent::{
    MACOS_LAUNCH_AGENT_LABEL, is_managed_launch_agent_plist, launch_agent_label,
    launch_agent_plist_path_for_home, render_launch_agent_plist,
};

#[test]
fn macos_launch_agent_plist_rendering_and_managed_detection() {
    let exe = PathBuf::from("/Applications/Tessera.app/Contents/MacOS/tessera");
    let plist = render_launch_agent_plist(&exe, MACOS_LAUNCH_AGENT_LABEL);

    assert!(plist.contains("<key>Label</key>"));
    assert!(plist.contains(&format!("<string>{MACOS_LAUNCH_AGENT_LABEL}</string>")));
    assert!(plist.contains("<string>/Applications/Tessera.app/Contents/MacOS/tessera</string>"));
    assert!(plist.contains(&format!("<string>{AUTOSTART_ARG}</string>")));
    assert!(plist.contains("<key>RunAtLoad</key>"));
    assert!(plist.contains("<true/>"));

    assert!(plist.contains("<key>KeepAlive</key>"));
    assert!(plist.contains("<key>SuccessfulExit</key>"));
    assert!(is_managed_launch_agent_plist(
        &plist,
        MACOS_LAUNCH_AGENT_LABEL
    ));
    // A plist written before `KeepAlive` existed is still Tessera's.
    let without_keep_alive = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>app.tesseratiling.Tessera</string>
<key>ProgramArguments</key><array><string>/usr/local/bin/tessera</string><string>--autostart</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>"#;
    assert!(is_managed_launch_agent_plist(
        without_keep_alive,
        MACOS_LAUNCH_AGENT_LABEL
    ));

    let foreign = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.other.app</string>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>"#;
    assert!(!is_managed_launch_agent_plist(
        foreign,
        MACOS_LAUNCH_AGENT_LABEL
    ));

    let customized_tessera =
        without_keep_alive.replace("</dict>", "<key>KeepAlive</key><true/></dict>");
    assert!(
        !is_managed_launch_agent_plist(&customized_tessera, MACOS_LAUNCH_AGENT_LABEL),
        "manual edits / customizations with extra keys must be preserved and not treated as auto-managed"
    );
    for extra in [
        "<key>Program</key><string>/tmp/evil</string>",
        "<key>WatchPaths</key><array><string>/tmp</string></array>",
    ] {
        let customized = without_keep_alive.replace("</dict>", &format!("{extra}</dict>"));
        assert!(
            !is_managed_launch_agent_plist(&customized, MACOS_LAUNCH_AGENT_LABEL),
            "a key Tessera never writes makes the plist the user's: {extra}"
        );
    }
}

/// A test bundle (`app.tesseratiling.TesseraSmokeF`) gets its own label and plist, so it never
/// writes or claims the installed app's `app.tesseratiling.Tessera.plist`.
#[test]
fn the_label_follows_a_valid_bundle_identifier_and_owns_only_its_own_plist() {
    const SMOKE: &str = "app.tesseratiling.TesseraSmokeF";
    assert_eq!(launch_agent_label(Some(SMOKE)), SMOKE);
    assert_eq!(
        launch_agent_label(Some(MACOS_LAUNCH_AGENT_LABEL)),
        MACOS_LAUNCH_AGENT_LABEL
    );
    // No bundle, or an identifier that is not a safe file name, keeps the shipped label.
    for fallback in [
        None,
        Some(""),
        Some("../evil"),
        Some("a/b"),
        Some("x y"),
        Some("é"),
    ] {
        assert_eq!(
            launch_agent_label(fallback),
            MACOS_LAUNCH_AGENT_LABEL,
            "{fallback:?}"
        );
    }

    assert_eq!(
        launch_agent_plist_path_for_home(Path::new("/Users/u"), SMOKE),
        Path::new("/Users/u/Library/LaunchAgents/app.tesseratiling.TesseraSmokeF.plist")
    );
    assert_eq!(
        launch_agent_plist_path_for_home(Path::new("/Users/u"), MACOS_LAUNCH_AGENT_LABEL),
        Path::new("/Users/u/Library/LaunchAgents/app.tesseratiling.Tessera.plist")
    );

    let smoke = render_launch_agent_plist(
        Path::new("/tmp/TesseraSmokeF.app/Contents/MacOS/tessera"),
        SMOKE,
    );
    assert!(
        smoke.contains(&format!("<string>{SMOKE}</string>")),
        "{smoke}"
    );
    assert!(is_managed_launch_agent_plist(&smoke, SMOKE));
    let shipped = render_launch_agent_plist(
        Path::new("/usr/local/bin/tessera"),
        MACOS_LAUNCH_AGENT_LABEL,
    );
    assert!(!is_managed_launch_agent_plist(&shipped, SMOKE));
    assert!(!is_managed_launch_agent_plist(
        &smoke,
        MACOS_LAUNCH_AGENT_LABEL
    ));
}
