// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys an extension owns (`presets`, `profiles` and the sync keys) pass
//! through a core save unchanged, whether or not this build runs that extension.

use super::saved_by_a_session;

const PRESETS: &str = "\
presets:
  desk:
    layout: wide
    main_pane_ratio: 0.6
    main_pane_count: 2
";

const PROFILES: &str = "\
profiles:
  - name: docked
    priority: 20
    when:
      outputs: { connected-all: [DP-1] }
    set: { window-margin-size: 12 }
";

const SYNC: &str = "sync-local-keys: [window-margin-size]\n";

#[test]
fn a_save_keeps_presets_profiles_and_sync_unchanged() {
    let saved = saved_by_a_session(
        &format!("layouts: [tall, wide]\n{PRESETS}{PROFILES}{SYNC}"),
        |config| config.window_max_count = 6,
    );

    let text = saved.text();
    for block in [PRESETS, PROFILES, SYNC] {
        assert!(text.contains(block), "{block} lost from:\n{text}");
    }
    assert!(text.contains("window-max-count: 6"), "{text}");
}
