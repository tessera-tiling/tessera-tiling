// SPDX-License-Identifier: GPL-3.0-or-later
//! The content of an application main menu (the macOS menu bar): which items, in which order,
//! with which catalog title and key equivalent. A provider maps each [`AppMenuAction`] to its
//! toolkit's own action and builds the menu; it decides no item of its own.

use tessera_i18n::{Message, ids};

use super::TrayAction;
use crate::SectionId;

/// What an item of the main menu does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppMenuAction {
    About,
    Preferences,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    CloseWindow,
}

/// One item: its title, what it does and its key equivalent with the command modifier
/// (plus shift or option when set; an empty `key` has none).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppMenuItem {
    pub title: Message,
    pub action: AppMenuAction,
    pub key: &'static str,
    pub shift: bool,
    pub option: bool,
}

/// One entry of a submenu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppMenuEntry {
    Item(AppMenuItem),
    Separator,
}

/// A submenu; the application menu has no title of its own (the system shows the app name).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppSubmenu {
    pub title: Option<Message>,
    pub entries: &'static [AppMenuEntry],
}

const fn item(
    title: Message,
    action: AppMenuAction,
    key: &'static str,
    shift: bool,
    option: bool,
) -> AppMenuEntry {
    AppMenuEntry::Item(AppMenuItem {
        title,
        action,
        key,
        shift,
        option,
    })
}

/// The main menu: application (About, Preferences, Hide, Quit), Edit and Window. Its key
/// equivalents are also the combinations the shortcut recorder refuses.
pub struct AppMenuModel;

impl AppMenuModel {
    /// The About menu opens the same Preferences page as the tray entry.
    pub const ABOUT_ACTION: TrayAction = TrayAction::OpenPage(SectionId::About);

    /// The submenus, in order.
    pub const MENU: [AppSubmenu; 3] = [
        AppSubmenu {
            title: None,
            entries: &[
                item(
                    ids::UI_MACOS_MENU_ABOUT,
                    AppMenuAction::About,
                    "",
                    false,
                    false,
                ),
                AppMenuEntry::Separator,
                item(
                    ids::UI_TRAY_PREFERENCES,
                    AppMenuAction::Preferences,
                    ",",
                    false,
                    false,
                ),
                AppMenuEntry::Separator,
                item(
                    ids::UI_MACOS_MENU_HIDE,
                    AppMenuAction::Hide,
                    "h",
                    false,
                    false,
                ),
                item(
                    ids::UI_MACOS_MENU_HIDE_OTHERS,
                    AppMenuAction::HideOthers,
                    "h",
                    false,
                    true,
                ),
                item(
                    ids::UI_MACOS_MENU_SHOW_ALL,
                    AppMenuAction::ShowAll,
                    "",
                    false,
                    false,
                ),
                AppMenuEntry::Separator,
                item(ids::UI_TRAY_QUIT, AppMenuAction::Quit, "q", false, false),
            ],
        },
        AppSubmenu {
            title: Some(ids::UI_MACOS_MENU_EDIT),
            entries: &[
                item(
                    ids::UI_MACOS_MENU_UNDO,
                    AppMenuAction::Undo,
                    "z",
                    false,
                    false,
                ),
                item(
                    ids::UI_MACOS_MENU_REDO,
                    AppMenuAction::Redo,
                    "z",
                    true,
                    false,
                ),
                AppMenuEntry::Separator,
                item(
                    ids::UI_MACOS_MENU_CUT,
                    AppMenuAction::Cut,
                    "x",
                    false,
                    false,
                ),
                item(
                    ids::UI_MACOS_MENU_COPY,
                    AppMenuAction::Copy,
                    "c",
                    false,
                    false,
                ),
                item(
                    ids::UI_MACOS_MENU_PASTE,
                    AppMenuAction::Paste,
                    "v",
                    false,
                    false,
                ),
                item(
                    ids::UI_MACOS_MENU_SELECT_ALL,
                    AppMenuAction::SelectAll,
                    "a",
                    false,
                    false,
                ),
            ],
        },
        AppSubmenu {
            title: Some(ids::UI_MACOS_MENU_WINDOW),
            entries: &[
                item(
                    ids::UI_MACOS_MENU_MINIMIZE,
                    AppMenuAction::Minimize,
                    "m",
                    false,
                    false,
                ),
                item(
                    ids::UI_MACOS_MENU_CLOSE_WINDOW,
                    AppMenuAction::CloseWindow,
                    "w",
                    false,
                    false,
                ),
            ],
        },
    ];

    /// Every item, in menu order.
    pub fn items() -> impl Iterator<Item = AppMenuItem> {
        Self::MENU.iter().flat_map(|menu| {
            menu.entries.iter().filter_map(|entry| match entry {
                AppMenuEntry::Item(item) => Some(*item),
                AppMenuEntry::Separator => None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_i18n::Localizer;

    #[test]
    fn every_menu_title_exists_in_every_shipped_locale() {
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let titles = AppMenuModel::items()
                .map(|item| item.title)
                .chain(AppMenuModel::MENU.iter().filter_map(|menu| menu.title));
            for title in titles {
                assert_ne!(localizer.text(title.as_str()), title.as_str(), "{locale}");
            }
        }
    }

    #[test]
    fn no_two_items_share_a_key_equivalent() {
        let keys: Vec<_> = AppMenuModel::items()
            .filter(|item| !item.key.is_empty())
            .map(|item| (item.key, item.shift, item.option))
            .collect();
        let mut unique = keys.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(keys.len(), unique.len());
    }
}
