// SPDX-License-Identifier: GPL-3.0-or-later
//! The glyph a list shows for an application whose own icon the system does not give: the symbol
//! of the window (`browser`, `terminal`, ...), a neutral name each library
//! maps to its own picture.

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
