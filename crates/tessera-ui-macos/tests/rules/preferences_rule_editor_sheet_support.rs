// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::common::{other_key_window, spin_pooled};
use objc2::MainThreadMarker;
use objc2_foundation::NSRect;
use crate::common::run_case;

use std::rc::Rc;

use crate::sheet_windows::*;
use objc2::rc::{Retained, autoreleasepool};
#[allow(unused_imports)]
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBox, NSBoxType, NSButton,
    NSCellImagePosition, NSSwitch, NSTextField, NSView, NSWindow,
};
use tessera_i18n::Localizer;
use tessera_ui::PreferencesHost;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
#[allow(unused_imports)]
use tessera_ui::toolkit::component::{TextArg, TextRef};
use tessera_ui_macos::AppKitRuntimeAdapter;

/// A button of `view` whose accessibility label is `label`.
fn labelled(view: &NSView, label: &str) -> Option<Retained<NSButton>> {
    find(view, &|view| {
        view.downcast_ref::<NSButton>().is_some_and(|button| {
            button
                .accessibilityLabel()
                .is_some_and(|named| named.to_string() == label)
        })
    })
    .and_then(|view| view.downcast::<NSButton>().ok())
}

/// The rules of the model the tests open on.
fn rules_model() -> PreferencesModel {
    let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
    model.floating.applications = vec![tessera_settings::FloatingBundle {
        bundle_id: "com.example.rule".to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    model
}

/// The editor sheet of the first rule of the Rules page, open and invisible.
fn open_editor(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) -> Retained<NSWindow> {
    let localizer = Localizer::with_locale("en");
    let window = present(adapter, mtm, SectionId::Rules);
    let edit = localizer.text_with_pairs(
        "ui-rules-edit-for",
        &[("app", "com.example.rule".to_owned())],
    );
    let content = window.contentView().expect("the window has content");
    let button =
        labelled(&content, &edit).unwrap_or_else(|| panic!("the rule row offers no \"{edit}\""));
    // SAFETY: a button of the page, on the main thread; its action is the page's own.
    autoreleasepool(|_| unsafe { button.performClick(None) });
    spin_pooled();
    let title = localizer.text("ui-rules-edit");
    let sheet = shown(mtm)
        .into_iter()
        .find(|shown| shown.title().to_string() == title)
        .unwrap_or_else(|| panic!("the editor \"{title}\" is not on screen"));
    sheet.setAlphaValue(0.0);
    sheet.setIgnoresMouseEvents(true);
    sheet
}

/// The frame of `view` in the window it is in.
#[allow(dead_code)]
fn in_window(view: &NSView) -> NSRect {
    view.convertRect_toView(view.alignmentRectForFrame(view.bounds()), None)
}

/// Every `NSBox` under `view`.
#[allow(dead_code)]
fn collect_boxes(view: &NSView, found: &mut Vec<Retained<NSBox>>) {
    for child in view.subviews().iter() {
        if let Ok(surface) = child.clone().downcast::<NSBox>() {
            found.push(surface);
        }
        collect_boxes(&child, found);
    }
}

/// A label of `view` showing `text`.
#[allow(dead_code)]
fn label_of(view: &NSView, text: &str) -> Option<Retained<NSTextField>> {
    find(view, &|view| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| !field.isEditable() && field.stringValue().to_string() == text)
    })
    .and_then(|view| view.downcast::<NSTextField>().ok())
}

#[allow(dead_code)]
fn adapter() -> AppKitRuntimeAdapter {
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    adapter.configure_preferences(
        rules_model(),
        Rc::new(rules_model),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    adapter
}

/// The accessibility label of the control that holds the keyboard in `window`, read from the
/// native first responder (never from a state of the library).
#[allow(dead_code)]
fn focused_label(window: &NSWindow) -> String {
    let responder = window.firstResponder().expect("the window holds a focus");
    responder
        .downcast_ref::<NSView>()
        .and_then(|view| view.accessibilityLabel())
        .map(|label| label.to_string())
        .unwrap_or_default()
}

/// Removes the first rule of the Rules page with the model `model` and presses the Undo of
/// its toast; answers the Preferences window.
#[allow(dead_code)]
fn remove_then_undo(mtm: MainThreadMarker, model: fn() -> PreferencesModel) -> Retained<NSWindow> {
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    adapter.configure_preferences(
        model(),
        Rc::new(model),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    let localizer = Localizer::with_locale("en");
    let window = present(&adapter, mtm, SectionId::Rules);
    let content = window.contentView().expect("content");
    let remove = localizer.text_with_pairs(
        "ui-rules-remove-for",
        &[("app", "com.example.rule".to_owned())],
    );
    let button = labelled(&content, &remove)
        .unwrap_or_else(|| panic!("the rule row offers no \"{remove}\""));
    // SAFETY: a button of the page, on the main thread; its action is the page's own.
    autoreleasepool(|_| {
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        unsafe { button.performClick(None) }
    });
    spin_pooled();
    let undo = titled(&content, &localizer.text("ui-rules-undo"))
        .expect("the removal's toast offers Undo");
    // SAFETY: the Undo button of the toast, on the main thread; its action is the page's own.
    autoreleasepool(|_| unsafe { undo.performClick(None) });
    spin_pooled();
    window
}
