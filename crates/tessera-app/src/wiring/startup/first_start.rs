// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

const PENDING: &str = "welcome-pending";

impl super::super::StartupEnv {
    /// Apply the first-start rule after the configuration loader accepts this path.
    pub fn detect_first_start(&mut self, file: &Path, flag: Option<bool>) {
        self.first_question = ask(file, flag);
    }
}

fn ask(file: &Path, flag: Option<bool>) -> bool {
    decide(file, flag, |path| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::File::create_new(path).map(drop)
    })
}

fn decide(file: &Path, flag: Option<bool>, create: impl Fn(&Path) -> std::io::Result<()>) -> bool {
    let pending = file.with_file_name(PENDING);
    if !pending.is_file() {
        // A dangling link or an unreadable entry is still an existing installation.
        for path in [file, &file.with_file_name("autostart-default")] {
            if !matches!(path.symlink_metadata(), Err(e) if e.kind()==std::io::ErrorKind::NotFound)
            {
                return false;
            }
        }
        for marker in [pending, file.with_file_name(super::super::panel::MARKER)] {
            if let Err(error) = create(&marker) {
                tracing::warn!(%error,path=%marker.display(),"first start marker unavailable");
            }
        }
    }
    if flag.is_some() || remembered(file).is_some() {
        return false;
    }
    tracing::info!("waiting for the first tiling decision");
    true
}

/// Only exact, complete records are answers. An empty marker means pending.
pub(crate) fn remembered(file: &Path) -> Option<bool> {
    let marker = file.with_file_name(PENDING);
    let meta = marker.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 3 {
        return None;
    }
    match std::fs::read(marker).ok()?.as_slice() {
        b"off" => Some(false),
        b"on" => Some(true),
        _ => None,
    }
}

/// Only compare dates after a successful settings read. Equal timestamps
/// cannot distinguish the original settings from a later rewrite.
pub(crate) fn fallback(file: &Path, text: Option<&str>) -> Option<bool> {
    let enabled = remembered(file)?;
    let modified = |path: &Path| path.metadata().and_then(|meta| meta.modified());
    if let (Ok(settings), Ok(answer)) = (modified(file), modified(&file.with_file_name(PENDING)))
        && settings > answer
        && text.is_some_and(|text| tessera_config::persistence::names_tiling_enabled(text, file))
    {
        answered(file);
        return None;
    }
    Some(enabled)
}

pub(crate) fn remember(file: &Path, enabled: bool) -> std::io::Result<()> {
    use std::io::Write;
    let marker = file.with_file_name(PENDING);
    let mut record = tempfile::NamedTempFile::new_in(marker.parent().unwrap_or(Path::new(".")))?;
    record.write_all(if enabled { b"on" } else { b"off" })?;
    record.as_file().sync_all()?;
    tessera_config::replace_file(record, &marker)
}

pub(crate) fn answered(file: &Path) {
    if let Err(error) = std::fs::remove_file(file.with_file_name(PENDING))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error,"cannot clear the first start marker");
    }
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

    /// "Not now" on a version that kept the settings elsewhere still holds after the move:
    /// tiling stays off and the welcome window does not come back.
    #[test]
    fn an_answer_and_an_earlier_installation_move_with_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let (former, current) = (dir.path().join("former"), dir.path().join("current"));
        std::fs::create_dir_all(&former).unwrap();
        std::fs::write(former.join("tessera.yml"), "window-max-count: 3\n").unwrap();
        super::remember(&former.join("tessera.yml"), false).unwrap();
        std::fs::write(former.join("first-arrangement-notice"), "").unwrap();

        crate::platform::migrate_config_dir(&former, &current).unwrap();

        let file = current.join("tessera.yml");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(super::fallback(&file, Some(&text)), Some(false));
        assert!(!ask(&file, None));
        assert!(current.join("first-arrangement-notice").is_file());

        // An installation that never saved a setting is not a first start either.
        let (former, current) = (dir.path().join("older"), dir.path().join("newer"));
        std::fs::create_dir_all(&former).unwrap();
        std::fs::write(former.join("autostart-default"), "").unwrap();
        crate::platform::migrate_config_dir(&former, &current).unwrap();
        assert!(!ask(&current.join("tessera.yml"), None));

        // An unanswered question stays unanswered after the move.
        let (former, current) = (dir.path().join("asked"), dir.path().join("moved"));
        std::fs::create_dir_all(&former).unwrap();
        assert!(ask(&former.join("tessera.yml"), None));
        std::fs::write(former.join("tessera.yml"), "{}").unwrap();
        crate::platform::migrate_config_dir(&former, &current).unwrap();
        assert!(ask(&current.join("tessera.yml"), None));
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
        assert!(super::decide(&dir.path().join("tessera.yml"), None, |_| {
            Err(std::io::ErrorKind::PermissionDenied.into())
        }));
    }
}
