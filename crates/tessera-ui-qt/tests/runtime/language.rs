// SPDX-License-Identifier: GPL-3.0-or-later
//! A runtime language switch of the binary reaches the Qt plugin through the function the plugin
//! exports (`tessera_ui_plugin_set_language`, exported by `tessera-ui-plugin-qt`), which calls
//! `tessera_ui::plugin::set_language` in the plugin's own copy of `tessera-ui`: the binary's own
//! switch never runs its listeners. That call must change the language the preferences window
//! speaks, and ignore what it cannot read.

use super::reload::with_runtime;
use crate::support;
use tessera_ui::plugin::set_language;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::{ActionBus, SectionId};
use tessera_ui_qt::platform::bridge;

/// What the binary's loader does after a switch: hands the plugin the tag.
fn tell_plugin(tag: &str) {
    // SAFETY: the pointer and length are those of a live `&str`.
    #[allow(unsafe_code)]
    unsafe {
        set_language(tag.as_ptr(), tag.len());
    }
    support::settle();
}

/// The language the open preferences window speaks, after opening it if need be.
fn spoken() -> &'static str {
    with_runtime(|runtime| runtime.activate_action(&preferences_page_action(SectionId::About)));
    support::settle();
    bridge::app()
        .expect("the page action built a window")
        .localizer()
        .locale()
}

crate::support::qt_tests! {
    fn the_exported_language_function_changes_the_language_the_window_speaks() {
        assert_eq!(spoken(), "en", "the runtime opened in English");

        tell_plugin("pt-BR");
        assert_eq!(spoken(), "pt-BR", "the plugin ignored the switch");

        tell_plugin("en");
        assert_eq!(spoken(), "en", "the plugin did not follow the switch back");
    }

    fn the_exported_language_function_ignores_a_null_tag_and_text_that_is_not_utf8() {
        tell_plugin("pt-BR");
        assert_eq!(spoken(), "pt-BR");

        // SAFETY: a null pointer is allowed, and the second call names one readable byte.
        #[allow(unsafe_code)]
        unsafe {
            set_language(std::ptr::null(), 5);
            set_language([0xff_u8].as_ptr(), 1);
        }
        support::settle();
        assert_eq!(spoken(), "pt-BR", "an unreadable tag changed the language");

        tell_plugin("en");
        assert_eq!(spoken(), "en");
    }
}
