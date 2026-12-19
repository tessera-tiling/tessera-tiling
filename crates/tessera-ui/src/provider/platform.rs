// SPDX-License-Identifier: GPL-3.0-or-later
//! The operating system and the Linux desktop a session runs on.

use crate::preferences::{
    DesktopLimits, LengthUnit, ModifierNames, ReservedArea, SessionTerms, StatusIconPlace,
    SystemNotices, WorkspaceLimit,
};

/// Desktop names, their core identity and whether their own toolkit is Qt.
const DESKTOPS: [(&str, Option<Desktop>, bool); 4] = [
    ("GNOME", Some(Desktop::Gnome), false),
    ("KDE", Some(Desktop::Plasma), true),
    ("XFCE", Some(Desktop::Xfce), false),
    ("LXQt", None, true),
];

/// The names in `xdg` (a colon-separated `XDG_CURRENT_DESKTOP`), blanks trimmed. The one
/// parse of that variable: a desktop is matched against these, in any case.
fn desktop_tokens(xdg: &str) -> impl Iterator<Item = &str> {
    xdg.split(':').map(str::trim)
}

/// Whether `desktop` (a colon-separated `XDG_CURRENT_DESKTOP`) lists a desktop whose own
/// toolkit is Qt, in any case and position. One definition for the Qt provider's probe and for
/// the composition root's stand-in of a Qt plugin that is not installed.
#[must_use]
pub fn is_qt_desktop(desktop: &str) -> bool {
    desktop_tokens(desktop).any(|name| {
        DESKTOPS
            .iter()
            .any(|(known, _, qt)| *qt && known.eq_ignore_ascii_case(name))
    })
}

/// Whether `desktop` (a colon-separated `XDG_CURRENT_DESKTOP`) lists XFCE, in any case and
/// position. There plain GTK, which follows the desktop's GTK theme, outranks libadwaita.
#[must_use]
pub fn is_xfce_desktop(desktop: &str) -> bool {
    desktop_tokens(desktop).any(|name| {
        DESKTOPS.iter().any(|(known, desktop, _)| {
            *desktop == Some(Desktop::Xfce) && known.eq_ignore_ascii_case(name)
        })
    })
}
/// The preferred provider family of a known Linux desktop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopToolkit {
    Adwaita,
    Gtk,
    Qt,
}

impl DesktopToolkit {
    /// The provider family of the first known desktop in `xdg`; `None` for unknown desktops.
    pub fn for_desktop(xdg: &str) -> Option<Self> {
        desktop_tokens(xdg).find_map(|name| {
            [
                ("GNOME", Self::Adwaita),
                ("XFCE", Self::Gtk),
                ("KDE", Self::Qt),
                ("LXQt", Self::Qt),
            ]
            .into_iter()
            .find_map(|(known, toolkit)| known.eq_ignore_ascii_case(name).then_some(toolkit))
        })
    }
}

/// The operating system a provider serves.
///
/// A closed list of answers. `#[non_exhaustive]` because a
/// platform is added with its first provider.
///
/// The `neutral_boundary` contract: selection receives a platform in its session facts, not from the host.
/// ```compile_fail,E0599
/// use tessera_ui::Platform as Host;
/// Host::current();
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, strum::EnumCount, Eq, Hash, PartialEq)]
pub enum Platform {
    Linux,
    MacOs,
    Windows,
}

impl Platform {
    // Its length is the variant count: a variant added without a row here does not compile.
    const ALL: [Self; <Self as strum::EnumCount>::COUNT] =
        [Self::Linux, Self::MacOs, Self::Windows];

    /// The canonical name of this platform.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::MacOs => "macos",
            Self::Windows => "windows",
        }
    }

    /// The platform `os` names; `None` for a platform no provider is written for yet.
    pub fn from_os(os: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|platform| platform.as_str() == os)
    }
}

/// The wording the preferences follow on `platform`: the one table from a platform to its
/// [`SessionTerms`]. `None` (a session that names no platform) gets the generic wording.
#[must_use]
pub fn session_terms(platform: Option<Platform>) -> SessionTerms {
    match platform {
        Some(Platform::MacOs) => SessionTerms {
            length_unit: LengthUnit::Points,
            status_icon: StatusIconPlace::MenuBar,
            system_notices: SystemNotices::NotificationCenter,
            reserved_area: ReservedArea::MenuBarAndDock,
            modifier_names: ModifierNames::Glyphs,
        },
        Some(Platform::Windows) => SessionTerms {
            system_notices: SystemNotices::ToastArea,
            reserved_area: ReservedArea::Taskbar,
            modifier_names: ModifierNames::Win,
            ..SessionTerms::default()
        },
        Some(Platform::Linux) | None => SessionTerms::default(),
    }
}

/// What the window system of `platform` cannot back, whatever its backend reports; `None` limits
/// nothing. The preferences read these facts, never the platform.
#[must_use]
pub const fn desktop_limits(platform: Option<Platform>) -> DesktopLimits {
    match platform {
        Some(Platform::MacOs) => DesktopLimits {
            no_mcp: false,
            primary_is_command: true,
            padding_needs_builtin_output: true,
            workspaces: Some(WorkspaceLimit::NoPublicApi),
        },
        Some(Platform::Windows) => DesktopLimits {
            no_mcp: true,
            primary_is_command: false,
            padding_needs_builtin_output: false,
            workspaces: Some(WorkspaceLimit::UnlistedDesktops),
        },
        Some(Platform::Linux) | None => DesktopLimits {
            no_mcp: false,
            primary_is_command: false,
            padding_needs_builtin_output: false,
            workspaces: None,
        },
    }
}

/// Catalog label for the session's system notification channel.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StyleLabel(pub tessera_i18n::Message);

/// Catalog label for the control that includes reserved work area.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UsableAreaCopy(pub tessera_i18n::Message);
/// A Linux desktop whose name a preferences row carries ("the GNOME panels", "Plasma
/// notifications"). It reaches the rows through the model, filled by the composition root
/// from the session's `XDG_CURRENT_DESKTOP`: no row reads the environment itself.
///
/// A closed list of answers. A desktop is added with the catalog text that
/// names it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Desktop {
    Gnome,
    Plasma,
    Xfce,
}

impl Desktop {
    /// The preferences copy for the panels this desktop reserves.
    pub const fn usable_area_copy(self) -> UsableAreaCopy {
        UsableAreaCopy(match self {
            Self::Gnome => tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR_GNOME,
            Self::Plasma => tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR_PLASMA,
            Self::Xfce => tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR_XFCE,
        })
    }

    /// The preferences copy for this desktop's system notices.
    pub const fn notice_style_label(self) -> StyleLabel {
        StyleLabel(match self {
            Self::Gnome => tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_GNOME,
            Self::Plasma => tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_PLASMA,
            Self::Xfce => tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_XFCE,
        })
    }

    /// The desktop's canonical About-pane name.
    pub const fn about_name(self) -> &'static str {
        match self {
            Self::Gnome => "GNOME",
            Self::Plasma => "Plasma",
            Self::Xfce => "XFCE",
        }
    }

    /// The UI provider name shown for this desktop.
    pub fn about_provider(self, provider: &str) -> String {
        match self {
            Self::Gnome if provider.starts_with("libadwaita") => "GTK 4 · libadwaita".to_owned(),
            Self::Plasma => provider
                .strip_prefix("Qt ")
                .and_then(|version| version.split('.').next())
                .map(|major| format!("Qt {major} · Kirigami"))
                .unwrap_or_else(|| provider.to_owned()),
            _ => provider.to_owned(),
        }
    }

    /// The desktop `xdg` (a colon-separated `XDG_CURRENT_DESKTOP`) names: its first entry
    /// that is one of these desktops, case and blanks aside; `None` for any other list.
    pub fn named_by(xdg: &str) -> Option<Self> {
        desktop_tokens(xdg).find_map(|name| {
            DESKTOPS
                .iter()
                .find(|(known, _, _)| known.eq_ignore_ascii_case(name))
                .and_then(|(_, desktop, _)| *desktop)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_all_names_every_variant_once() {
        let names: std::collections::HashSet<_> =
            Platform::ALL.iter().map(|p| p.as_str()).collect();
        assert_eq!(names.len(), <Platform as strum::EnumCount>::COUNT);
        for platform in Platform::ALL {
            assert_eq!(Platform::from_os(platform.as_str()), Some(platform));
        }
    }

    #[test]
    fn each_platform_maps_to_the_terms_its_session_offers() {
        use crate::preferences::{
            LengthUnit, ModifierNames, ReservedArea, StatusIconPlace, SystemNotices,
        };

        let macos = session_terms(Some(Platform::MacOs));
        assert_eq!(macos.length_unit, LengthUnit::Points);
        assert_eq!(macos.status_icon, StatusIconPlace::MenuBar);
        assert_eq!(macos.system_notices, SystemNotices::NotificationCenter);
        assert_eq!(macos.reserved_area, ReservedArea::MenuBarAndDock);
        assert_eq!(macos.modifier_names, ModifierNames::Glyphs);
        let windows = session_terms(Some(Platform::Windows));
        assert_eq!(windows.system_notices, SystemNotices::ToastArea);
        assert_eq!(windows.reserved_area, ReservedArea::Taskbar);
        assert_eq!(windows.modifier_names, ModifierNames::Win);
        assert_eq!(session_terms(Some(Platform::Linux)), session_terms(None));
        assert_eq!(session_terms(None).modifier_names, ModifierNames::Super);
    }

    #[test]
    fn each_platform_maps_to_the_limits_its_desktop_has() {
        assert_eq!(desktop_limits(Some(Platform::Linux)), desktop_limits(None));
        assert_eq!(desktop_limits(None), DesktopLimits::default());
        assert!(desktop_limits(Some(Platform::Windows)).no_mcp);
        assert!(desktop_limits(Some(Platform::MacOs)).padding_needs_builtin_output);
    }

    #[rstest::rstest]
    #[case::macos(Some(Platform::MacOs), true)]
    #[case::windows(Some(Platform::Windows), false)]
    #[case::linux(Some(Platform::Linux), false)]
    #[case::unknown(None, false)]
    fn only_macos_reads_primary_as_command(
        #[case] platform: Option<Platform>,
        #[case] command: bool,
    ) {
        assert_eq!(desktop_limits(platform).primary_is_command, command);
    }

    #[test]
    fn a_desktop_is_named_by_any_entry_of_the_xdg_list() {
        for (xdg, desktop) in [
            ("GNOME", Some(Desktop::Gnome)),
            ("ubuntu:GNOME", Some(Desktop::Gnome)),
            ("gnome-classic:gnome", Some(Desktop::Gnome)),
            ("KDE", Some(Desktop::Plasma)),
            (" kde ", Some(Desktop::Plasma)),
            ("XFCE", Some(Desktop::Xfce)),
            (" xfce ", Some(Desktop::Xfce)),
            ("ubuntu:XFCE", Some(Desktop::Xfce)),
            ("LXQt", None),
            ("GNOME-Flashback", None),
            ("", None),
        ] {
            assert_eq!(Desktop::named_by(xdg), desktop, "{xdg:?}");
        }
    }
    #[test]
    fn about_names_are_canonical_and_provider_labels_follow_desktop() {
        assert_eq!(Desktop::Gnome.about_name(), "GNOME");
        assert_eq!(
            Desktop::Gnome.about_provider("libadwaita 1.5"),
            "GTK 4 · libadwaita"
        );
        assert_eq!(Desktop::Plasma.about_name(), "Plasma");
        assert_eq!(
            Desktop::Plasma.about_provider("Qt 6.8.1"),
            "Qt 6 · Kirigami"
        );
        assert_eq!(Desktop::Xfce.about_provider("GTK 4"), "GTK 4");
        assert_eq!(Desktop::Plasma.about_provider("GTK 4"), "GTK 4");
    }

    #[test]
    fn a_qt_desktop_is_any_entry_of_the_xdg_list() {
        for (xdg, qt) in [
            ("KDE", true),
            (" lxqt ", true),
            ("ubuntu:GNOME:kde", true),
            ("GNOME", false),
            ("KDE-Plasma", false),
            ("", false),
        ] {
            assert_eq!(is_qt_desktop(xdg), qt, "{xdg:?}");
        }
    }

    #[test]
    fn an_xfce_desktop_is_any_entry_of_the_xdg_list() {
        for (xdg, xfce) in [
            ("XFCE", true),
            (" xfce ", true),
            ("ubuntu:XFCE", true),
            ("GNOME", false),
            ("KDE", false),
            ("XFCE4", false),
            ("", false),
        ] {
            assert_eq!(is_xfce_desktop(xdg), xfce, "{xdg:?}");
        }
    }

    #[test]
    fn each_platform_maps_to_the_terms_and_limits_its_session_has() {
        let macos = session_terms(Some(Platform::MacOs));
        assert_eq!(macos.length_unit, LengthUnit::Points);
        assert_eq!(macos.status_icon, StatusIconPlace::MenuBar);
        assert_eq!(macos.system_notices, SystemNotices::NotificationCenter);
        assert_eq!(macos.reserved_area, ReservedArea::MenuBarAndDock);
        assert_eq!(macos.modifier_names, ModifierNames::Glyphs);
        let windows = session_terms(Some(Platform::Windows));
        assert_eq!(windows.system_notices, SystemNotices::ToastArea);
        assert_eq!(windows.reserved_area, ReservedArea::Taskbar);
        assert_eq!(windows.modifier_names, ModifierNames::Win);
        assert_eq!(session_terms(Some(Platform::Linux)), session_terms(None));
        assert_eq!(session_terms(None).modifier_names, ModifierNames::Super);

        assert!(desktop_limits(Some(Platform::Windows)).no_mcp);
        assert!(desktop_limits(Some(Platform::MacOs)).padding_needs_builtin_output);
        assert_eq!(
            desktop_limits(Some(Platform::Linux)),
            DesktopLimits::default()
        );
        assert_eq!(desktop_limits(None), DesktopLimits::default());
    }
}
