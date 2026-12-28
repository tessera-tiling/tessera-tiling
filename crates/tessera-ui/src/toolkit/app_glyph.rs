// SPDX-License-Identifier: GPL-3.0-or-later
//! The glyph a list shows for an application whose own icon the system does not give: the symbol
//! of the window (`browser`, `terminal`, ...), a neutral name each library
//! maps to its own picture.

pub fn application_icon<'a>(
    app: &'a str,
    glyph: &'a str,
    fallback: &'a str,
    mut has: impl FnMut(&str) -> bool,
) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    let id = app.trim_end_matches(".desktop");
    if let Some(name) = [glyph, id]
        .into_iter()
        .find(|name| !name.is_empty() && has(name))
    {
        return Cow::Borrowed(name);
    }
    let last = id.rsplit('.').next().unwrap_or(id).to_lowercase();
    if !last.is_empty() && has(&last) {
        Cow::Owned(last)
    } else {
        Cow::Borrowed(fallback)
    }
}

pub enum HealthGlyph {
    Circled(&'static [&'static [(f64, f64)]]),
    Banner(Option<&'static str>),
}

pub const fn health_glyph(symbol: Option<super::component::Symbol>) -> HealthGlyph {
    use super::component::Symbol;
    match symbol {
        Some(Symbol::StatusGranted) => {
            HealthGlyph::Circled(&[&[(7.5, 12.5), (10.5, 15.5), (16.5, 9.0)]])
        }
        Some(Symbol::StatusDenied) => {
            HealthGlyph::Circled(&[&[(9.0, 9.0), (15.0, 15.0)], &[(15.0, 9.0), (9.0, 15.0)]])
        }
        Some(Symbol::Warning) => HealthGlyph::Banner(Some("dialog-warning-symbolic")),
        Some(Symbol::StatusUnknown) => HealthGlyph::Banner(Some("dialog-information-symbolic")),
        _ => HealthGlyph::Banner(None),
    }
}

/// The kind of application a glyph stands for; [`AppGlyph::Window`] is the plain window of an
/// application the core cannot tell.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AppGlyph {
    /// A web browser (`browser`).
    Browser,
    /// A terminal emulator (`terminal`).
    Terminal,
    /// A text or code editor (`editor`).
    Editor,
    /// A calculator (`calc`).
    Calculator,
    /// A file manager (`folder`).
    Folder,
    /// A music player (`music`).
    Music,
    /// Any other application (`window`).
    Window,
}

const KINDS: [(AppGlyph, &[&str]); 6] = [
    (
        AppGlyph::Browser,
        &[
            "browser",
            "firefox",
            "chrome",
            "chromium",
            "safari",
            "brave",
            "edge",
            "vivaldi",
            "opera",
            "epiphany",
            "librewolf",
            "zen",
        ],
    ),
    (
        AppGlyph::Terminal,
        &[
            "terminal",
            "konsole",
            "alacritty",
            "kitty",
            "iterm",
            "iterm2",
            "wezterm",
            "xterm",
            "ghostty",
            "foot",
            "tilix",
            "xfce4-terminal",
        ],
    ),
    (
        AppGlyph::Editor,
        &[
            "editor",
            "code",
            "vscode",
            "vim",
            "nvim",
            "emacs",
            "sublime",
            "zed",
            "gedit",
            "kate",
            "xcode",
            "textedit",
            "notepad",
            "idea",
            "gnome-text-editor",
            "mousepad",
        ],
    ),
    (
        AppGlyph::Calculator,
        &["calculator", "calc", "kcalc", "galculator"],
    ),
    (
        AppGlyph::Folder,
        &[
            "files", "nautilus", "finder", "dolphin", "thunar", "nemo", "explorer",
        ],
    ),
    (
        AppGlyph::Music,
        &[
            "music",
            "spotify",
            "rhythmbox",
            "amarok",
            "itunes",
            "lollypop",
        ],
    ),
];

impl AppGlyph {
    /// The glyph of an application known by its `names` (its identity, its display name): the
    /// first kind one of their words names, [`AppGlyph::Window`] when none does.
    pub fn of<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        for name in names {
            let lower = name.to_lowercase();
            for word in lower.split(|c: char| !c.is_alphanumeric() && c != '-') {
                // `gnome-terminal`: a hyphenated word counts by its parts too.
                let parts = std::iter::once(word).chain(word.split('-'));
                for part in parts {
                    if let Some((glyph, _)) = KINDS.iter().find(|(_, words)| words.contains(&part))
                    {
                        return *glyph;
                    }
                }
            }
        }
        Self::Window
    }
}
