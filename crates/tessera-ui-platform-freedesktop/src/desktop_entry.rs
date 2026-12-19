// SPDX-License-Identifier: GPL-3.0-or-later
//! The freedesktop.org desktop entries Tessera ships and installs.

use std::collections::BTreeMap;

use freedesktop_desktop_entry::{DecodeError, Line, parse_line};

/// One line of a desktop entry file, as every walker over the entry needs it.
pub(crate) struct EntryLine<'a> {
    /// The line as written, line break included.
    pub(crate) raw: &'a str,
    /// `raw` without its line break.
    pub(crate) body: &'a str,
    /// The tokenized line, delegated to `freedesktop-desktop-entry`.
    pub(crate) parsed: Result<Line<'a>, DecodeError>,
    /// Whether the line sits in the `[Desktop Entry]` group; a header counts for
    /// the group it opens.
    pub(crate) in_desktop_entry: bool,
}

/// The lines of `text` in order, each with the group state the group rules give it.
///
/// The one place that decides which group a line belongs to, so `parse`, the
/// `Exec` rewrite and the `Hidden` edit cannot disagree. The raw line is kept
/// for the two that write the text back verbatim.
pub(crate) fn main_group_lines(text: &str) -> impl Iterator<Item = EntryLine<'_>> {
    let walk = |in_main_group: &mut bool, raw| Some(classify(raw, in_main_group));
    text.split_inclusive('\n').scan(false, walk)
}

/// `raw` as an [`EntryLine`]; `open` is whether the previous line left the main
/// group open, and moves to the group this line opens, if it is a header.
fn classify<'a>(raw: &'a str, open: &mut bool) -> EntryLine<'a> {
    let body = raw.trim_end_matches(['\r', '\n']);
    let parsed = parse_line(body.trim());
    if let Ok(Line::Group(group)) = &parsed {
        *open = group.trim() == "Desktop Entry";
    }
    EntryLine {
        raw,
        body,
        parsed,
        in_desktop_entry: *open,
    }
}

/// A parsed freedesktop.org desktop entry.
///
/// Only the `[Desktop Entry]` group is read; other groups are ignored, as the
/// specification requires for keys a launcher looks up. Keys are stored exactly
/// as written, so `Name[pt_BR]` and `Name` stay distinguishable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    fields: BTreeMap<String, String>,
}

impl DesktopEntry {
    /// Parses a desktop entry from file contents.
    pub fn parse(text: &str) -> Result<Self, DesktopEntryError> {
        let mut fields = BTreeMap::new();
        let mut saw_main_group = false;

        for (index, line) in main_group_lines(text).enumerate() {
            let line_number = index + 1;

            // Lines outside the main group are ignored, malformed or not, as
            // launchers only look up keys here.
            match line.parsed {
                Ok(Line::Comment(_)) => {}
                Ok(Line::Group(_)) => saw_main_group |= line.in_desktop_entry,
                Ok(Line::Entry(key, value)) if line.in_desktop_entry => {
                    let key = key.trim();

                    if key.is_empty() {
                        return Err(DesktopEntryError::MalformedLine(line_number));
                    }

                    fields.insert(key.to_owned(), value.trim().to_owned());
                }
                Ok(Line::Entry(..)) => {}
                Err(_) if line.in_desktop_entry => {
                    return Err(DesktopEntryError::MalformedLine(line_number));
                }
                Err(_) => {}
            }
        }

        if !saw_main_group {
            return Err(DesktopEntryError::MissingGroup);
        }

        Ok(Self { fields })
    }

    /// Returns the raw value of `key`, if present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(String::as_str)
    }

    /// Returns the raw value of `key`, or a typed error naming it.
    pub fn require(&self, key: &str) -> Result<&str, DesktopEntryError> {
        self.get(key)
            .ok_or_else(|| DesktopEntryError::MissingKey(key.to_owned()))
    }

    /// The `Type` key; launchers require `Application` here.
    pub fn entry_type(&self) -> Result<&str, DesktopEntryError> {
        self.require("Type")
    }

    /// The `Exec` key: the command line a launcher runs.
    pub fn exec(&self) -> Result<&str, DesktopEntryError> {
        self.require("Exec")
    }

    /// Whether `Hidden=true` suppresses the entry.
    pub fn is_hidden(&self) -> bool {
        self.get("Hidden") == Some("true")
    }

    /// Whether the session manager should run this autostart entry.
    ///
    /// `Hidden=true` suppresses an entry unconditionally: `xfce4-session`
    /// reads it at `xfce4-session/xfsm-global.c:264-265` (`xfce-mirror/xfce4-session`,
    /// tag `xfce4-session-4.20.4`). `RunHook`, `OnlyShowIn`, `NotShowIn`, `Type`
    /// and `TryExec` also skip an entry (`xfsm-global.c:266-346`).
    ///
    /// The GNOME extension `X-GNOME-Autostart-enabled` is **not** read by
    /// `xfce4-session`: the only `X-*` key it honours is
    /// `X-XFCE-Autostart-Override` (`xfce-mirror/xfce4-session`, tag
    /// `xfce4-session-4.20.4`, `xfsm-global.c:276-281`), and that key
    /// **forces** the launch by clearing the `OnlyShowIn` check instead of
    /// preventing a duplicate instance. De-duplication is the `GApplication`
    /// single-instance guard, never a desktop-entry key.
    pub fn autostart_enabled(&self) -> bool {
        !self.is_hidden()
    }
}

/// Why a desktop entry could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DesktopEntryError {
    /// No `[Desktop Entry]` group.
    #[error("missing [Desktop Entry] group")]
    MissingGroup,
    /// A line inside the main group is not `key=value`.
    #[error("malformed line {0}")]
    MalformedLine(usize),
    /// A required key is absent.
    #[error("missing key {0}")]
    MissingKey(String),
}
