// SPDX-License-Identifier: GPL-3.0-or-later
//! The localized name an application's `.desktop` file gives it.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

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
static MISSING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Localized `Name=` matching `id` by StartupWMClass, file id, name or command.
pub fn app_display_name(id: &str) -> Option<String> {
    let (locales, entries) = &*CATALOG;
    let mut missing = MISSING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    resolve_cached(id, &mut missing, |id| resolve(entries, locales, id))
}

fn resolve_cached(
    id: &str,
    missing: &mut HashSet<String>,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    if missing.contains(id) {
        return None;
    }
    let name = lookup(id);
    if name.is_none() {
        missing.insert(id.to_owned());
    }
    name
}

fn resolve(entries: &[DesktopEntry], locales: &[String], id: &str) -> Option<String> {
    let name = find_app_by_id(entries, Ascii::new(id))?.name(locales)?;
    (!name.is_empty()).then(|| name.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn remembers_ids_without_an_entry() {
        let mut missing = HashSet::new();
        let calls = AtomicUsize::new(0);
        for _ in 0..2 {
            assert_eq!(
                resolve_cached("org.example.absent", &mut missing, |_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    None
                }),
                None
            );
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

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
