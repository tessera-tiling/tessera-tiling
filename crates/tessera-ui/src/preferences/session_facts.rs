// SPDX-License-Identifier: GPL-3.0-or-later
//! The session facts the About pane states, typed: the window manager and the kind of session.
//!
//! The composition root fills them from what the backend and the system observed; the words a
//! person reads come from the catalog here, so a backend that rewords its own name changes no
//! text and no language shows a foreign one.

use crate::Desktop;
use tessera_i18n::Localizer;

/// The display server a Linux session runs.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DisplayServer {
    X11,
    Wayland,
    /// A session type this build does not name; the system's own word.
    Other(String),
}

impl DisplayServer {
    /// The session type the system reported (`x11`, `wayland`, …).
    pub fn reported(kind: &str) -> Self {
        match kind {
            "x11" => Self::X11,
            "wayland" => Self::Wayland,
            other => Self::Other(other.to_owned()),
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::X11 => "X11",
            Self::Wayland => "Wayland",
            Self::Other(kind) => kind,
        }
    }
}

/// The kind of session Tessera runs in.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SessionKind {
    /// The session did not report it; the pane says so.
    #[default]
    Unreported,
    /// A desktop session: the desktops it names and its display server, each when reported.
    Desktop {
        /// Entries of `XDG_CURRENT_DESKTOP`, in environment order.
        desktop: Option<Vec<String>>,
        /// The display server the session named, when reported.
        display: Option<DisplayServer>,
    },
    /// A macOS session: the system and its interface layer.
    MacosAqua { major: u32 },
    /// A Windows session: the product generation (`10`, `11`).
    Windows { major: u32 },
}

impl SessionKind {
    /// The desktop and display server the environment reported; `Unreported` when it gave
    /// neither. `desktop` contains the entries of `XDG_CURRENT_DESKTOP`, in order.
    pub fn desktop(desktop: Option<&str>, session_type: Option<&str>) -> Self {
        let desktop = desktop
            .map(|desktop| {
                desktop
                    .split(':')
                    .filter(|part| !part.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|desktop| !desktop.is_empty());
        let display = session_type.map(DisplayServer::reported);
        if desktop.is_none() && display.is_none() {
            return Self::Unreported;
        }
        Self::Desktop { desktop, display }
    }

    /// The desktop relevant to notices: the reported identity, otherwise the observed manager's
    /// desktop identity.
    pub fn notices_desktop(&self, window_manager: &WindowManagerId) -> Option<Desktop> {
        let session = match self {
            Self::Desktop {
                desktop: Some(names),
                ..
            } => names.iter().find_map(|name| Desktop::named_by(name)),
            _ => None,
        };
        session.or(match window_manager {
            WindowManagerId::GnomeShell => Some(Desktop::Gnome),
            WindowManagerId::KWin => Some(Desktop::Plasma),
            _ => None,
        })
    }

    /// The session as a person names it: the desktop with its display server, or the system
    /// and its interface layer; empty when it was not reported.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::Unreported => String::new(),
            Self::Desktop {
                desktop: Some(desktop),
                display: Some(display),
            } => localizer.text_with_pairs(
                "ui-about-session-desktop",
                &[
                    ("desktop", desktop.join(", ")),
                    ("display", display.name().to_owned()),
                ],
            ),
            Self::Desktop {
                desktop: Some(only),
                display: None,
            } => only.join(", "),
            Self::Desktop {
                desktop: None,
                display: Some(DisplayServer::Other(only)),
            } => only.clone(),
            Self::Desktop {
                desktop: None,
                display: Some(display),
            } => display.name().to_owned(),
            Self::Desktop {
                desktop: None,
                display: None,
            } => String::new(),
            Self::MacosAqua { major } => {
                localizer.text_with_pairs("ui-about-session-macos", &[("major", major.to_string())])
            }
            Self::Windows { major } => localizer
                .text_with_pairs("ui-about-session-windows", &[("major", major.to_string())]),
        }
    }
}

/// The window manager or compositor Tessera observes.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WindowManagerId {
    /// The session did not report one; the pane says so.
    #[default]
    Unreported,
    /// The macOS window server, reached through Accessibility.
    MacosWindowServer,
    /// GNOME Shell with the extension Tessera ships.
    GnomeShell,
    /// KWin with the script Tessera ships.
    KWin,
    /// Any other manager, by the name it reports.
    Named(String),
}

impl WindowManagerId {
    /// The window manager as a person names it; empty when it was not reported.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::Unreported => String::new(),
            Self::MacosWindowServer => localizer.text("ui-about-window-manager-macos"),
            Self::GnomeShell => localizer.text("ui-about-gnome-shell-extension"),
            Self::KWin => localizer.text("ui-about-kwin-script"),
            Self::Named(name) => name.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_and_the_display_server_read_as_one_line() {
        let en = Localizer::with_locale("en");
        let kind = SessionKind::desktop(Some("XFCE"), Some("x11"));
        assert_eq!(kind.text(&en), "XFCE · X11");
        assert_eq!(
            SessionKind::desktop(Some("ubuntu:GNOME"), Some("wayland")).text(&en),
            "ubuntu, GNOME · Wayland"
        );
        assert_eq!(SessionKind::desktop(None, Some("mir")).text(&en), "mir");
        assert_eq!(SessionKind::desktop(Some("KDE"), None).text(&en), "KDE");
        assert_eq!(
            SessionKind::desktop(Some(":"), None),
            SessionKind::Unreported
        );
    }
    #[test]
    fn notices_use_structured_session_names_before_manager_fallback() {
        let session = SessionKind::desktop(Some("ubuntu:GNOME"), None);
        assert_eq!(
            session.notices_desktop(&WindowManagerId::KWin),
            Some(Desktop::Gnome)
        );
        assert_eq!(
            SessionKind::Unreported.notices_desktop(&WindowManagerId::KWin),
            Some(Desktop::Plasma)
        );
        assert_eq!(
            SessionKind::Unreported.notices_desktop(&WindowManagerId::GnomeShell),
            Some(Desktop::Gnome)
        );
        assert_eq!(
            SessionKind::Unreported.notices_desktop(&WindowManagerId::Unreported),
            None
        );
    }

    #[test]
    fn a_macos_session_names_its_system_in_every_locale() {
        let kind = SessionKind::MacosAqua { major: 27 };
        let english = kind.text(&Localizer::with_locale("en"));
        assert!(english.starts_with("macOS 27"), "{english}");
        for locale in ["pt-BR", "ja"] {
            assert_eq!(kind.text(&Localizer::with_locale(locale)), english);
        }
    }

    #[test]
    fn the_known_window_managers_are_worded_by_the_catalog() {
        let pt = Localizer::with_locale("pt-BR");
        assert_eq!(
            WindowManagerId::MacosWindowServer.text(&pt),
            pt.text("ui-about-window-manager-macos")
        );
        assert_eq!(
            WindowManagerId::GnomeShell.text(&pt),
            pt.text("ui-about-gnome-shell-extension")
        );
        assert_eq!(
            WindowManagerId::KWin.text(&pt),
            pt.text("ui-about-kwin-script")
        );
        assert_eq!(
            WindowManagerId::Named("xfwm4".to_owned()).text(&pt),
            "xfwm4"
        );
        assert_eq!(WindowManagerId::Unreported.text(&pt), "");
    }

    #[test]
    fn a_windows_session_names_its_generation() {
        let en = Localizer::with_locale("en");
        assert_eq!(SessionKind::Windows { major: 11 }.text(&en), "Windows 11");
        assert_eq!(SessionKind::Windows { major: 10 }.text(&en), "Windows 10");
    }
}
