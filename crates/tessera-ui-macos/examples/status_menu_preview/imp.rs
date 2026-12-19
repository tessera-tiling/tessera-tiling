// SPDX-License-Identifier: GPL-3.0-or-later
//! Photographs the real status menu: the menu the core builds for the tray, as AppKit draws it
//! open. It decides no row, text or order; it publishes the model the tests use, opens the menu
//! with the keyboard a user would (so the open submenus are the real ones) and captures the
//! screen region the menu windows occupy. With `TESSERA_PREVIEW_REAL=1` it also writes
//! `status-item-<theme>.png`, the real item at rest in the menu bar.
//!
//! `TESSERA_PREVIEW_OUT=<dir>` writes `status-menu-<theme>.png` (the menu),
//! `status-menu-layouts-<theme>.png` (its layouts submenu open) and
//! `status-menu-help-<theme>.png` (its help submenu open). Both themes are written, or only
//! `TESSERA_PREVIEW_APPEARANCE=light|dark`; `TESSERA_LANG` picks the language (default pt-BR).
//! It captures with `screencapture`, so it needs a logged-in session and the Screen Recording
//! permission of the terminal that runs it; the menu opens over a plain backdrop window.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEvent,
    NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSMenu, NSScreen, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::NativeTrayBackend;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayLayoutPlace, TrayMenuModel, TrayShortcut};
use tessera_ui_platform_macos::tray::NativeStatusBarBackend;
use tessera_ui_test_support::macos::status_item;

/// What the live status item of a backend shows.
trait StatusProbe {
    fn attached_menu(&self) -> Option<Retained<objc2_app_kit::NSMenu>>;
    fn button_screen_frame(&self) -> Option<NSRect>;
    fn item_visible(&self) -> bool;
    fn click_button(&self) -> bool;
}

impl StatusProbe for NativeStatusBarBackend {
    fn attached_menu(&self) -> Option<Retained<objc2_app_kit::NSMenu>> {
        status_item::attached_menu(&*self.status_item()?)
    }
    fn button_screen_frame(&self) -> Option<NSRect> {
        status_item::button_screen_frame(&*self.status_item()?)
    }
    fn item_visible(&self) -> bool {
        self.status_item()
            .is_some_and(|item| status_item::item_visible(&item))
    }
    fn click_button(&self) -> bool {
        self.status_item()
            .is_some_and(|item| status_item::click_button(&item))
    }
}

/// Virtual key codes of the arrow keys that walk an open menu.
const LEFT: u16 = 123;
const RIGHT: u16 = 124;
const DOWN: u16 = 125;

/// Runs `step` once, `delay` after now, in the common modes so it also fires while a menu tracks.
fn after(delay: Duration, step: impl Fn() + 'static) {
    let block = RcBlock::new(move |_: NonNull<NSTimer>| step());
    // SAFETY: the block matches `Fn(NSTimer*)`; common modes keep it firing while a menu tracks.
    unsafe {
        let timer =
            NSTimer::timerWithTimeInterval_repeats_block(delay.as_secs_f64(), false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

fn fail(message: &str) -> ! {
    eprintln!("status_menu_preview: {message}");
    std::process::exit(1);
}

/// Posts `code` as a key press to the application, which the menu being tracked reads.
fn press(app: &NSApplication, code: u16) {
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind,
            NSPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            &NSString::from_str(""),
            &NSString::from_str(""),
            false,
            code,
        )
        .unwrap_or_else(|| fail("AppKit built no key event"));
        app.postEvent_atStart(&event, false);
    }
}

/// `TESSERA_PREVIEW_REAL=1` opens the menu by clicking the real status item, not a pop-up.
fn real() -> bool {
    std::env::var_os("TESSERA_PREVIEW_REAL").is_some()
}

/// Writes the screen region the open menu windows cover, with room for their shadow.
fn shoot(mtm: MainThreadMarker, path: &Path, button: Option<NSRect>) {
    const SHADOW: f64 = 16.0;
    let app = NSApplication::sharedApplication(mtm);
    let primary = NSScreen::screens(mtm)
        .firstObject()
        .unwrap_or_else(|| fail("no screen"));
    let (mut left, mut bottom, mut right, mut top) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for window in app.windows().iter() {
        if window
            .class()
            .name()
            .to_string_lossy()
            .contains("PopupMenu")
        {
            let frame = window.frame();
            left = left.min(frame.origin.x);
            bottom = bottom.min(frame.origin.y);
            right = right.max(frame.origin.x + frame.size.width);
            top = top.max(frame.origin.y + frame.size.height);
        }
    }
    if let Some(item) = button {
        // Keep the menu bar strip and the item itself in the picture.
        left = left.min(item.origin.x);
        right = right.max(item.origin.x + item.size.width);
        top = primary.frame().size.height;
    }
    if left > right {
        fail("no menu window is open to capture");
    }
    // `screencapture -R` counts from the top left of the primary display; AppKit from the bottom.
    let region = format!(
        "{},{},{},{}",
        (left - SHADOW).floor(),
        (primary.frame().size.height - top - SHADOW).floor(),
        (right - left + 2.0 * SHADOW).ceil(),
        (top - bottom + 2.0 * SHADOW).ceil(),
    );
    if let Some(item) = button {
        eprintln!("status item frame (pt, bottom-left origin): {item:?}; region: {region}");
    }
    grab(path, &region);
}

/// Writes the menu bar strip around the status item, with room for its neighbours.
fn shoot_item(mtm: MainThreadMarker, path: &Path, item: NSRect) {
    const SIDE: f64 = 48.0;
    let primary = NSScreen::screens(mtm)
        .firstObject()
        .unwrap_or_else(|| fail("no screen"));
    let bar = primary.frame().size.height - item.origin.y + 4.0;
    grab(
        path,
        &format!(
            "{},0,{},{}",
            (item.origin.x - SIDE).floor(),
            (item.size.width + 2.0 * SIDE).ceil(),
            bar.ceil()
        ),
    );
}

fn grab(path: &Path, region: &str) {
    let status = std::process::Command::new("screencapture")
        .args(["-x", "-R", region])
        .arg(path)
        .status()
        .unwrap_or_else(|error| fail(&format!("screencapture did not run: {error}")));
    if !status.success() || !path.exists() {
        fail(&format!("screencapture wrote no {}", path.display()));
    }
}

/// The tray state to photograph: `TESSERA_PREVIEW_STATE` is `normal` (default), `off` (the user
/// turned organizing off), `pending` (the Accessibility grant is missing) or `no-tray` (the
/// item is taken off the bar).
fn state() -> String {
    std::env::var("TESSERA_PREVIEW_STATE").unwrap_or_else(|_| "normal".to_owned())
}

/// The model the status menu test builds: every row shows, in `state`.
fn model(state: &str) -> TrayMenuModel {
    let model = TrayMenuModel::new(
        state != "off",
        LayoutId::Tall,
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ],
    )
    .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt><Shift>t"))
    .with_layout_place(Some(TrayLayoutPlace::Monitor(
        "Principal (DP-2)".to_owned(),
    )));
    model.with_permission_missing(state == "pending")
}

/// Opens `menu` and takes the photographs of `state` while it tracks, then closes it. Only the
/// normal state opens the submenus: the others are the menu alone.
fn photograph(
    mtm: MainThreadMarker,
    backend: &NativeStatusBarBackend,
    menu: &Rc<Retained<NSMenu>>,
    out: &Path,
    theme: &str,
    state: &str,
) {
    let app = NSApplication::sharedApplication(mtm);
    let ms = Duration::from_millis;
    let taken = Rc::new(Cell::new(0));
    let all = state == "normal";
    let tag = if all {
        String::new()
    } else {
        format!("-{state}")
    };
    let item = real().then(|| backend.button_screen_frame()).flatten();
    // The resting item, before the click highlights it and before the timers below start.
    if let Some(item) = item {
        shoot_item(
            mtm,
            &out.join(format!("status-item{tag}-{theme}.png")),
            item,
        );
    }
    let shot = |name: &str| {
        let path = out.join(format!("{name}{tag}-{theme}.png"));
        let taken = Rc::clone(&taken);
        move || {
            shoot(mtm, &path, item);
            taken.set(taken.get() + 1);
        }
    };
    let keys = |codes: &'static [u16]| {
        let app = Rc::new(app.clone());
        move || codes.iter().for_each(|&code| press(&app, code))
    };
    // The state line is disabled, so the first Down lands on "Arrange windows" and the second
    // on the layouts row; Right opens its submenu.
    after(ms(600), shot("status-menu"));
    if all {
        after(ms(700), keys(&[DOWN]));
        after(ms(780), shot("status-menu-first-row"));
        after(ms(850), keys(&[DOWN]));
        after(ms(1000), keys(&[RIGHT]));
        after(ms(1600), shot("status-menu-layouts"));
        // Back out of the submenu, down past "Reorganize windows now" and Preferences onto Help
        // (this model offers no session/profile rows between them).
        after(ms(1800), keys(&[LEFT, DOWN, DOWN, DOWN]));
        after(ms(2000), keys(&[RIGHT]));
        after(ms(2600), shot("status-menu-help"));
    }
    let menu_to_close = Rc::clone(menu);
    after(ms(if all { 2800 } else { 1000 }), move || {
        menu_to_close.cancelTracking()
    });
    if real() {
        if item.is_none() || !backend.click_button() {
            fail("the status item has no button to click");
        }
    } else {
        menu.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::new(60.0, 700.0), None);
    }
    let expected = if all { 4 } else { 1 };
    if taken.get() != expected {
        fail(&format!(
            "the {theme} menu closed after {} of {expected} captures",
            taken.get()
        ));
    }
}

/// The state with no tray area, as a pair in one run: the menu bar band with the item shown, then
/// the same band after the item left it. The only change in the pair is the icon.
fn photograph_no_tray(
    mtm: MainThreadMarker,
    backend: &NativeStatusBarBackend,
    out: &Path,
    theme: &str,
) {
    if !real() {
        fail("no-tray needs TESSERA_PREVIEW_REAL=1: the menu bar must place the item first");
    }
    if !backend.item_visible() {
        fail("the status item is not visible before the no-tray state");
    }
    let item = backend
        .button_screen_frame()
        .unwrap_or_else(|| fail("the status item has no frame"));
    shoot_item(
        mtm,
        &out.join(format!("status-item-before-{theme}.png")),
        item,
    );
    backend
        .remove()
        .unwrap_or_else(|error| fail(&format!("remove: {error:?}")));
    let until = objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(1.0);
    NSRunLoop::currentRunLoop().runUntilDate(&until);
    if backend.item_visible() {
        fail("the status item is still visible in the no-tray state");
    }
    shoot_item(
        mtm,
        &out.join(format!("status-item-no-tray-{theme}.png")),
        item,
    );
}

/// Every theme to export: `TESSERA_PREVIEW_APPEARANCE` pins one, unset both.
fn themes() -> Vec<(&'static str, bool)> {
    match std::env::var("TESSERA_PREVIEW_APPEARANCE").as_deref() {
        Ok("light") => vec![("light", false)],
        Ok("dark") => vec![("dark", true)],
        _ => vec![("light", false), ("dark", true)],
    }
}

fn run(mtm: MainThreadMarker, out: &Path) {
    let app = NSApplication::sharedApplication(mtm);
    let localizer = Localizer::with_locale(
        &std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".to_owned()),
    );
    let screen = NSScreen::mainScreen(mtm).unwrap_or_else(|| fail("no screen"));
    // SAFETY: a plain borderless window on the main thread; it is kept until the process exits.
    let backdrop = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            screen.frame(),
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    backdrop.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
    // Above ordinary windows, so another app's window never shows through the shot.
    backdrop.setLevel(NSFloatingWindowLevel);
    backdrop.orderFrontRegardless();
    // The posted arrow keys reach the menu only while this app is the active one.
    app.activate();
    let backend = NativeStatusBarBackend::new(DrawnValues::DEFAULT);
    backend.set_action_sink(Arc::new(|_| {}));
    let state = state();
    let model = model(&state);
    for (theme, dark) in themes() {
        // SAFETY: AppKit name constants, never mutated.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        backend
            .publish(model.icon(), &tray_menu(&model), &localizer)
            .unwrap_or_else(|error| fail(&format!("publish: {error:?}")));
        if real() {
            // Let the menu bar place the item before its frame is read.
            let until = objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(2.0);
            NSRunLoop::currentRunLoop().runUntilDate(&until);
        }
        if state == "no-tray" {
            photograph_no_tray(mtm, &backend, out, theme);
            continue;
        }
        let menu = backend
            .attached_menu()
            .unwrap_or_else(|| fail("the backend attached no menu"));
        // A status-item menu follows the menu bar look unless it is pinned itself.
        menu.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        photograph(mtm, &backend, &Rc::new(menu), out, theme, &state);
    }
    backend
        .remove()
        .unwrap_or_else(|error| fail(&format!("remove: {error:?}")));
}

pub fn main() {
    let out = PathBuf::from(
        std::env::var_os("TESSERA_PREVIEW_OUT")
            .unwrap_or_else(|| fail("set TESSERA_PREVIEW_OUT=<dir> to export the PNGs")),
    );
    if let Err(error) = std::fs::create_dir_all(&out) {
        fail(&format!("cannot create {}: {error}", out.display()));
    }
    let mtm = MainThreadMarker::new().unwrap_or_else(|| fail("must own the main thread"));
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    after(Duration::from_millis(300), move || {
        run(mtm, &out);
        std::process::exit(0);
    });
    app.run();
}
