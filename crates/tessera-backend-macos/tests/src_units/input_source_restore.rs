// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../smoke_macos_live/input_source_restore.rs"]
mod plan;

use plan::SourceSnapshot;

#[test]
fn restoration_preserves_previously_enabled_sources_and_selection() {
    for (selected, enabled, current, to_enable, to_disable) in [
        (
            "brazilian",
            vec!["brazilian"],
            vec!["brazilian", "dvorak"],
            vec![],
            vec!["dvorak"],
        ),
        (
            "brazilian",
            vec!["brazilian", "dvorak"],
            vec!["brazilian", "dvorak"],
            vec![],
            vec![],
        ),
        (
            "dvorak",
            vec!["dvorak", "us"],
            vec!["dvorak", "us"],
            vec![],
            vec![],
        ),
        (
            "dvorak",
            vec!["dvorak"],
            vec!["us"],
            vec!["dvorak"],
            vec!["us"],
        ),
    ] {
        let snapshot = SourceSnapshot {
            selected: selected.to_owned(),
            enabled: enabled.into_iter().map(str::to_owned).collect(),
        };
        let current: Vec<String> = current.into_iter().map(str::to_owned).collect();
        let plan = plan::restore_plan(&snapshot, &current);
        assert_eq!(plan, (selected, to_enable, to_disable));
    }
}
