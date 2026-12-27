// SPDX-License-Identifier: GPL-3.0-or-later
//! The application's `NSApp` main menu, the fatal-start alert and the language of AppKit's
//! own texts.
//!
//! An agent app has no menu bar of its own, but AppKit routes ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z, ⌘W and
//! ⌘Q through the main menu's key equivalents: without one, the Preferences text fields
//! cannot copy or paste and the window cannot be closed from the keyboard. The items send
//! the standard first-responder actions, so the focused field answers them.
#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::Retained;
    use objc2::runtime::Sel;
    use objc2::{MainThreadMarker, MainThreadOnly, sel};
    use objc2_app_kit::{
        NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSEventModifierFlags,
        NSMenu, NSMenuItem,
    };
    use objc2_foundation::{
        NSArgumentDomain, NSArray, NSMutableDictionary, NSString, NSUserDefaults,
    };
    use tessera_i18n::Localizer;

    use tessera_ui::tray::app_menu::{AppMenuAction, AppMenuEntry, AppMenuModel};

    fn selector(action: AppMenuAction) -> Sel {
        match action {
            AppMenuAction::About => sel!(showAbout:),
            AppMenuAction::Preferences => sel!(showPreferences:),
            AppMenuAction::Hide => sel!(hide:),
            AppMenuAction::HideOthers => sel!(hideOtherApplications:),
            AppMenuAction::ShowAll => sel!(unhideAllApplications:),
            AppMenuAction::Quit => sel!(terminate:),
            AppMenuAction::Undo => sel!(undo:),
            AppMenuAction::Redo => sel!(redo:),
            AppMenuAction::Cut => sel!(cut:),
            AppMenuAction::Copy => sel!(copy:),
            AppMenuAction::Paste => sel!(paste:),
            AppMenuAction::SelectAll => sel!(selectAll:),
            AppMenuAction::Minimize => sel!(performMiniaturize:),
            AppMenuAction::CloseWindow => sel!(performClose:),
        }
    }

    /// Builds the AppKit main menu without installing it on an application.
    pub fn build_main_menu(mtm: MainThreadMarker, localizer: &Localizer) -> Retained<NSMenu> {
        let main = NSMenu::new(mtm);
        for submenu in AppMenuModel::MENU {
            let title = submenu
                .title
                .map_or_else(String::new, |id| localizer.text(id.as_str()));
            let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&title));
            for entry in submenu.entries {
                let AppMenuEntry::Item(spec) = entry else {
                    menu.addItem(&NSMenuItem::separatorItem(mtm));
                    continue;
                };
                // SAFETY: a valid title, a one-argument first-responder selector
                // (`cut:`, `terminate:`, ...) and a key equivalent, as
                // `initWithTitle:action:keyEquivalent:` requires.
                let menu_item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(&localizer.text(spec.title.as_str())),
                        Some(selector(spec.action)),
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
        main
    }

    /// Installs the main menu, titled in `localizer`'s language.
    pub fn install_main_menu(mtm: MainThreadMarker, localizer: &Localizer) {
        NSApplication::sharedApplication(mtm).setMainMenu(Some(&build_main_menu(mtm, localizer)));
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
pub use imp::{build_main_menu, show_fatal_alert, use_language};
