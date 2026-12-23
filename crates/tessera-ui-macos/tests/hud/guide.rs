// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect the document view, including cells scrolled out of sight.
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSButton, NSColor, NSEvent, NSEventModifierFlags as Flags, NSEventType, NSPanel, NSScrollView,
    NSTextField, NSWindow, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSString};
use tessera_ui::HudHost;
use tessera_ui_macos::AppKitRuntimeAdapter;
use tessera_ui_test_support::conformance::guide::{Value, fixture, json, strong, verify};

fn rgb(c: &NSColor) -> [u8; 3] {
    [c.redComponent(), c.greenComponent(), c.blueComponent()].map(|v| (v * 255.).round() as u8)
}

fn window(app: &NSApplication) -> Retained<NSWindow> {
    crate::common::spin();
    app.windows()
        .iter()
        .find(|w| w.isVisible() && w.downcast_ref::<NSPanel>().is_some())
        .unwrap()
}

fn observe(w: &NSWindow) -> (Value, Retained<NSButton>) {
    let scroll = w.contentView().unwrap().downcast::<NSScrollView>().unwrap();
    let doc = scroll.documentView().unwrap();
    let size = doc.frame().size;
    let mut button = None;
    let mut cells = Vec::new();
    for v in doc.subviews().iter() {
        let f = v.frame();
        let mut cell = json!({"x":f.origin.x as i32,"y":(size.height-f.origin.y-f.size.height) as i32,
            "width":f.size.width as i32,"height":f.size.height as i32,
            "name":v.accessibilityLabel().map(|s|s.to_string()),"edit":v.downcast_ref::<NSButton>().is_some()});
        if let Some(field) = v.downcast_ref::<NSTextField>() {
            cell["text"] = json!(field.stringValue().to_string());
            cell["size"] = json!(field.font().unwrap().pointSize() as i32);
            cell["ink"] = json!(rgb(&field.textColor().unwrap()));
            let layer = field.layer();
            cell["radius"] = json!(layer.as_ref().map_or(0, |l| l.cornerRadius() as i32));
            cell["fill"] = json!(
                layer
                    .as_ref()
                    .and_then(|l| l.backgroundColor())
                    .and_then(|c| NSColor::colorWithCGColor(&c))
                    .map(|c| rgb(&c))
            );
            cell["line"] = json!(layer.filter(|l| l.borderWidth() > 0.).map(|l| (
                l.borderWidth() as i32,
                rgb(&NSColor::colorWithCGColor(&l.borderColor().unwrap()).unwrap())
            )));
        } else {
            let b = v.downcast::<NSButton>().unwrap();
            cell["text"] = json!(b.title().to_string());
            cell["size"] = json!(b.font().unwrap().pointSize() as i32);
            button = Some(b);
        }
        cells.push(cell);
    }
    let role = w.accessibilityRole().unwrap().to_string();
    (
        json!({"role":role,"title":w.title().to_string(),
        "width":size.width as i32,"height":size.height as i32,"cells":cells}),
        button.unwrap(),
    )
}

fn modifiers(w: &NSWindow, flags: Flags) {
    let empty = NSString::from_str("");
    let event=NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::FlagsChanged,NSPoint::new(0.,0.),flags,0.,w.windowNumber(),None,&empty,&empty,false,0).unwrap();
    w.flagsChanged(&event);
}

pub fn run() {
    // The panel takes keys and shows on the desktop, so a gate never opens it on its own.
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        tessera_backend_test_support::live_session::skip(
            "shortcuts_panel",
            "opens a window on the desktop of the logged-in person: TESSERA_DISPOSABLE_DESKTOP=1",
        );
        return;
    }
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
    // SAFETY: immutable AppKit appearance names.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    for (mode, name) in [("light", light), ("dark", dark), ("contrast", dark)] {
        if (mode == "contrast") != high {
            continue;
        }
        app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        let runtime = AppKitRuntimeAdapter::new();
        let mut guide = runtime.create_panel().unwrap();
        let mut panel = fixture();
        guide.show(&panel);
        let w = window(&app);
        let (idle, _) = observe(&w);
        let k = panel.bands[0].chord;
        let mut flags = Flags::empty();
        flags.set(Flags::Control, k.ctrl);
        flags.set(Flags::Shift, k.shift);
        flags.set(Flags::Command, k.meta);
        flags.set(Flags::Option, k.alt);
        modifiers(&w, flags);
        let held = guide.event().unwrap();
        panel.held = k;
        guide.show(&panel);
        let (lit, _) = observe(&w);
        modifiers(&w, Flags::empty());
        let released = guide.event().unwrap();
        panel.held = Default::default();
        guide.show(&panel);
        let (plain, button) = observe(&w);
        // SAFETY: the panel retains the button and its target is still alive.
        unsafe { button.performClick(None) };
        let change = guide.event().unwrap();
        guide.close();
        let mut second = runtime.create_panel().unwrap();
        second.show(&panel);
        let other = window(&app);
        // SAFETY: the guide subclass implements cancelOperation: with a nullable sender.
        unsafe {
            let _: () =
                objc2::msg_send![&*other,cancelOperation:None::<&objc2::runtime::AnyObject>];
        }
        let closed = second.event().unwrap();
        second.close();
        verify(
            "macos",
            mode,
            high.then(strong),
            [idle, lit, plain],
            [held, released, change, closed],
        );
    }
}
