// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::run_case;
use crate::common::spin;
use std::cell::Cell;
use std::rc::Rc;

use objc2::rc::{Retained, autoreleasepool};
#[allow(unused_imports)]
use objc2::{MainThreadMarker, Message, msg_send};
#[allow(unused_imports)]
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSPopUpButton,
    NSTextField, NSView, NSWindow,
};
#[allow(unused_imports)]
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
#[allow(unused_imports)]
use tessera_ui::view_model::notification_style_message_id_on;
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
use tessera_ui_macos::AppKitRuntimeAdapter;

/// The overlay channel, so the Application page has its collapsible rows, and `rules`
/// floating rules ahead of them.
fn model(rules: usize) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.floating.applications = (0..rules)
        .map(|rule| tessera_settings::FloatingBundle {
            bundle_id: format!("com.example.rule{rule}"),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
        .collect();
    model
}


/// The preferences window open on `section`, invisible.
fn present(
    adapter: &AppKitRuntimeAdapter,
    mtm: MainThreadMarker,
    section: SectionId,
) -> Retained<NSWindow> {
    crate::common::present_invisibly(adapter, mtm, section)
}

fn shown(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    crate::common::shown_windows(mtm)
}

fn titled(view: &NSView, title: &str) -> Option<Retained<NSButton>> {
    crate::common::titled(view, title)
}

/// The rule editor on screen, by its title.
fn editor(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
    let title = Localizer::with_locale("en").text("ui-rules-dialog-new");
    shown(mtm)
        .into_iter()
        .find(|window| window.title().to_string() == title)
}

#[allow(dead_code)]
/// The first text box of the editor: the window the rule names.
fn editor_field(editor: &NSWindow) -> Retained<NSTextField> {
    let content = editor.contentView().expect("the editor has content");
    crate::common::find_any(&content, &|view| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| field.isEditable())
    })
    .and_then(|view| view.downcast::<NSTextField>().ok())
    .expect("the editor names the window in a field")
}
