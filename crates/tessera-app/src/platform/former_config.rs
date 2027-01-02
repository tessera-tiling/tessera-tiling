// SPDX-License-Identifier: GPL-3.0-or-later
//! What a start does about where the app and its configuration live: the move of the
//! configuration out of the former folder, and the notices for a
//! disk-image launch (macOS) and for a start nobody can read the error of (macOS, Windows).

use super::{
    ConfigMigration, dirs, fatal_alert_for, fatal_alert_title_id, layout_kept_in_both,
    migrate_config_dir,
};
use crate::{AppError, ProcessLanguage, message_ids};

/// Whether standard error is `/dev/null`: what LaunchServices hands an app started from
/// Finder or at login. A terminal or a pipe (a script, a test) is something else, and has a
/// reader.
#[cfg(target_os = "macos")]
fn stderr_is_dev_null() -> bool {
    use rustix::fs::{FileType, fstat, stat};
    let (Ok(error), Ok(null)) = (fstat(std::io::stderr()), stat("/dev/null")) else {
        return false;
    };
    FileType::from_raw_mode(error.st_mode) == FileType::CharacterDevice
        && error.st_rdev == null.st_rdev
}

/// Whether a standard handle `GetStdHandle` answered is absent: null (no handle) or
/// `INVALID_HANDLE_VALUE`. A process of the GUI subsystem started from the Start Menu or at
/// login has neither a console nor an inherited standard error.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_missing_handle(handle: *mut std::ffi::c_void) -> bool {
    handle.is_null() || handle.addr() == usize::MAX
}

/// Whether this process has no standard error to write to (see [`is_missing_handle`]).
#[cfg(windows)]
fn stderr_is_missing() -> bool {
    use std::os::windows::io::AsRawHandle;
    is_missing_handle(std::io::stderr().as_raw_handle())
}

/// Whether `executable` sits where a mounted disk image or Gatekeeper's App Translocation runs
/// an app: a translocated copy, or a read-only volume under `/Volumes`, so the login item and the
/// Accessibility grant stick to a path that vanishes.
#[cfg(target_os = "macos")]
fn is_run_from_transient_location(executable: &std::path::Path) -> bool {
    use rustix::fs::{StatVfsMountFlags, statvfs};
    executable
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
        || executable.starts_with("/Volumes")
            && statvfs(executable).is_ok_and(|fs| fs.f_flag.contains(StatVfsMountFlags::RDONLY))
}

/// Logs a message before attempting its optional alert. Alert failure cannot hide the message.
fn log_and_show_alert(
    alert: Option<&dyn tessera_ui::FatalAlert>,
    title: &str,
    message: &str,
    log: impl FnOnce(&str),
) {
    log(message);
    if let Some(alert) = alert {
        let _ = alert.show_fatal_alert(title, message);
    }
}

pub fn notice_transient_location() {
    #[cfg(target_os = "macos")]
    if std::env::current_exe().is_ok_and(|exe| is_run_from_transient_location(&exe)) {
        let localizer = crate::resolve_locale_from_env().localizer();
        let message = localizer.text(
            crate::platform::permission_pane()
                .translocated_id()
                .as_str(),
        );
        let title = localizer.text("ui-macos-translocated-title");
        log_and_show_alert(
            stderr_is_dev_null()
                .then(|| fatal_alert_for(None))
                .flatten()
                .as_deref(),
            &title,
            &message,
            |message| tracing::warn!("{message}"),
        );
    }
}

/// Reports fatal start failure through stderr/log and, when stderr is unavailable, native alert.
pub fn present_fatal(text: &str, language: &ProcessLanguage) {
    #[cfg(target_os = "macos")]
    let show_alert = stderr_is_dev_null();
    #[cfg(windows)]
    let show_alert = stderr_is_missing();
    #[cfg(not(any(target_os = "macos", windows)))]
    let show_alert = false;

    if show_alert {
        let title = language.localizer().text(fatal_alert_title_id());
        log_and_show_alert(fatal_alert_for(None).as_deref(), &title, text, |message| {
            tracing::error!("{message}")
        });
    }
}

static DUPLICATE: std::sync::OnceLock<tessera_ui::hud::HudNotice> = std::sync::OnceLock::new();

/// The warning of [`move_former_config`] about two configurations, for a start notice.
pub fn duplicate_config_notice() -> Option<tessera_ui::hud::HudNotice> {
    DUPLICATE.get().cloned()
}

/// Whether another Tessera holds the instance claim. A claim that cannot be read counts.
fn instance_runs(dirs: &super::PlatformDirs) -> bool {
    #[cfg(target_os = "macos")]
    return dirs
        .instance_lock()
        .is_ok_and(|lock| !matches!(super::single_instance::running_pid(&lock), Ok(None)));
    #[cfg(windows)]
    {
        let _ = dirs;
        super::native::controller_present()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = dirs;
        false
    }
}

/// For a start of the desktop program only. Moves the configuration and the custom layouts of the former folder (macOS and Windows) to
/// `~/.config`, once, replacing nothing there. A move that fails is an error: starting on
/// defaults would hide the user's configuration. With a configuration file in both folders the
/// current one is used and a warning names both.
pub fn move_former_config() -> Result<(), AppError> {
    move_former(dirs()?)
}

fn move_former(dirs: &super::PlatformDirs) -> Result<(), AppError> {
    // A running instance reads and writes the former folder: nothing moves from under it.
    if instance_runs(dirs) {
        return Ok(());
    }
    let Some(former) = dirs.former_config.as_deref() else {
        return Ok(());
    };
    let moved = migrate_config_dir(former, &dirs.config).map_err(|error| {
        AppError::with_detail(
            message_ids::CONFIG_MIGRATION,
            format!("{} -> {}: {error}", former.display(), dirs.config.display()),
        )
    })?;
    let localizer = crate::resolve_locale_from_env().localizer();
    let from = crate::paths::path_for_log(former);
    let to = crate::paths::path_for_log(&dirs.config);
    if let Some(message) = migration_log_message(&moved) {
        let pairs = [("from", from.clone()), ("to", to.clone())];
        tracing::info!("{}", localizer.text_with_pairs(message, &pairs));
    }
    if moved == ConfigMigration::KeptCurrent || layout_kept_in_both(former, &dirs.config) {
        let warning = tessera_ui::hud::HudNotice::two_configurations(from, to, &localizer);
        tracing::warn!("{}", warning.text);
        // Set once a start; a second set has nothing to add.
        let _ = DUPLICATE.set(warning);
    }
    Ok(())
}

fn migration_log_message(migration: &ConfigMigration) -> Option<tessera_i18n::Message> {
    match migration {
        ConfigMigration::Moved(_) => Some(message_ids::CONFIG_MIGRATED),
        ConfigMigration::Linked(_) => Some(message_ids::CONFIG_LINKED),
        ConfigMigration::NotNeeded | ConfigMigration::KeptCurrent => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_missing_handle, log_and_show_alert};
    use tessera_ui::{FatalAlert, FatalAlertError};

    struct FailingAlert;
    impl FatalAlert for FailingAlert {
        fn show_fatal_alert(&self, _: &str, _: &str) -> Result<(), FatalAlertError> {
            Err(FatalAlertError::Failed)
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_translocated_or_read_only_volume_path_is_a_transient_location() {
        use super::is_run_from_transient_location;
        use std::path::Path;
        assert!(is_run_from_transient_location(Path::new(
            "/private/var/folders/x/AppTranslocation/AB-CD/d/Tessera.app/Contents/MacOS/tessera"
        )));
        // Missing and writable paths: neither translocated nor on a read-only volume.
        for installed in [
            "/Applications/Tessera.app/Contents/MacOS/tessera",
            "/Volumes/Work/Tessera.app/Contents/MacOS/tessera",
            "/Users/ada/Downloads/Tessera.app/Contents/MacOS/tessera",
        ] {
            assert!(
                !is_run_from_transient_location(Path::new(installed)),
                "{installed}"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn nothing_moves_while_an_instance_runs() {
        use crate::platform::{BaseDirs, PlatformDirs, single_instance};
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let native = BaseDirs {
            home: home.clone(),
            config: home.join("Library/Preferences"),
            data: home.join("Library/Application Support"),
            state: None,
            runtime: None,
        };
        let dirs = PlatformDirs::from_base(Some(tessera_ui::Platform::MacOs), native, |_| None);
        let former = dirs.former_config.clone().unwrap().join(crate::CONFIG_FILE);
        std::fs::create_dir_all(former.parent().unwrap()).unwrap();
        std::fs::write(&former, "{}").unwrap();

        let held = single_instance::lock_file(&dirs.instance_lock().unwrap()).unwrap();
        super::move_former(&dirs).unwrap();
        assert!(former.is_file() && !dirs.config.exists());

        drop(held);
        super::move_former(&dirs).unwrap();
        assert!(dirs.config.join(crate::CONFIG_FILE).exists());
    }

    #[test]
    fn a_null_or_invalid_standard_handle_is_a_missing_one() {
        use std::ffi::c_void;
        let invalid = std::ptr::without_provenance_mut::<c_void>(usize::MAX);
        assert!(is_missing_handle(std::ptr::null_mut()));
        assert!(is_missing_handle(invalid));
        assert!(!is_missing_handle(
            std::ptr::without_provenance_mut::<c_void>(0x1c4)
        ));
    }

    #[test]
    fn fatal_message_is_logged_when_alert_fails_or_is_absent() {
        for alert in [Some(&FailingAlert as &dyn FatalAlert), None] {
            let mut logged = None;
            log_and_show_alert(alert, "title", "failure", |message| {
                logged = Some(message.to_owned());
            });
            assert_eq!(logged.as_deref(), Some("failure"));
        }
    }

    #[test]
    fn a_linked_configuration_uses_linked_log_text() {
        let message = super::migration_log_message(&super::ConfigMigration::Linked(vec![]))
            .expect("a linked configuration is logged");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let text =
            localizer.text_with_pairs(message, &[("from", "old".into()), ("to", "new".into())]);
        assert_eq!(text, "configuration linked from old to new");
    }
}
