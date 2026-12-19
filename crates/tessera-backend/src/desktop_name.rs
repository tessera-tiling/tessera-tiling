// SPDX-License-Identifier: GPL-3.0-or-later
//! The localized name an application's `.desktop` file gives it.

use std::sync::LazyLock;

use freedesktop_desktop_entry::{
    DesktopEntry, desktop_entries, find_app_by_id, get_languages_from_env, unicase::Ascii,
};

/// Installed entries and user's locales, read once.
/// shortcut: applications installed after start are not seen until restart; add desktop-entry change watch if needed.
static CATALOG: LazyLock<(Vec<String>, Vec<DesktopEntry>)> = LazyLock::new(|| {
    let locales = get_languages_from_env();
    let entries = desktop_entries(&locales);
    (locales, entries)
});

/// Localized `Name=` matching `id` by StartupWMClass, file id, name or command.
pub fn app_display_name(id: &str) -> Option<String> {
    let (locales, entries) = &*CATALOG;
    resolve(entries, locales, id)
}

fn resolve(entries: &[DesktopEntry], locales: &[String], id: &str) -> Option<String> {
    let name = find_app_by_id(entries, Ascii::new(id))?.name(locales)?;
    (!name.is_empty()).then(|| name.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_application_in_user_locale() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("org.mozilla.firefox.desktop");
        std::fs::write(
            &path,
            "[Desktop Entry]\nType=Application\nName=Firefox\nName[pt_BR]=Raposa de Fogo\nExec=firefox\n",
        )
        .expect("write entry");
        let pt = vec!["pt_BR".to_string()];
        let entries = vec![DesktopEntry::from_path(&path, Some(&pt)).expect("parse entry")];

        assert_eq!(
            resolve(&entries, &pt, "org.mozilla.firefox").as_deref(),
            Some("Raposa de Fogo")
        );
        assert_eq!(
            resolve(&entries, &[], "org.mozilla.firefox").as_deref(),
            Some("Firefox")
        );
        assert_eq!(resolve(&entries, &pt, "org.example.absent"), None);
    }
}
