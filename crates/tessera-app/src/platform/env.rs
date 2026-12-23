// SPDX-License-Identifier: GPL-3.0-or-later
//! The process-environment readers of the composition root: the one place besides
//! `platform` itself that reads variables, so every other module receives the value.

use std::path::PathBuf;

use tessera_ui::Platform;

#[cfg(unix)]
use super::trust;

/// The per-user runtime directory, for a socket of the user: the XDG one on Linux,
/// `TMPDIR` on macOS (a private per-user directory; a listener checks the socket
/// directory below it for owner and mode `0700` anyway). `None` without Unix sockets.
///
/// An application can start a client of that socket without the variable; the system
/// then names the same directory.
pub fn runtime_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let (variable, system) = ("TMPDIR", std::env::temp_dir);
    #[cfg(all(unix, not(target_os = "macos")))]
    let (variable, system) = ("XDG_RUNTIME_DIR", || {
        PathBuf::from(format!("/run/user/{}", rustix::process::geteuid().as_raw()))
    });
    #[cfg(unix)]
    return Some(runtime_dir_from(std::env::var_os(variable), system));
    #[cfg(not(unix))]
    None
}

/// The directory a variable `named`, or the one of the `system` when it is unset or empty.
pub fn runtime_dir_from(
    named: Option<std::ffi::OsString>,
    system: impl FnOnce() -> PathBuf,
) -> PathBuf {
    named
        .filter(|named| !named.is_empty())
        .map_or_else(system, PathBuf::from)
}

/// The locale links of the process environment: `TESSERA_LANG` and the system's
/// preferred languages, which the process reads once.
pub fn locale_env() -> tessera_i18n::LocaleEnv {
    static SYSTEM_LANGUAGES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let injected = std::env::var(SYSTEM_LANGUAGES_VARIABLE).ok();
        system_language_list(injected.as_deref(), || sys_locale::get_locales().collect())
    });
    tessera_i18n::LocaleEnv::from_vars(|name| std::env::var(name).ok())
        .with_system_languages(&SYSTEM_LANGUAGES)
}

/// `TESSERA_BUNDLED_DATA_DIR`, the packaged data directory override.
pub fn bundled_data_dir_override() -> Option<std::ffi::OsString> {
    std::env::var_os(crate::paths::BUNDLED_DATA_DIR_ENV)
}

/// Whether this process is the relaunch of a previous one (`TESSERA_RELAUNCH`).
pub fn relaunched() -> bool {
    std::env::var_os(super::relaunch::RELAUNCH_ENV).is_some()
}

/// The operation trace the harness asked for: `TESSERA_OPERATION_TRACE_DIR` and the optional
/// `TESSERA_OPERATION_TRACE_NAME`.
pub fn operation_trace_request() -> Option<(PathBuf, Option<String>)> {
    std::env::var_os("TESSERA_OPERATION_TRACE_DIR").map(|dir| {
        (
            dir.into(),
            std::env::var("TESSERA_OPERATION_TRACE_NAME").ok(),
        )
    })
}

/// The first word of the start Windows makes for a press on a notice whose Tessera quit: the
/// Windows App SDK 2.4 registers `"<exe>" ----AppNotificationActivated:`, and COM adds `-Embedding`.
const NOTICE_ACTIVATION: [&str; 2] = ["----AppNotificationActivated:", "-Embedding"];

/// The words of the user in `arguments`, the command line `platform` started Tessera with. The
/// words of a notice activation are not the user's: that start is one without words, and the
/// action of the notice ended with its session.
pub fn user_arguments(
    platform: Option<Platform>,
    arguments: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let arguments: Vec<String> = arguments.into_iter().collect();
    // Preserve the whole command for strict parsing if the user supplied any other word.
    if platform == Some(Platform::Windows) && arguments == NOTICE_ACTIVATION {
        return Vec::new();
    }
    arguments
}

/// The privilege markers of this process (`SUDO_UID` and the like).
#[cfg(unix)]
pub fn privilege() -> trust::Privilege {
    trust::current(|name| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned()))
}

/// The home directory the plugin loader collapses to `~` in a refusal.
pub fn home_for_reports() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Names the languages to use instead of the operating system's: tags separated by `:`, most
/// preferred first; set but empty means none. Lets a test or a user pin the language list.
const SYSTEM_LANGUAGES_VARIABLE: &str = "TESSERA_SYSTEM_LANGUAGES";

/// The injected list when there is one, else the operating system's.
fn system_language_list(
    injected: Option<&str>,
    operating_system: impl FnOnce() -> Vec<String>,
) -> Vec<String> {
    injected.map_or_else(operating_system, |list| {
        list.split(':')
            .filter(|tag| !tag.is_empty())
            .map(str::to_owned)
            .collect()
    })
}

/// The identifier Apple's bundles use for a shipped `locale`: the `.lproj` name
/// and the `AppleLanguages` entry. Apple names Simplified Chinese by script.
/// A platform fact, not negotiation, so it stays out of `tessera-i18n`.
pub fn apple_language(locale: &str) -> &str {
    match locale {
        "zh-CN" => "zh-Hans",
        other => other,
    }
}

/// Has AppKit's own texts on macOS (Undo/Redo, Close All, alert buttons) speak the language
/// the user chose for Tessera: `TESSERA_LANG`, then the `language` preference; `auto` leaves
/// the system's. Runs before the UI opens, because AppKit fixes its languages at the first
/// `NSApplication` use: a language switched in the Preferences reaches those texts at the
/// next start. Nothing elsewhere.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn align_toolkit_language(config: &tessera_config::AppConfig) {
    #[cfg(target_os = "macos")]
    {
        if let Some(locale) = crate::chosen_locale(config, &locale_env()) {
            tessera_ui_platform_macos::app_menu::use_language(apple_language(locale));
        }
    }
}

/// The operating system's name as the toolchain spells it; the one read of the process OS.
pub(crate) const RUNNING_OS: &str = std::env::consts::OS;

/// The platform this process runs on; `None` when no provider is written for it.
pub(super) fn running_platform() -> Option<Platform> {
    Platform::from_os(RUNNING_OS)
}

/// The platform this process runs on, read once by the process entry and passed down as a value.
pub fn host_platform() -> Option<Platform> {
    running_platform()
}

#[cfg(test)]
pub(super) fn test_env(
    variables: &'static [(&'static str, &'static str)],
) -> impl Fn(&str) -> Option<String> {
    move |name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_locale_has_its_apple_identifier() {
        let mut apple: Vec<_> = tessera_i18n::shipped_locales()
            .into_iter()
            .map(|locale| (locale, apple_language(locale)))
            .collect();
        apple.sort_unstable();
        assert_eq!(
            apple,
            [
                ("de", "de"),
                ("en", "en"),
                ("es", "es"),
                ("fr", "fr"),
                ("it", "it"),
                ("ja", "ja"),
                ("ko", "ko"),
                ("pt-BR", "pt-BR"),
                ("ru", "ru"),
                ("zh-CN", "zh-Hans"),
            ]
        );
    }

    #[test]
    fn the_injected_list_replaces_the_operating_system_list() {
        let os = || vec!["en-BR".to_owned()];
        assert_eq!(
            system_language_list(Some("pt_BR.UTF-8:de"), os),
            ["pt_BR.UTF-8", "de"]
        );
        assert!(system_language_list(Some(""), os).is_empty());
        assert_eq!(system_language_list(None, os), ["en-BR"]);
        let shipped = system_language_list(Some("pt-BR"), os);
        assert_eq!(shipped, ["pt-BR"]);
        assert_eq!(
            tessera_i18n::requested_locale_from(tessera_i18n::LocaleSources {
                tessera_lang: None,
                language: None,
                system: &shipped,
            }),
            "pt-BR"
        );
        let host_pt_br = || vec!["pt-BR".to_owned()];
        let unshipped = system_language_list(Some("xx-YY"), host_pt_br);
        assert_eq!(unshipped, ["xx-YY"]);
        assert_eq!(
            tessera_i18n::requested_locale_from(tessera_i18n::LocaleSources {
                tessera_lang: None,
                language: None,
                system: &unshipped,
            }),
            "en"
        );
    }
}
