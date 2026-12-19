// SPDX-License-Identifier: GPL-3.0-or-later
//! The XDG autostart entry the session launches, and the copy of the
//! application-menu entry that must not sit next to it.

use std::path::Path;

use freedesktop_desktop_entry::Line;

use super::ServiceError;
use super::provider::{ShippedFiles, launchable, shipped_template};
use crate::DesktopEntry;
use crate::desktop_entry::main_group_lines;
use tessera_ui::autostart::{AUTOSTART_ARG, is_controller_command};

pub(super) fn render_autostart(
    shipped: &ShippedFiles,
    data_dir: &Path,
    executable: &Path,
) -> Result<String, ServiceError> {
    let executable = launchable(executable)?;
    // Desktop entry string escaping is applied after Exec argument quoting.
    let escaped = executable
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('$', "\\\\$")
        .replace('`', "\\\\`")
        .replace('\t', "\\t")
        .replace('%', "%%");
    let template = shipped_template(
        data_dir,
        shipped.autostart_entry_name.as_ref(),
        shipped.autostart_entry.as_ref(),
    );
    rewrite_exec(&template, &format!("\"{escaped}\" {AUTOSTART_ARG}"))
}

/// Rewrites the `Exec=` line of the `[Desktop Entry]` group, keeping every other line.
///
/// An entry left by a previous executable can carry user edits (comments, extra
/// keys, localized entries such as `Name[pt_BR]`). Only the stale `Exec=` line
/// is replaced; everything else is written back verbatim, so a customization is
/// never destroyed silently.
pub(super) fn rewrite_exec(contents: &str, exec: &str) -> Result<String, ServiceError> {
    let mut rewritten = String::with_capacity(contents.len() + exec.len());
    let mut replaced = false;
    for line in main_group_lines(contents) {
        match line.parsed {
            Ok(Line::Entry(key, _))
                if line.in_desktop_entry && !replaced && key.trim() == "Exec" =>
            {
                rewritten.push_str("Exec=");
                rewritten.push_str(exec);
                rewritten.push_str(&line.raw[line.body.len()..]);
                replaced = true;
            }
            _ => rewritten.push_str(line.raw),
        }
    }
    if !replaced {
        return Err(ServiceError::EntryExec);
    }
    Ok(rewritten)
}

/// `contents` with the main group's `Hidden` key dropped, or set to true when `hidden`.
///
/// Every other line is kept verbatim, like [`rewrite_exec`]: `Hidden=true` is the
/// key a session honours to skip an entry, and the only way a user directory
/// disables an entry a system directory ships.
pub(super) fn set_hidden(contents: &str, hidden: bool) -> String {
    let mut out = String::with_capacity(contents.len() + "Hidden=true\n".len());
    for line in main_group_lines(contents) {
        match line.parsed {
            Ok(Line::Entry(key, _)) if line.in_desktop_entry && key.trim() == "Hidden" => {}
            Ok(Line::Group(_)) => {
                out.push_str(line.raw);
                if line.in_desktop_entry && hidden {
                    if !line.raw.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str("Hidden=true\n");
                }
            }
            _ => out.push_str(line.raw),
        }
    }
    out
}

/// `Icon` key carried by the autostart entry Tessera owns: the application id,
/// the name the icon theme installs the icon under.
const AUTOSTART_ICON: &str = tessera_ui::APPLICATION_ID;

/// Whether `contents` is the autostart entry Tessera owns.
///
/// Identity comes from the keys a session launcher reads, never from a byte
/// comparison: moving or upgrading the executable changes `Exec=` while the
/// entry stays Tessera's. Malformed text, another application, or a copy the
/// user repurposed is foreign and must be left untouched.
pub fn is_managed_autostart_entry(contents: &str) -> bool {
    let Ok(entry) = DesktopEntry::parse(contents) else {
        return false;
    };
    entry.entry_type().ok() == Some("Application")
        && entry.get("Icon") == Some(AUTOSTART_ICON)
        && entry.exec().is_ok_and(is_controller_command)
}

/// Rewrites the `Exec=` line of a managed entry to the one `rendered` carries,
/// as [`rewrite_exec`] does: every other line is written back verbatim.
pub(super) fn migrate_autostart_exec(
    contents: &str,
    rendered: &str,
) -> Result<String, ServiceError> {
    // The crate's `DesktopEntry` keeps values as written. The library's own
    // `DesktopEntry::exec` unescapes them, and the escaped form is what has to
    // go back into the file.
    let entry = DesktopEntry::parse(rendered).map_err(|_| ServiceError::EntryExec)?;
    let exec = entry.exec().map_err(|_| ServiceError::EntryExec)?;
    rewrite_exec(contents, exec)
}

/// The contents of the autostart entry at `path`, or `None` when it is absent.
///
/// An entry that is not a regular file, or that [`is_managed_autostart_entry`]
/// does not recognise as Tessera's, is refused untouched.
pub(super) fn read_owned_entry(path: &Path) -> Result<Option<String>, ServiceError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err(ServiceError::Path(path.to_path_buf()));
            }
            let contents = std::fs::read_to_string(path)?;
            if !is_managed_autostart_entry(&contents) {
                return Err(ServiceError::Path(path.to_path_buf()));
            }
            Ok(Some(contents))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Removes the application-menu entry when the autostart directory holds an
/// unmodified copy of the shipped file.
///
/// A copy of the shipped application-menu entry in the autostart directory
/// starts Tessera in preferences mode at every login, next to the controller
/// the autostart entry starts. Only a byte-identical copy of the shipped file
/// is removed; an edited copy belongs to the user and is left alone.
/// Returns the removed contents so a failed toggle can put the copy back.
pub(super) fn remove_menu_entry_copy(
    shipped: &ShippedFiles,
    data_dir: &Path,
    autostart_dir: &Path,
) -> Result<Option<String>, ServiceError> {
    let menu = autostart_dir.join(shipped.menu_entry_name.as_ref());
    match std::fs::read_to_string(&menu) {
        Ok(contents)
            if contents
                == shipped_template(
                    data_dir,
                    shipped.menu_entry_name.as_ref(),
                    shipped.menu_entry.as_ref(),
                ) =>
        {
            std::fs::remove_file(&menu)?;
            Ok(Some(contents))
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::APPLICATION_ID;

    #[test]
    fn rewrite_exec_keeps_every_key_but_the_exec_line() {
        let contents = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Tessera\n\
             Name[pt_BR]=Tessera\n\
             # a user comment\n\
             X-Tessera-User=keep\n\
             Exec=\"/old/tessera\" --autostart\n\
             Icon={APPLICATION_ID}\n"
        );

        let rewritten = rewrite_exec(&contents, "\"/new/tessera\" --autostart").unwrap();

        assert_eq!(
            rewritten,
            format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name=Tessera\n\
                 Name[pt_BR]=Tessera\n\
                 # a user comment\n\
                 X-Tessera-User=keep\n\
                 Exec=\"/new/tessera\" --autostart\n\
                 Icon={APPLICATION_ID}\n"
            )
        );
    }

    #[test]
    fn rewrite_exec_ignores_an_exec_line_outside_the_main_group() {
        let contents = "[Desktop Entry]\n\
                        Type=Application\n\
                        Exec=\"/old/tessera\" --autostart\n\
                        \n\
                        [Desktop Action new-window]\n\
                        Exec=/old/tessera --new-window\n";

        let rewritten = rewrite_exec(contents, "\"/new/tessera\" --autostart").unwrap();

        assert!(
            rewritten.contains("Exec=/old/tessera --new-window"),
            "an action group's Exec must not be rewritten: {rewritten}"
        );
        assert!(
            rewritten.contains("Exec=\"/new/tessera\" --autostart"),
            "the main group's Exec must be rewritten: {rewritten}"
        );
    }

    #[test]
    fn rewrite_exec_reports_an_entry_without_an_exec_line() {
        let contents = format!("[Desktop Entry]\nType=Application\nIcon={APPLICATION_ID}\n");

        assert!(rewrite_exec(&contents, "\"/new/tessera\" --autostart").is_err());
    }

    #[test]
    fn migrating_takes_the_main_group_exec_with_its_escapes_verbatim() {
        let rendered = "[Desktop Entry]\nType=Application\n\
                        Exec=\"/opt/a\\\\$b/tessera\" --autostart\n\
                        [Desktop Action new-window]\nExec=/usr/bin/tessera --new-window\n";
        let previous =
            "[Desktop Entry]\nType=Application\nExec=/old/tessera --autostart\nX-Kept=1\n";

        assert_eq!(
            migrate_autostart_exec(previous, rendered).unwrap(),
            "[Desktop Entry]\nType=Application\n\
             Exec=\"/opt/a\\\\$b/tessera\" --autostart\nX-Kept=1\n"
        );
    }

    #[test]
    fn a_group_header_with_trailing_spaces_still_opens_the_main_group() {
        for header in [
            "[Desktop Entry]   ",
            "   [Desktop Entry]",
            "[Desktop Entry]\t",
        ] {
            let contents = format!("{header}\nType=Application\nExec=/old/tessera --autostart\n");

            assert_eq!(
                DesktopEntry::parse(&contents).unwrap().exec(),
                Ok("/old/tessera --autostart"),
                "parse must read the main group opened by {header:?}"
            );
            assert_eq!(
                rewrite_exec(&contents, "/new/tessera --autostart").unwrap(),
                format!("{header}\nType=Application\nExec=/new/tessera --autostart\n"),
                "rewrite_exec must find the main group opened by {header:?}"
            );
            assert_eq!(
                set_hidden(&contents, true),
                format!("{header}\nHidden=true\nType=Application\nExec=/old/tessera --autostart\n"),
                "set_hidden must find the main group opened by {header:?}"
            );
        }
    }
}
