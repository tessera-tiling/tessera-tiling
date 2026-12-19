// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::OsStr;

use super::adw::assert_gtk_main_thread;
use super::{AddFunction, Adw, AdwLibrary};
use gtk4::glib;
use gtk4::prelude::*;

/// libadwaita's `AdwEntryRow` template names a `GSignalGroup` that nothing in libadwaita
/// registers. GTK's builder finds a type that is not registered yet only through the
/// main program's symbols (`g_module_symbol` on `g_signal_group_get_type`); in a process
/// whose GObject arrives through a `dlopen`ed plugin that lookup fails, the template
/// refuses to build and the widget is dead. `init` must register the type itself.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn init_registers_the_signal_group_type_that_adwaita_templates_name() {
    if !crate::test_env::require_profile(
        "init_registers_the_signal_group_type_that_adwaita_templates_name",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    const CHILD: &str = "TESSERA_ADW_SIGNAL_GROUP_CHILD";
    if std::env::var_os(CHILD).is_none() {
        crate::test_child::run_in_child(
            "platform::loader::tests::init_registers_the_signal_group_type_that_adwaita_templates_name",
            &[(CHILD, OsStr::new("1"))],
        );
        return;
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = Adw::open(
            crate::platform::DEFAULT_LIBRARY,
            &crate::test_support::suite_trust(),
        )
        .ok() else {
            crate::test_env::unrun(
                "GSignalGroup registration",
                "libadwaita",
                "libadwaita is unavailable",
            );
            return;
        };
        assert!(
            glib::Type::from_name("GSignalGroup").is_none(),
            "isolated process must start without GSignalGroup registered"
        );
        adw.init().expect("libadwaita initializes");
        assert!(
            glib::Type::from_name("GSignalGroup").is_some(),
            "GSignalGroup is not registered after init: AdwEntryRow's template cannot build"
        );
        let row_type = adw
            .type_from_getter("adw_entry_row_get_type")
            .expect("AdwEntryRow type is available");
        let row = glib::Object::with_type(row_type)
            .downcast::<gtk4::Editable>()
            .expect("AdwEntryRow implements GtkEditable");
        row.set_text("consumer-visible text");
        assert_eq!(row.text(), "consumer-visible text");
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn add_rejects_non_adw_parent_before_calling_libadwaita() {
    if !crate::test_env::require_profile(
        "add_rejects_non_adw_parent_before_calling_libadwaita",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = Adw::open(
            crate::platform::DEFAULT_LIBRARY,
            &crate::test_support::suite_trust(),
        )
        .ok() else {
            crate::test_env::unrun(
                "Adw::add parent-type check",
                "libadwaita",
                "libadwaita is unavailable",
            );
            return;
        };
        adw.init().expect("libadwaita initializes");
        let parent = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let child = gtk4::Label::new(None);

        for function in [
            AddFunction::PreferencesPageAdd,
            AddFunction::PreferencesGroupAdd,
            AddFunction::ActionRowAddSuffix,
            AddFunction::ActionRowAddPrefix,
            AddFunction::EntryRowAddSuffix,
        ] {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                adw.add(function, &parent, &child);
            }));
            let panic = result.expect_err("non-Adw parent must be rejected");
            let message = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("");
            assert!(
                message.contains("Adw::add requires parent to be a"),
                "wrong rejection: {message}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_page_add_rejects_non_adw_group_child() {
    if !crate::test_env::require_profile(
        "preferences_page_add_rejects_non_adw_group_child",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = Adw::open(
            crate::platform::DEFAULT_LIBRARY,
            &crate::test_support::suite_trust(),
        )
        .ok() else {
            crate::test_env::unrun(
                "Adw::add child-type check",
                "libadwaita",
                "libadwaita is unavailable",
            );
            return;
        };
        adw.init().expect("libadwaita initializes");
        let page_type = adw
            .type_from_getter(AddFunction::PreferencesPageAdd.names().0)
            .expect("contract type getter exists");
        let page = glib::Object::with_type(page_type)
            .downcast::<gtk4::Widget>()
            .expect("AdwPreferencesPage is a GTK widget");
        let child = gtk4::Label::new(None);

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            adw.add(AddFunction::PreferencesPageAdd, &page, &child);
        }));
        let panic = result.expect_err("non-Adw group child must be rejected");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            message.contains("Adw::add requires child to be a"),
            "wrong rejection: {message}"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn add_rejects_calls_off_gtk_initialization_thread() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let result = std::thread::spawn(assert_gtk_main_thread).join();

        let panic = result.expect_err("non-main GTK thread must be rejected");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            message.contains("Adw::add requires GTK's initialization thread"),
            "wrong thread rejection: {message}"
        );
    });
}
