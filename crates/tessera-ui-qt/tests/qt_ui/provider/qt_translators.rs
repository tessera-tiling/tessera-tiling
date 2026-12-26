// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::rerun;
use tessera_ui_qt::platform::shim;

const ADDONS_DOMAIN: &str = "kirigami-addons6";

/// A gettext catalog (`.mo`) of `domain` for `language` holding one message: the image of a
/// session container ships Addons catalogs for English only, so the Addons check brings its
/// own and puts it first in the data directories KI18n searches.
fn install_addons_catalog(root: &std::path::Path, language: &str, msgstr: &str) {
    let header = "Content-Type: text/plain; charset=UTF-8\n";
    let messages = [("", header), ("Cancel", msgstr)];
    let table = 28 + 16 * messages.len();
    let mut strings = Vec::new();
    let mut entries = Vec::new();
    for (id, _) in &messages {
        entries.push((id.len(), table + strings.len()));
        strings.extend_from_slice(id.as_bytes());
        strings.push(0);
    }
    for (_, text) in &messages {
        entries.push((text.len(), table + strings.len()));
        strings.extend_from_slice(text.as_bytes());
        strings.push(0);
    }
    let mut mo = Vec::new();
    let count = u32::try_from(messages.len()).expect("count");
    for word in [0x9504_12de_u32, 0, count, 28, 28 + 8 * count, 0, 0] {
        mo.extend_from_slice(&word.to_le_bytes());
    }
    for (length, offset) in entries {
        mo.extend_from_slice(&u32::try_from(length).expect("length").to_le_bytes());
        mo.extend_from_slice(&u32::try_from(offset).expect("offset").to_le_bytes());
    }
    mo.extend_from_slice(&strings);
    let directory = root.join("locale").join(language).join("LC_MESSAGES");
    std::fs::create_dir_all(&directory).expect("catalog directory");
    std::fs::write(directory.join(format!("{ADDONS_DOMAIN}.mo")), mo).expect("catalog");
}

/// gettext (KI18n) translates only in a process whose locale is not "C": the name of a
/// locale the host has besides C (a session container ships none).
fn a_non_c_locale() -> Option<String> {
    installed_locales()
        .into_iter()
        .find(|name| !matches!(name.as_str(), "C" | "C.utf8" | "C.UTF-8" | "POSIX"))
}

/// The names `locale -a` lists (none when it cannot run).
fn installed_locales() -> Vec<String> {
    std::process::Command::new("locale")
        .arg("-a")
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Set in the child run of a test of this module.
const CHILD: &str = "TESSERA_QT_TRANSLATORS_CHILD";

/// Whether this is the child run of `test`. The parent starts that child (this binary again,
/// filtered to the one test) with the Addons catalogs first in `XDG_DATA_DIRS` and a locale
/// gettext honours, so this process never changes its own environment or its Qt language, and
/// asserts that it passed.
fn in_the_child(test: &str, locale: Option<&str>) -> bool {
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let root = tempfile::tempdir().expect("a temporary directory");
    install_addons_catalog(root.path(), "pt_BR", "Cancelar");
    install_addons_catalog(root.path(), "de", "Abbrechen");
    let dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".to_owned());
    let data_dirs = std::ffi::OsString::from(format!("{}:{dirs}", root.path().display()));
    let mut envs: Vec<(&str, &std::ffi::OsStr)> =
        vec![("XDG_DATA_DIRS", &data_dirs), (CHILD, "1".as_ref())];
    if let Some(locale) = locale {
        envs.push(("LC_ALL", locale.as_ref()));
    }
    let name = format!("{}::{test}", module_path!());
    let status = rerun::rerun_with_env(&["--exact", &name], &envs, &[]);
    assert!(status.success(), "{name} failed in its child run: {status}");
    false
}

/// Whether the Qt this installation runs ships its own catalogs (`qtbase`: the standard dialog
/// buttons): a distro that installs Qt without its translation files has none, and the shim's
/// `set_language` finds nothing to load for `QPlatformTheme`.
fn qt_catalogs_present() -> bool {
    // Not `qtpaths6`: some distros keep it out of PATH.
    let directory = std::process::Command::new("qmake6")
        .args(["-query", "QT_INSTALL_TRANSLATIONS"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()));
    directory.is_some_and(|directory| {
        std::fs::read_dir(directory).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with("qtbase_"))
        })
    })
}

crate::support::qt_tests! {
    fn qt_standard_buttons_follow_the_tessera_language() {
        if !qt_catalogs_present() {
            // A missing prerequisite like any other: UNRUN, and a failure where
            // TESSERA_REQUIRE_TOOLS requires qt (never a silent green).
            support::unrun::Unrun::Tool(
                "Qt is installed without its catalogs (qtbase): no translation to load".to_owned(),
            )
            .skip("qt_translators qtbase");
            return;
        }
        // The test environment pins LC_ALL to C.UTF-8, which gettext ignores.
        let locale = a_non_c_locale();
        if !in_the_child("qt_standard_buttons_follow_the_tessera_language", locale.as_deref()) {
            return;
        }
        for (language, cancel) in [("pt-BR", "Cancelar"), ("de", "Abbrechen"), ("en", "Cancel")] {
            shim::set_language(language);
            assert_eq!(
                shim::translate_qt("QPlatformTheme", "Cancel"),
                cancel,
                "qtbase catalog in {language}"
            );
        }
    }

    fn kirigami_addons_strings_follow_the_tessera_language() {
        if a_non_c_locale().is_none() {
            // A missing prerequisite like any other: UNRUN, and a failure where
            // TESSERA_REQUIRE_TOOLS requires qt (never a silent green).
            support::unrun::Unrun::Tool(
                "no locale but C on this host: gettext ignores LANGUAGE there".to_owned(),
            )
            .skip("qt_translators addons");
            return;
        }
        let locale = a_non_c_locale();
        if !in_the_child("kirigami_addons_strings_follow_the_tessera_language", locale.as_deref()) {
            return;
        }
        for (language, cancel) in [("pt-BR", "Cancelar"), ("de", "Abbrechen"), ("en", "Cancel")] {
            shim::set_language(language);
            assert_eq!(
                shim::translate_ki18n(ADDONS_DOMAIN, "Cancel"),
                cancel,
                "Addons catalog in {language}"
            );
        }
    }

    fn kirigami_addons_strings_follow_the_tessera_language_under_a_c_utf8_locale() {
        // A daemon started with LC_ALL=C.UTF-8 (gettext treats it as C and ignores LANGUAGE)
        // still speaks the Tessera language: the shim moves LC_MESSAGES to en_US.UTF-8.
        if !installed_locales().iter().any(|name| name == "en_US.utf8") {
            support::unrun::Unrun::Tool(
                "no en_US.UTF-8 locale on this host: gettext ignores LANGUAGE".to_owned(),
            )
            .skip("qt_translators addons C.UTF-8");
            return;
        }
        if !in_the_child(
            "kirigami_addons_strings_follow_the_tessera_language_under_a_c_utf8_locale",
            Some("C.UTF-8"),
        ) {
            return;
        }
        for (language, cancel) in [("pt-BR", "Cancelar"), ("de", "Abbrechen"), ("en", "Cancel")] {
            shim::set_language(language);
            assert_eq!(
                shim::translate_ki18n(ADDONS_DOMAIN, "Cancel"),
                cancel,
                "Addons catalog in {language} under LC_ALL=C.UTF-8"
            );
        }
    }
}
