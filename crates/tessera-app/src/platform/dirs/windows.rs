// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows configuration-path policy: an explicit `XDG_CONFIG_HOME` wins, then a
//! legacy `~/.config` file, then the one under `%APPDATA%`.

use std::path::{Path, PathBuf};

use super::NATIVE_FOLDER;
use crate::{AppError, CONFIG_DIRECTORY, CONFIG_FILE, message_ids};

pub(super) fn windows_config_path_from(
    xdg_config_home: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
    appdata: Option<&std::ffi::OsStr>,
) -> Result<PathBuf, AppError> {
    if let Some(config_home) = xdg_config_home
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        return Ok(config_home.join(CONFIG_DIRECTORY).join(CONFIG_FILE));
    }

    let legacy = home
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .map(|home| {
            home.join(".config")
                .join(CONFIG_DIRECTORY)
                .join(CONFIG_FILE)
        });
    let native = appdata
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .map(|appdata| appdata.join(NATIVE_FOLDER).join(CONFIG_FILE));
    let check_failed = |path: &Path, error: &std::io::Error| {
        tracing::warn!(
            error = %error,
            "{}",
            crate::resolve_locale_from_env()
                .localizer()
                .text(message_ids::CONFIG_PATH_CHECK_FAILED)
        );
        AppError::with_detail(message_ids::CONFIG_PATH, path.display().to_string())
    };
    if let Some(legacy) = legacy
        && path_exists(&legacy).map_err(|error| check_failed(&legacy, &error))?
    {
        if let Some(native) = native.as_deref()
            && native != legacy.as_path()
            && path_exists(native).map_err(|error| check_failed(native, &error))?
        {
            return Err(AppError::with_detail(
                message_ids::CONFIG_PATH_COLLISION,
                format!("{}; {}", legacy.display(), native.display()),
            ));
        }
        return Ok(legacy);
    }

    native.ok_or_else(|| AppError::new(message_ids::CONFIG_PATH_APPDATA))
}

fn path_exists(path: &Path) -> std::io::Result<bool> {
    match std::fs::metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn explicit_xdg_path_wins_over_existing_legacy_and_appdata() {
        let temp = tempdir().unwrap();
        let explicit = temp.path().join("chosen");
        let home = temp.path().join("home");
        let appdata = temp.path().join("appdata");
        let legacy = home
            .join(".config")
            .join(CONFIG_DIRECTORY)
            .join(CONFIG_FILE);
        let native = appdata.join(NATIVE_FOLDER).join(CONFIG_FILE);
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::create_dir_all(native.parent().unwrap()).unwrap();
        std::fs::write(&legacy, "legacy").unwrap();
        std::fs::write(&native, "native").unwrap();

        assert_eq!(
            windows_config_path_from(
                Some(explicit.as_os_str()),
                Some(home.as_os_str()),
                Some(appdata.as_os_str())
            )
            .unwrap(),
            explicit.join(CONFIG_DIRECTORY).join(CONFIG_FILE)
        );
    }

    #[test]
    fn legacy_file_is_selected_without_copying_when_appdata_file_is_absent() {
        let temp = tempdir().unwrap();
        let home = temp.path().join("home");
        let appdata = temp.path().join("appdata");
        let legacy = home
            .join(".config")
            .join(CONFIG_DIRECTORY)
            .join(CONFIG_FILE);
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(&legacy, "legacy").unwrap();

        assert_eq!(
            windows_config_path_from(None, Some(home.as_os_str()), Some(appdata.as_os_str()))
                .unwrap(),
            legacy
        );
        assert!(!appdata.join(NATIVE_FOLDER).exists());
    }

    #[test]
    fn both_existing_files_return_error_with_both_paths() {
        let temp = tempdir().unwrap();
        let home = temp.path().join("home");
        let appdata = temp.path().join("appdata");
        let legacy = home
            .join(".config")
            .join(CONFIG_DIRECTORY)
            .join(CONFIG_FILE);
        let native = appdata.join(NATIVE_FOLDER).join(CONFIG_FILE);
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::create_dir_all(native.parent().unwrap()).unwrap();
        std::fs::write(&legacy, "legacy").unwrap();
        std::fs::write(&native, "native").unwrap();

        let error =
            windows_config_path_from(None, Some(home.as_os_str()), Some(appdata.as_os_str()))
                .unwrap_err();
        assert_eq!(error.message_id(), message_ids::CONFIG_PATH_COLLISION);
        let detail = error.detail().unwrap();
        assert!(detail.contains(&legacy.display().to_string()));
        assert!(detail.contains(&native.display().to_string()));
    }

    #[test]
    fn appdata_is_used_when_legacy_is_absent_and_required_when_missing() {
        let temp = tempdir().unwrap();
        let home = temp.path().join("home");
        let appdata = temp.path().join("appdata");
        assert_eq!(
            windows_config_path_from(None, Some(home.as_os_str()), Some(appdata.as_os_str()))
                .unwrap(),
            appdata.join(NATIVE_FOLDER).join(CONFIG_FILE)
        );
        assert_eq!(
            windows_config_path_from(None, None, Some(appdata.as_os_str())).unwrap(),
            appdata.join(NATIVE_FOLDER).join(CONFIG_FILE)
        );

        let error = windows_config_path_from(None, Some(home.as_os_str()), None).unwrap_err();
        assert_eq!(error.message_id(), message_ids::CONFIG_PATH_APPDATA);
    }

    #[test]
    fn relative_or_empty_xdg_path_is_ignored_and_falls_back() {
        let temp = tempdir().unwrap();
        let home = temp.path().join("home");
        let appdata = temp.path().join("appdata");
        let native = appdata.join(NATIVE_FOLDER).join(CONFIG_FILE);

        assert_eq!(
            windows_config_path_from(
                Some(std::ffi::OsStr::new("")),
                Some(home.as_os_str()),
                Some(appdata.as_os_str()),
            )
            .unwrap(),
            native
        );

        assert_eq!(
            windows_config_path_from(
                Some(std::ffi::OsStr::new("relative/config")),
                Some(home.as_os_str()),
                Some(appdata.as_os_str()),
            )
            .unwrap(),
            native
        );
    }

    #[test]
    fn missing_or_empty_appdata_returns_explicit_error() {
        let temp = tempdir().unwrap();
        let home = temp.path().join("home");

        let err_none = windows_config_path_from(None, Some(home.as_os_str()), None).unwrap_err();
        assert_eq!(err_none.message_id(), message_ids::CONFIG_PATH_APPDATA);

        let err_empty =
            windows_config_path_from(None, Some(home.as_os_str()), Some(std::ffi::OsStr::new("")))
                .unwrap_err();
        assert_eq!(err_empty.message_id(), message_ids::CONFIG_PATH_APPDATA);
    }
}
