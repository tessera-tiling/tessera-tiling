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
//!
//! `TESSERA_PREVIEW_EVIDENCE=<dir>` photographs nothing: it walks every tray state, then shows the
//! on-screen notice, and writes what AppKit shows of each as the prototype parity gate reads it,
//! `<cell>.state.json`.
//!
//! `TESSERA_PREVIEW_QUIET=1` with it puts no item in the menu bar and opens no menu: those cells get
//! a reason in place of a state.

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
    NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSMenu, NSMenuItem, NSScreen,
    NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::preferences::HUD_TIMEOUT;
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tray_items, tray_menu};
use tessera_ui::tray::{TrayLayoutPlace, TrayMenuModel, TrayShortcut};
use tessera_ui::{HudSurface, NativeTrayBackend};
use tessera_ui_macos::AppKitHudSurface;
use tessera_ui_platform_macos::tray::NativeStatusBarBackend;
use tessera_ui_test_support::macos::{quiet, status_item};

use super::late;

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

/// `TESSERA_PREVIEW_EVIDENCE=<dir>`: the directory the parity gate reads the states from.
fn evidence() -> Option<PathBuf> {
    std::env::var_os("TESSERA_PREVIEW_EVIDENCE").map(PathBuf::from)
}

fn quiet_run() -> bool {
    std::env::var_os("TESSERA_PREVIEW_QUIET").is_some()
}

/// Writes whether AppKit shows the state of the checklist cell `<page>-<theme>@<state>`.
fn report(page: &str, theme: &str, state: &str, present: bool) {
    write_state(page, theme, state, &format!("{{\"present\":{present}}}\n"));
}

/// As [`report`], with the titles of the items of the open `menus`.
fn report_items(page: &str, theme: &str, state: &str, present: bool, menus: &[&NSMenu]) {
    // A title holds no control character, so the quotes Rust escapes are the ones JSON does.
    let titles: Vec<String> = menus
        .iter()
        .flat_map(|menu| menu.itemArray())
        .filter(|item| !item.isSeparatorItem() && !item.isHidden())
        .map(|item| item.title().to_string())
        .collect();
    let shown = format!("{{\"present\":{present},\"items\":{titles:?}}}\n");
    write_state(page, theme, state, &shown);
}

fn write_state(page: &str, theme: &str, state: &str, shown: &str) {
    let dir = evidence().unwrap_or_else(|| fail("TESSERA_PREVIEW_EVIDENCE is not set"));
    let path = dir.join(format!("{page}-{theme}@{state}.state.json"));
    std::fs::write(&path, shown)
        .unwrap_or_else(|error| fail(&format!("cannot write {}: {error}", path.display())));
}

/// The windows AppKit draws the open menus in.
fn menu_windows(app: &NSApplication) -> Vec<Retained<NSWindow>> {
    app.windows()
        .into_iter()
        .filter(|window| {
            window.isVisible()
                && window
                    .class()
                    .name()
                    .to_string_lossy()
                    .contains("PopupMenu")
        })
        .collect()
}

/// The items of `menu` that open its layouts submenu and its help submenu.
fn submenu_items(menu: &NSMenu) -> Option<[Retained<NSMenuItem>; 2]> {
    let items: Vec<_> = menu
        .itemArray()
        .into_iter()
        .filter(|item| item.hasSubmenu())
        .collect();
    match items.as_slice() {
        [layouts, .., help] => Some([layouts.clone(), help.clone()]),
        _ => None,
    }
}

/// Whether the submenu of item `which` of [`submenu_items`] is on the screen: its item is chosen
/// and it has a window of its own.
fn submenu_open(app: &NSApplication, menu: &NSMenu, which: usize) -> bool {
    menu_windows(app).len() == 2
        && submenu_items(menu)
            .is_some_and(|items| menu.highlightedItem().as_ref() == Some(&items[which]))
}

/// A step that opens submenu `which` with Right, runs `shot` when it is open or the wait for it is
/// over, and then `next`.
fn enter(
    app: Retained<NSApplication>,
    menu: Rc<Retained<NSMenu>>,
    which: usize,
    shot: impl Fn() + Clone + 'static,
    next: impl Fn() + Clone + 'static,
) -> impl Fn() + Clone + 'static {
    move || {
        press(&app, RIGHT);
        let (app, menu) = (app.clone(), Rc::clone(&menu));
        let (shot, next) = (shot.clone(), next.clone());
        late::when(
            after,
            move || submenu_open(&app, &menu, which),
            move |_| {
                let (shot, next) = (shot.clone(), next.clone());
                // The window of the submenu fades in.
                after(Duration::from_millis(400), move || {
                    shot();
                    next();
                });
            },
        );
    }
}

/// Reports the two cells of submenu `which`. One that is not on the screen proves nothing: the key
/// may not have reached the menu. A menu without that submenu is a fault of the menu.
fn report_submenu(
    app: &NSApplication,
    menu: &NSMenu,
    which: usize,
    theme: &str,
    cells: [&str; 2],
    worded: bool,
) {
    let [area, tray] = cells;
    let Some(submenu) = submenu_items(menu).and_then(|items| items[which].submenu()) else {
        report("areas", theme, area, false);
        report("bandeja", theme, tray, false);
        return;
    };
    if submenu_open(app, menu, which) {
        report_items("areas", theme, area, worded, &[menu, &submenu]);
        report("bandeja", theme, tray, worded);
        return;
    }
    let reason = format!(
        "The submenu did not open within {} s: {} menu windows, chosen item {:?}",
        late::LIMIT.as_secs(),
        menu_windows(app).len(),
        menu.highlightedItem().map(|item| item.title().to_string()),
    );
    // The quotes Rust escapes are the ones JSON does.
    let shown = format!("{{\"reason\":{reason:?}}}\n");
    write_state("areas", theme, area, &shown);
    write_state("bandeja", theme, tray, &shown);
}

/// Reports the cells the open menu stands for at `moment` of `state`: the status line is the one
/// the core words for that state, and a submenu cell needs that submenu's own window.
fn report_menu(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    theme: &str,
    state: &str,
    moment: &str,
    line: &str,
) {
    let app = NSApplication::sharedApplication(mtm);
    let worded = menu
        .itemAtIndex(0)
        .is_some_and(|item| item.title().to_string() == line);
    let alone = worded && menu_windows(&app).len() == 1;
    match (state, moment) {
        ("normal", "status-menu") => {
            report_items("areas", theme, "11-bandeja-menu", alone, &[menu]);
            report("bandeja", theme, "13-bandeja-normal", alone);
        }
        ("normal", "status-menu-layouts") => {
            let cells = [
                "11-bandeja-menu-layout-aberto",
                "13-bandeja-submenu-layouts",
            ];
            report_submenu(&app, menu, 0, theme, cells, worded);
        }
        ("normal", "status-menu-help") => {
            let cells = ["11-bandeja-menu-ajuda-aberta", "13-bandeja-submenu-ajuda"];
            report_submenu(&app, menu, 1, theme, cells, worded);
        }
        ("off", _) => report("bandeja", theme, "13-bandeja-organizacao-desativada", alone),
        ("pending", _) => report("bandeja", theme, "13-bandeja-permissao-pendente", alone),
        _ => {}
    }
}

/// The work area of the main screen as the core hands it to the notice: whole points from the top
/// left of the primary screen, where AppKit counts from its bottom left.
fn work_area(mtm: MainThreadMarker) -> Rect {
    let visible = NSScreen::mainScreen(mtm)
        .unwrap_or_else(|| fail("no screen"))
        .visibleFrame();
    let primary = NSScreen::screens(mtm)
        .firstObject()
        .unwrap_or_else(|| fail("no screen"))
        .frame();
    let top = primary.size.height - visible.origin.y - visible.size.height;
    Rect::new(
        visible.origin.x as i32,
        top as i32,
        visible.size.width as u32,
        visible.size.height as u32,
    )
    .unwrap_or_else(|| fail("the main screen has no work area"))
}

/// Shows the notice of a layout change, without and with its count of windows, and reports
/// whether a window on screen carries its words.
fn report_notices(mtm: MainThreadMarker, theme: &str, locale: &str) {
    fn texts(view: &NSView, found: &mut Vec<String>) {
        for sub in view.subviews().iter().filter(|sub| !sub.isHidden()) {
            if let Some(field) = sub.downcast_ref::<NSTextField>() {
                found.push(field.stringValue().to_string());
            }
            texts(&sub, found);
        }
    }
    let localizer = Localizer::with_locale(locale);
    for (page, cell, windows) in [
        ("areas", "10-aviso-na-tela-troca-de-layout", None),
        ("app", "10-aviso-na-tela-com-contagem-de-janelas", Some(6)),
    ] {
        let notice =
            HudNotice::layout_card(LayoutId::Tall, Some("Primary (DP-2)"), windows, &localizer);
        let hud = AppKitHudSurface::new(
            HUD_TIMEOUT,
            Arc::new(Localizer::with_locale(locale)),
            DrawnValues::for_design(Design::MacOs),
        );
        // The notice draws nothing until it is told where, as the root does before every show.
        hud.place_within(work_area(mtm));
        hud.show(&Hud::tree(&notice));
        wait(0.3);
        let present = NSApplication::sharedApplication(mtm)
            .windows()
            .iter()
            .filter(|window| window.isVisible() && window.screen().is_some())
            .filter_map(|window| window.contentView())
            .any(|content| {
                let mut found = Vec::new();
                texts(&content, &mut found);
                [&notice.title, &notice.detail]
                    .into_iter()
                    .all(|line| line.as_ref().is_some_and(|line| found.contains(line)))
            });
        report(page, theme, cell, present);
        hud.destroy();
        wait(0.3);
    }
}

/// Turns the run loop for `seconds`.
fn wait(seconds: f64) {
    let until = objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(seconds);
    NSRunLoop::currentRunLoop().runUntilDate(&until);
}

/// Writes the screen region the open menu windows cover, with room for their shadow.
fn shoot(mtm: MainThreadMarker, path: &Path, button: Option<NSRect>) {
    const SHADOW: f64 = 16.0;
    let app = NSApplication::sharedApplication(mtm);
    let primary = NSScreen::screens(mtm)
        .firstObject()
        .unwrap_or_else(|| fail("no screen"));
    let (mut left, mut bottom, mut right, mut top) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for window in menu_windows(&app) {
        let frame = window.frame();
        left = left.min(frame.origin.x);
        bottom = bottom.min(frame.origin.y);
        right = right.max(frame.origin.x + frame.size.width);
        top = top.max(frame.origin.y + frame.size.height);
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
fn model(state: &str, locale: &str) -> TrayMenuModel {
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
        if locale.starts_with("en") {
            "Primary (DP-2)"
        } else {
            "Principal (DP-2)"
        }
        .to_owned(),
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
    theme: &'static str,
    state: &str,
    line: &str,
) {
    let app = NSApplication::sharedApplication(mtm);
    let ms = Duration::from_millis;
    let taken = Rc::new(Cell::new(0));
    let all = state == "normal";
    let tag = if all || state == "put-back" {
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
    let shot = |name: &'static str| {
        let path = out.join(format!("{name}{tag}-{theme}.png"));
        let (taken, menu) = (Rc::clone(&taken), Rc::clone(menu));
        let (state, line) = (state.to_owned(), line.to_owned());
        move || {
            if evidence().is_some() {
                report_menu(mtm, &menu, theme, &state, name, &line);
            } else {
                shoot(mtm, &path, item);
            }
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
    }
    let tracked = Rc::clone(menu);
    let close = move || tracked.cancelTracking();
    if all {
        let (app, menu) = (app.clone(), Rc::clone(menu));
        let leave = keys(&[LEFT, DOWN, DOWN, DOWN]);
        let help = shot("status-menu-help");
        let help = enter(app.clone(), Rc::clone(&menu), 1, help, move || {
            after(ms(200), close.clone());
        });
        let layouts = enter(app, menu, 0, shot("status-menu-layouts"), move || {
            // Back out of the submenu, down past "Reorganize windows now" and Preferences onto Help
            // (this model offers no session/profile rows between them).
            after(ms(200), leave.clone());
            after(ms(400), help.clone());
        });
        after(ms(1000), layouts);
    } else {
        after(ms(1000), close);
    }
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

fn put_back_label(localizer: &Localizer) -> String {
    localizer.text(tessera_i18n::ids::UI_COMMAND_RESTORE_WINDOW_POSITIONS.as_str())
}

fn longest_put_back_locale() -> &'static str {
    tessera_i18n::shipped_locales()
        .into_iter()
        .max_by_key(|locale| {
            put_back_label(&Localizer::with_locale(locale))
                .chars()
                .count()
        })
        .expect("at least one shipped locale")
}

fn check_put_back_item(menu: &NSMenu, locale: &str, localizer: &Localizer) {
    let organize = localizer.text(tessera_i18n::ids::UI_TRAY_ORGANIZE.as_str());
    let restore = put_back_label(localizer);
    let items = menu.itemArray();
    if !items
        .iter()
        .zip(items.iter().skip(1))
        .any(|(switch, action)| {
            switch.title().to_string() == organize
                && action.title().to_string() == restore
                && action.isEnabled()
        })
    {
        fail("the enabled put-back item is not directly under Arrange windows");
    }
    println!("PASS: put-back native menu item: locale={locale}; {restore}");
}

/// The state with no tray area, as a pair in one run: the menu bar band with the item shown, then
/// the same band after the item left it. The only change in the pair is the icon.
fn photograph_no_tray(
    mtm: MainThreadMarker,
    backend: &NativeStatusBarBackend,
    out: &Path,
    theme: &str,
) {
    if evidence().is_some() {
        // An item the menu bar never placed proves nothing about taking it off: no cell is written.
        if backend.item_visible() {
            backend
                .remove()
                .unwrap_or_else(|error| fail(&format!("remove: {error:?}")));
            wait(1.0);
            let present = !backend.item_visible();
            report("bandeja", theme, "13-bandeja-sem-area-de-bandeja", present);
        }
        return;
    }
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
    wait(1.0);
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

fn run(mtm: MainThreadMarker, out: &Path, hosted_put_back: bool) {
    let app = NSApplication::sharedApplication(mtm);
    let locale = if hosted_put_back {
        longest_put_back_locale().to_owned()
    } else {
        std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".to_owned())
    };
    let localizer = Localizer::with_locale(&locale);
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
    if !quiet_run() {
        backdrop.orderFrontRegardless();
    }
    // The posted arrow keys reach the menu only while this app is the active one.
    app.activate();
    let backend = NativeStatusBarBackend::new(DrawnValues::DEFAULT);
    backend.set_action_sink(Arc::new(|_| {}));
    let states = if hosted_put_back {
        vec!["put-back".to_owned()]
    } else if evidence().is_some() {
        ["normal", "off", "pending", "no-tray"]
            .map(str::to_owned)
            .to_vec()
    } else {
        vec![state()]
    };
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
        for state in &states {
            if quiet_run() {
                let cells: &[_] = match state.as_str() {
                    "normal" => &[
                        ("areas", "11-bandeja-menu"),
                        ("areas", "11-bandeja-menu-layout-aberto"),
                        ("areas", "11-bandeja-menu-ajuda-aberta"),
                        ("bandeja", "13-bandeja-normal"),
                        ("bandeja", "13-bandeja-submenu-layouts"),
                        ("bandeja", "13-bandeja-submenu-ajuda"),
                    ],
                    "off" => &[("bandeja", "13-bandeja-organizacao-desativada")],
                    "no-tray" => &[("bandeja", "13-bandeja-sem-area-de-bandeja")],
                    _ => &[("bandeja", "13-bandeja-permissao-pendente")],
                };
                for (page, cell) in cells {
                    let reason = "{\"reason\":\"A quiet run puts nothing in the menu bar\"}\n";
                    write_state(page, theme, cell, reason);
                }
                continue;
            }
            let model = model(state, &locale);
            let tree = tray_menu(&model);
            backend
                .publish(model.icon(), &tree, &localizer)
                .unwrap_or_else(|error| fail(&format!("publish: {error:?}")));
            if real() || state == "no-tray" {
                // Let the menu bar place the item before its frame is read.
                wait(2.0);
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
            let line = &tray_items(&tree, &localizer)[0].label;
            if hosted_put_back {
                check_put_back_item(&menu, &locale, &localizer);
            }
            photograph(mtm, &backend, &Rc::new(menu), out, theme, state, line);
        }
        if evidence().is_some() {
            report_notices(mtm, theme, &locale);
        }
    }
    backend
        .remove()
        .unwrap_or_else(|error| fail(&format!("remove: {error:?}")));
}

pub fn main() {
    let hosted_put_back = std::env::args().nth(1).as_deref() == Some("--hosted-put-back");
    if hosted_put_back {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true")
            || std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1")
        {
            eprintln!(
                "UNRUN: put-back menu picture: requires GitHub Actions and TESSERA_DISPOSABLE_DESKTOP=1"
            );
            std::process::exit(3);
        }
        println!(
            "Accessibility trust (status_menu_preview): {}",
            tessera_ui_platform_macos::permission::accessibility_trusted()
        );
        if !objc2_core_graphics::CGPreflightScreenCaptureAccess() {
            eprintln!(
                "UNRUN: put-back menu picture: Screen Recording is not granted to the preview process"
            );
            std::process::exit(3);
        }
    }
    let out = PathBuf::from(
        std::env::var_os("TESSERA_PREVIEW_EVIDENCE")
            .or_else(|| std::env::var_os("TESSERA_PREVIEW_OUT"))
            .unwrap_or_else(|| fail("set TESSERA_PREVIEW_OUT=<dir> to export the PNGs")),
    );
    if let Err(error) = std::fs::create_dir_all(&out) {
        fail(&format!("cannot create {}: {error}", out.display()));
    }
    let mtm = MainThreadMarker::new().unwrap_or_else(|| fail("must own the main thread"));
    if quiet_run() {
        quiet::begin();
    }
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    after(Duration::from_millis(300), move || {
        run(mtm, &out, hosted_put_back);
        std::process::exit(0);
    });
    app.run();
}
