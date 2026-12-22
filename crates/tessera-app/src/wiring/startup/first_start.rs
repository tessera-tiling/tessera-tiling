// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

fn ask(_file: &Path, _override: Option<bool>) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::ask;

    #[test]
    fn first_start_waits_even_after_a_setting_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tessera.yml");
        assert!(ask(&file, None));
        assert!(dir.path().join("welcome-pending").is_file());
        assert!(dir.path().join("first-arrangement-notice").is_file());
        assert!(!file.exists());
        std::fs::write(&file, "tiling-enabled: true").unwrap();
        assert!(ask(&file, None));
    }

    #[test]
    fn first_start_keeps_existing_and_unreadable_settings_out() {
        for name in ["tessera.yml", "autostart-default"] {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("tessera.yml");
            std::fs::write(dir.path().join(name), b"[").unwrap();
            assert!(!ask(&file, None));
            assert!(!dir.path().join("welcome-pending").exists());
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(!ask(dir.path(), None));
    }

    #[test]
    fn first_start_flags_decide_one_run_only() {
        for enabled in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("tessera.yml");
            assert!(!ask(&file, Some(enabled)));
            assert!(dir.path().join("welcome-pending").is_file());
            std::fs::write(&file, "{}").unwrap();
            assert!(ask(&file, None));
        }
    }

    #[test]
    fn first_start_waits_in_memory_when_the_marker_cannot_be_created() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("x".repeat(256));
        assert!(ask(&folder.join("tessera.yml"), None));
    }
}
