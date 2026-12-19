// SPDX-License-Identifier: GPL-3.0-or-later
//! The application's `NSApp` main menu, the fatal-start alert and the language of AppKit's
//! own texts.
//!
//! An agent app has no menu bar of its own, but AppKit routes ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z, ⌘W and
//! ⌘Q through the main menu's key equivalents: without one, the Preferences text fields
//! cannot copy or paste and the window cannot be closed from the keyboard. The items send
//! the standard first-responder actions, so the focused field answers them.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

/// One main-menu item: its catalog title, the first-responder action it sends and its
/// ⌘ key equivalent (with ⇧ when `shift`, ⌥ when `option`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuItemSpec {
    pub title_id: &'static str,
    pub action: &'static str,
    pub key: &'static str,
    pub shift: bool,
    pub option: bool,
}

/// One entry of a submenu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuEntry {
    Item(MenuItemSpec),
    Separator,
}

/// A main-menu submenu; the application menu has no title of its own (AppKit shows the
/// application name).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SubmenuSpec {
    pub title_id: Option<&'static str>,
    pub entries: &'static [MenuEntry],
}

const fn item(
    title_id: &'static str,
    action: &'static str,
    key: &'static str,
    shift: bool,
    option: bool,
) -> MenuEntry {
    MenuEntry::Item(MenuItemSpec {
        title_id,
        action,
        key,
        shift,
        option,
    })
}

/// The main menu: application (About, Preferences, Hide, Quit), Edit and Window (Minimize,
/// Close). Its key equivalents are also the combinations the shortcut recorder refuses.
pub const MAIN_MENU: [SubmenuSpec; 3] = [
    SubmenuSpec {
        title_id: None,
        entries: &[
            item("ui-macos-menu-about", "showAbout:", "", false, false),
            MenuEntry::Separator,
            item("ui-tray-preferences", "showPreferences:", ",", false, false),
            MenuEntry::Separator,
            item("ui-macos-menu-hide", "hide:", "h", false, false),
            item(
                "ui-macos-menu-hide-others",
                "hideOtherApplications:",
                "h",
                false,
                true,
            ),
            item(
                "ui-macos-menu-show-all",
                "unhideAllApplications:",
                "",
                false,
                false,
            ),
            MenuEntry::Separator,
            item("ui-tray-quit", "terminate:", "q", false, false),
        ],
    },
    SubmenuSpec {
        title_id: Some("ui-macos-menu-edit"),
        entries: &[
            item("ui-macos-menu-undo", "undo:", "z", false, false),
            item("ui-macos-menu-redo", "redo:", "z", true, false),
            MenuEntry::Separator,
            item("ui-macos-menu-cut", "cut:", "x", false, false),
            item("ui-macos-menu-copy", "copy:", "c", false, false),
            item("ui-macos-menu-paste", "paste:", "v", false, false),
            item("ui-macos-menu-select-all", "selectAll:", "a", false, false),
        ],
    },
    SubmenuSpec {
        title_id: Some("ui-macos-menu-window"),
        entries: &[
            item(
                "ui-macos-menu-minimize",
                "performMiniaturize:",
                "m",
                false,
                false,
            ),
            item(
                "ui-macos-menu-close-window",
                "performClose:",
                "w",
                false,
                false,
            ),
        ],
    },
];

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CString;

    use objc2::runtime::Sel;
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSEventModifierFlags,
        NSMenu, NSMenuItem,
    };
    use objc2_foundation::{
        NSArgumentDomain, NSArray, NSMutableDictionary, NSString, NSUserDefaults,
    };
    use tessera_i18n::Localizer;

    use super::{MAIN_MENU, MenuEntry};

    /// Installs the main menu, titled in `localizer`'s language.
    pub fn install_main_menu(mtm: MainThreadMarker, localizer: &Localizer) {
        let main = NSMenu::new(mtm);
        for submenu in MAIN_MENU {
            let title = submenu
                .title_id
                .map_or_else(String::new, |id| localizer.text(id));
            let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&title));
            for entry in submenu.entries {
                let MenuEntry::Item(spec) = entry else {
                    menu.addItem(&NSMenuItem::separatorItem(mtm));
                    continue;
                };
                let action = CString::new(spec.action).expect("static selector names hold no NUL");
                // SAFETY: a valid title, a one-argument first-responder selector
                // (`cut:`, `terminate:`, ...) and a key equivalent, as
                // `initWithTitle:action:keyEquivalent:` requires.
                let menu_item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(&localizer.text(spec.title_id)),
                        Some(Sel::register(&action)),
                        &NSString::from_str(spec.key),
                    )
                };
                let mut mask = NSEventModifierFlags::Command;
                mask.set(NSEventModifierFlags::Shift, spec.shift);
                mask.set(NSEventModifierFlags::Option, spec.option);
                menu_item.setKeyEquivalentModifierMask(mask);
                menu.addItem(&menu_item);
            }
            let holder = NSMenuItem::new(mtm);
            holder.setSubmenu(Some(&menu));
            main.addItem(&holder);
        }
        NSApplication::sharedApplication(mtm).setMainMenu(Some(&main));
    }

    /// Shows the modal alert of a start that failed. Needs the main thread.
    pub fn show_fatal_alert(title: &str, message: &str) -> Result<(), tessera_ui::FatalAlertError> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Err(tessera_ui::FatalAlertError::MainThreadUnavailable);
        };
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        if app.delegate().is_none() {
            app.finishLaunching();
        }
        crate::runloop::activate();
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(NSAlertStyle::Critical);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.runModal();
        Ok(())
    }

    /// Makes AppKit's own texts (the Undo/Redo titles `NSUndoManager` gives the menu, Close
    /// All, AutoFill, the alert buttons) use `apple_language` rather than the system's first
    /// language, for this process only: the volatile argument domain, as
    /// `-AppleLanguages (<id>)` on the command line would, so nothing reaches the defaults on
    /// disk. Takes effect only before the first `NSApplication` use, which fixes the
    /// languages AppKit reads, and only in a bundle whose `CFBundleLocalizations` lists it.
    pub fn use_language(apple_language: &str) {
        let defaults = NSUserDefaults::standardUserDefaults();
        // SAFETY: Foundation's process-lifetime domain name constant.
        let domain = unsafe { NSArgumentDomain };
        // The domain is replaced whole: keep the arguments the command line put there.
        let arguments =
            NSMutableDictionary::dictionaryWithDictionary(&defaults.volatileDomainForName(domain));
        let languages = NSArray::from_retained_slice(&[NSString::from_str(apple_language)]);
        arguments.insert(&*NSString::from_str("AppleLanguages"), &languages);
        // SAFETY: string keys and property-list values (an `NSArray` of `NSString`), as a
        // defaults domain requires.
        unsafe { defaults.setVolatileDomain_forName(&arguments, domain) };
    }
}

#[cfg(target_os = "macos")]
pub(crate) use imp::install_main_menu;
#[cfg(target_os = "macos")]
pub use imp::{show_fatal_alert, use_language};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_menu_title_comes_from_the_catalog_in_every_locale() {
        let ids = MAIN_MENU.iter().flat_map(|submenu| {
            submenu
                .title_id
                .into_iter()
                .chain(submenu.entries.iter().filter_map(|entry| match entry {
                    MenuEntry::Item(spec) => Some(spec.title_id),
                    MenuEntry::Separator => None,
                }))
        });
        for id in ids {
            for locale in tessera_i18n::shipped_locales() {
                let localizer = tessera_i18n::Localizer::with_locale(locale);
                assert_ne!(localizer.text(id), id, "{locale}");
            }
        }
    }
}
