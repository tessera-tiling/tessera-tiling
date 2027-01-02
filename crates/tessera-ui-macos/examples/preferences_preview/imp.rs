// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only AppKit preview of the preferences window.
//!
//! It opens the real preferences window, refuses every edit (unless `TESSERA_PREVIEW_ACCEPT=1`,
//! which confirms each one, shows the "Saved." notice and keeps the mouse, notice, tray,
//! autostart and AI-agent edits in memory, see `keep`). `TESSERA_PREVIEW_PAGE=<id>` opens a
//! page; `TESSERA_PREVIEW_SIZE=<w>x<h>` sets the content size of the window.
//!
//! `TESSERA_PREVIEW_QUIET=1` keeps every window unseen, and the keyboard and the clipboard with the
//! person at the Mac; the dump is the one of a window with the focus.
//! `TESSERA_PREVIEW_FOCUS=<text>` puts the keyboard focus on the first button with that title.
//! `TESSERA_PREVIEW_TEXT_SCALE=<percent>` grows the body text (150, 200).
//! `TESSERA_PREVIEW_STATE=<name>` brings the window to one state of the capture table (see
//! `states.rs`; `list` prints the names) by pressing, flipping and choosing in the real window.
//!
//! The preview takes no picture itself. With `TESSERA_PREVIEW_WID=<file>`, once the page or
//! the state is reached it writes `<window number> <pid>` to the file (the sheet's number when
//! the state shows a sheet) and stays open; `capture.sh` beside it then shoots that window
//! through the window server (`screencapture -o -l <number>`) and ends the process. A
//! drawing of the view tree (`cacheDisplayInRect`) is not what the window server composes:
//! it loses the materials and the selection, so it does not show the real window.
//!
//! `TESSERA_PREVIEW_SWITCH_TO=<id>` (with `TESSERA_PREVIEW_WID`) scrolls the opened page to its
//! end, then switches to page `<id>` through the sidebar action before the hand-over; each
//! further page of a comma list opens five seconds after the one before.
//! `TESSERA_PREVIEW_DUMP=<file>` writes the view dump of `dump.rs` and
//! `TESSERA_PREVIEW_PAGE_SCROLL=<file>` the page scroll view's offsets at the hand-over.
//!
//! `TESSERA_PREVIEW_WORK_AREA_WIDTH=<px>` stands in
//! for a narrow work area (the window is as wide as it, 680 or less for the narrow form), and
//! Reduce Motion is on, so the pictures stand at their settled frame for the shot.
//! `TESSERA_PREVIEW_MOTION=1` lets them move.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSButton, NSColorPanel, NSColorSpace, NSColorWell, NSControl, NSControlStateValueOff,
    NSControlStateValueOn, NSEvent, NSEventModifierFlags, NSEventType, NSPopUpButton, NSScrollView,
    NSSegmentedControl, NSSwitch, NSTableRowView, NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSObjectProtocol, NSSize, NSString};

use tessera_i18n::Localizer;
use tessera_ui::preferences::capture::{self, Mode, Needle, Shot, State, Step, Text};
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::{
    ClickPickOutcome, OpenWindowRow, OpenWindows, PickStartError, PreferencesChange, WindowPicker,
    WindowPlacement,
};

use tessera_ui::{
    ActionBus, AppLifecycle, ChangeFailure, PREFERENCES_ACTION, PreferencesHost, SectionId, Timers,
};
use tessera_ui_macos::{AppKitRuntimeAdapter, PasteboardTarget};
use tessera_ui_test_support::test_support::extension::PreviewExtension;

/// Reports each visible scroll view (document height, viewport height, scroll offset
/// from the document top) and, with `TESSERA_PREVIEW_SCROLL=bottom` (or a number of points
/// from the top), scrolls it there.
fn probe_scroll(view: &NSView, to: Option<f64>) {
    for sub in view.subviews().iter() {
        if let Some(scroll) = sub.downcast_ref::<NSScrollView>()
            && !sub.isHiddenOrHasHiddenAncestor()
            && let Some(doc) = scroll.documentView()
        {
            let clip = scroll.contentView();
            let (doc_h, view_h) = (doc.frame().size.height, clip.bounds().size.height);
            if let Some(to) = to
                && doc.class().name().to_str() == Ok("TesseraPrefsPageView")
            {
                clip.scrollToPoint(objc2_core_foundation::CGPoint::new(
                    0.0,
                    // The room the page keeps under its rows for a hung bar belongs to the end.
                    to.min(doc_h - view_h + scroll.contentInsets().bottom)
                        .max(0.0),
                ));
                scroll.reflectScrolledClipView(&clip);
            }
            // The document is flipped, so its top is y = 0 of the clip bounds.
            eprintln!(
                "scroll: document {doc_h:.0} viewport {view_h:.0} offset_from_top {:.0} flipped {}",
                clip.bounds().origin.y,
                doc.isFlipped()
            );
        }
        if !sub.isHiddenOrHasHiddenAncestor() {
            if let Some(switch) = sub.downcast_ref::<objc2_app_kit::NSSwitch>() {
                eprintln!(
                    "switch: label {:?}",
                    switch.accessibilityLabel().map(|l| l.to_string())
                );
            }
            if let Some(field) = sub.downcast_ref::<objc2_app_kit::NSTextField>()
                && let Some(tip) = field.toolTip()
                && !tip.is_empty()
            {
                eprintln!("tooltip: {tip}");
            }
        }
        probe_scroll(&sub, to);
    }
}

/// The page's scroll position as `document height, viewport height, offset from the top, left edge
/// in the window`, all in points: what the capture script needs to stitch the shots of one
/// scrolled page together.
fn page_scroll(view: &NSView) -> Option<(f64, f64, f64, f64)> {
    for sub in view.subviews().iter() {
        if sub.isHiddenOrHasHiddenAncestor() {
            continue;
        }
        if let Some(scroll) = sub.downcast_ref::<NSScrollView>()
            && let Some(doc) = scroll.documentView()
            && doc.class().name().to_str() == Ok("TesseraPrefsPageView")
        {
            let clip = scroll.contentView();
            return Some((
                doc.frame().size.height,
                clip.bounds().size.height,
                clip.bounds().origin.y,
                scroll.convertRect_toView(scroll.bounds(), None).origin.x,
            ));
        }
        if let Some(found) = page_scroll(&sub) {
            return Some(found);
        }
    }
    None
}

/// The visible preferences window (`sheet` is `None`) or the visible sheet titled `sheet`.
///
/// The preferences window is told from its sheets by being attached to none: its title is the
/// page's, so it cannot be found by title.
fn window_of(sheet: Option<&str>) -> Result<Retained<NSWindow>, String> {
    let mtm = MainThreadMarker::new().ok_or("not on AppKit main thread")?;
    let windows = NSApplication::sharedApplication(mtm).windows();
    let mut matching = windows.iter().filter(|window| {
        window.isVisible()
            && match sheet {
                // A child window (the search results list) belongs to the window, not beside it.
                None => {
                    window.sheetParent().is_none()
                        && window.parentWindow().is_none()
                        && window.canBecomeMainWindow()
                }
                Some(title) => {
                    window.sheetParent().is_some() && window.title().to_string() == title
                }
            }
    });
    let window = matching.next().ok_or_else(|| {
        let sheets: Vec<String> = windows
            .iter()
            .filter(|window| window.isVisible() && window.sheetParent().is_some())
            .map(|window| window.title().to_string())
            .collect();
        format!("window not found; the open sheets are {sheets:?}")
    })?;
    if let Some(other) = matching.next() {
        let describe = |w: &NSWindow| {
            format!(
                "{}{:?}",
                w.class().name().to_string_lossy(),
                w.title().to_string()
            )
        };
        return Err(format!(
            "multiple matching windows found: {} and {}",
            describe(&window),
            describe(&other)
        ));
    }
    Ok(window)
}

/// `TESSERA_PREVIEW_APPEARANCE=light|dark` pins the whole preview to that appearance, so a
/// run exports the pages in it whatever the host shows; unset, the host's appearance stands.
fn force_appearance(mtm: MainThreadMarker) {
    use tessera_ui::toolkit::names::ColorScheme;

    // The scheme the core pins for the preview request; the provider only applies it.
    let name = match tessera_ui::toolkit::appearance::preview_color_scheme(
        std::env::var("TESSERA_PREVIEW_APPEARANCE").ok().as_deref(),
    ) {
        // SAFETY: an immutable AppKit string constant.
        Some(ColorScheme::Light) => unsafe { NSAppearanceNameAqua },
        // SAFETY: as above.
        Some(ColorScheme::Dark) => unsafe { NSAppearanceNameDarkAqua },
        None => return,
    };
    NSApplication::sharedApplication(mtm)
        .setAppearance(NSAppearance::appearanceNamed(name).as_deref());
}

/// The accessibility label of `view`, empty when it has none.
fn label(view: &NSView) -> String {
    view.accessibilityLabel()
        .map(|label| label.to_string())
        .unwrap_or_default()
}

/// With `TESSERA_PREVIEW_SLOTS`, prints each picture's rectangle in the window whenever it
/// changes, in order with the player's first-frame lines.
fn log_slots(
    runtime: Rc<AppKitRuntimeAdapter>,
    mut seen: std::collections::HashMap<usize, String>,
) {
    runtime.clone().once_after(
        Duration::from_millis(16),
        Box::new(move || {
            if let Some(content) = window_of(None).ok().and_then(|window| window.contentView()) {
                let mut views = Vec::new();
                visible_views(&content, &mut views);
                for view in views {
                    if view.class().name().to_bytes() != b"TesseraPictureView" {
                        continue;
                    }
                    let now = format!("{:?}", view.convertRect_toView(view.bounds(), None));
                    let slot = Retained::as_ptr(&view) as usize;
                    if seen.insert(slot, now.clone()).as_ref() != Some(&now) {
                        eprintln!("first-frame slot={slot:#x} rect={now}");
                    }
                }
            }
            log_slots(runtime, seen);
        }),
    );
}

/// The visible views under `view`, in view order.
fn visible_views(view: &NSView, found: &mut Vec<Retained<NSView>>) {
    for sub in view.subviews().iter() {
        if !sub.isHiddenOrHasHiddenAncestor() {
            found.push(Retained::clone(&sub));
            visible_views(&sub, found);
        }
    }
}

/// The `nth` visible view of the window `window_of(sheet)` finds that `accept` takes. The
/// error lists the names the window shows, so a missed state says what was there instead.
fn nth_view(
    sheet: Option<&str>,
    nth: usize,
    accept: impl Fn(&NSView) -> bool,
) -> Result<Retained<NSView>, String> {
    let window = window_of(sheet)?;
    // The frame view, so the search bar in the title bar accessory is walked too.
    let mut root = window.contentView().ok_or("window has no content view")?;
    // SAFETY: the main thread owns the window and its views.
    while let Some(parent) = unsafe { root.superview() } {
        root = parent;
    }
    let mut views = Vec::new();
    visible_views(&root, &mut views);
    let names: Vec<String> = views
        .iter()
        .map(|view| (view, label(view)))
        .filter(|(_, name)| !name.is_empty())
        .map(|(view, name)| format!("{}:{name}", view.class().name().to_string_lossy()))
        .collect();
    views
        .into_iter()
        .filter(|view| accept(view))
        .nth(nth)
        .ok_or_else(|| format!("#{nth} not found; the visible names are {names:?}"))
}

/// Whether a visible stack, a group drawn open, carries the name `needle`.
fn open_group(sheet: Option<&str>, needle: &Needle) -> bool {
    nth_view(sheet, 0, |view| {
        view.downcast_ref::<objc2_app_kit::NSStackView>().is_some()
            && needle.matches(&label(view), false)
    })
    .is_ok()
}

/// Clicks the `nth` visible clickable view (a button, a card: anything that takes
/// `performClick:`) whose title or accessible name is `needle`, as the pointer would.
fn press(sheet: Option<&str>, needle: &Needle, nth: usize) -> Result<(), String> {
    let find = |loose| {
        nth_view(sheet, nth, |view| {
            // A thumbnail carries its card's name but is not the card.
            view.respondsToSelector(objc2::sel!(performClick:))
                && view.downcast_ref::<objc2_app_kit::NSImageView>().is_none()
                && (needle.matches(&label(view), loose)
                    || view
                        .downcast_ref::<objc2_app_kit::NSButton>()
                        .is_some_and(|button| needle.matches(&button.title().to_string(), loose)))
        })
    };
    let view = match find(false).or_else(|_| find(true)) {
        Ok(view) => view,
        // A Mac draws every group of a page open, as a stack that takes no click; the press
        // that opens a fold elsewhere has nothing left to do here.
        Err(_) if nth == 0 && open_group(sheet, needle) => return Ok(()),
        Err(error) => return Err(format!("press {:?}: {error}", needle)),
    };
    let none: Option<&objc2::runtime::AnyObject> = None;
    // SAFETY: the view answers `performClick:` (checked above), on the main thread.
    unsafe {
        let _: () = objc2::msg_send![&*view, performClick: none];
    }
    Ok(())
}

/// Chooses item `index` of the visible popup whose accessible name, or first item, is
/// `needle`, and sends its action as a click would.
fn choose(sheet: Option<&str>, needle: &Needle, index: isize) -> Result<(), String> {
    let view = nth_view(sheet, 0, |view| {
        view.downcast_ref::<objc2_app_kit::NSPopUpButton>()
            .is_some_and(|popup| {
                needle.matches(&label(view), false)
                    || needle.matches(&popup.itemTitleAtIndex(0).to_string(), false)
            })
    })
    .map_err(|error| format!("popup {:?}: {error}", needle))?;
    let popup = view
        .downcast_ref::<objc2_app_kit::NSPopUpButton>()
        .ok_or("not a popup")?;
    if popup.numberOfItems() <= index {
        let items: Vec<String> = popup.itemTitles().iter().map(|t| t.to_string()).collect();
        return Err(format!(
            "popup {:?} has no item #{index}: {items:?}",
            needle
        ));
    }
    popup.selectItemAtIndex(index);
    // SAFETY: the popup's own action and target, on the main thread.
    unsafe { popup.sendAction_to(popup.action(), popup.target().as_deref()) };
    Ok(())
}

/// Picks the segment of the visible segmented control whose label is `needle`, as a click
/// would; the label may carry a count after the name. The compact window shows the same choice as a popup: then the item with that title.
fn pick(sheet: Option<&str>, needle: &Needle) -> Result<(), String> {
    let named = |control: &NSSegmentedControl| {
        (0..control.segmentCount()).find(|&at| {
            control
                .labelForSegment(at)
                .is_some_and(|label| needle.matches(&label.to_string(), true))
        })
    };
    let segmented = nth_view(sheet, 0, |view| {
        view.downcast_ref::<NSSegmentedControl>()
            .is_some_and(|control| named(control).is_some())
    });
    if let Ok(view) = segmented {
        let control = view
            .downcast_ref::<NSSegmentedControl>()
            .ok_or("not segmented")?;
        control.setSelectedSegment(named(control).ok_or("segment vanished")?);
        // SAFETY: the control's own action and target, on the main thread.
        unsafe { control.sendAction_to(control.action(), control.target().as_deref()) };
        return Ok(());
    }
    let item = |popup: &NSPopUpButton| {
        popup
            .itemTitles()
            .iter()
            .position(|title| needle.matches(&title.to_string(), true))
    };
    let view = nth_view(sheet, 0, |view| {
        view.downcast_ref::<NSPopUpButton>()
            .is_some_and(|popup| item(popup).is_some())
    })
    .map_err(|error| format!("segment {:?}: {error}", needle))?;
    let popup = view.downcast_ref::<NSPopUpButton>().ok_or("not a popup")?;
    let at = item(popup).ok_or("item vanished")?;
    popup.selectItemAtIndex(isize::try_from(at).map_err(|error| error.to_string())?);
    // SAFETY: the popup's own action and target, on the main thread.
    unsafe { popup.sendAction_to(popup.action(), popup.target().as_deref()) };
    Ok(())
}

/// Flips the `nth` visible switch named `needle`, and sends its action as a click would.
fn flip(sheet: Option<&str>, needle: &Needle, nth: usize) -> Result<(), String> {
    // A switch, or the check box a switch drawn as one is.
    let is_box = |view: &NSView| {
        view.downcast_ref::<objc2_app_kit::NSButton>().is_some()
            && view
                .downcast_ref::<objc2_app_kit::NSPopUpButton>()
                .is_none()
    };
    let view = nth_view(sheet, nth, |view| {
        (view.downcast_ref::<NSSwitch>().is_some() || is_box(view))
            && needle.matches(&label(view), false)
    })
    .map_err(|error| format!("switch {:?}: {error}", needle))?;
    let flipped = |on: bool| {
        if on {
            NSControlStateValueOff
        } else {
            NSControlStateValueOn
        }
    };
    if let Some(switch) = view.downcast_ref::<NSSwitch>() {
        switch.setState(flipped(switch.state() == NSControlStateValueOn));
        // SAFETY: the switch's own action and target, on the main thread.
        unsafe { switch.sendAction_to(switch.action(), switch.target().as_deref()) };
    } else if let Some(check) = view.downcast_ref::<objc2_app_kit::NSButton>() {
        check.setState(flipped(check.state() == NSControlStateValueOn));
        // SAFETY: the check box's own action and target, on the main thread.
        unsafe { check.sendAction_to(check.action(), check.target().as_deref()) };
    }
    Ok(())
}

/// Types `text` in the visible field named `needle` the way keys do: the field takes the focus
/// and its field editor inserts the text, so the field reports each change as typing would
/// (a filter follows the text, not Return). Then it sends the field's action, as Return would.
fn type_into(sheet: Option<&str>, needle: &Needle, text: &str) -> Result<(), String> {
    let view = nth_view(sheet, 0, |view| {
        view.downcast_ref::<NSTextField>().is_some() && needle.matches(&label(view), true)
    })
    .map_err(|error| format!("field {:?}: {error}", needle))?;
    let control = view.downcast_ref::<NSControl>().ok_or("not a field")?;
    let window = view.window().ok_or("the field is in no window")?;
    window.makeFirstResponder(Some(&view));
    let editor = control
        .currentEditor()
        .ok_or("the field took no field editor")?;
    // SAFETY: the field editor answers `insertText:` (an NSResponder), on the main thread.
    unsafe {
        let _: () = objc2::msg_send![&*editor, insertText: &*NSString::from_str(text)];
    }
    // SAFETY: the field's own action and target, on the main thread.
    unsafe { control.sendAction_to(control.action(), control.target().as_deref()) };
    Ok(())
}

/// The title of the visible sheet, if one is open: steps then act in it.
fn front_sheet_title() -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .filter(|window| window.isVisible() && window.sheetParent().is_some())
        .last()
        .map(|window| window.title().to_string())
}

fn apply(locale: &'static str, step: Step) -> Result<(), String> {
    let localizer = Localizer::with_locale(locale);
    let sheet = front_sheet_title();
    let sheet = sheet.as_deref();
    match step {
        Step::Press(text, nth) => press(sheet, &text.needle(&localizer), nth),
        Step::Keyboard(text, nth) => {
            let needle = text.needle(&localizer);
            let find = |loose| {
                nth_view(sheet, nth, |view| {
                    view.respondsToSelector(objc2::sel!(performClick:))
                        && (needle.matches(&label(view), loose)
                            || view.downcast_ref::<objc2_app_kit::NSButton>().is_some_and(
                                |button| needle.matches(&button.title().to_string(), loose),
                            ))
                })
            };
            let view = find(false)
                .or_else(|_| find(true))
                .map_err(|error| format!("keyboard {:?}: {error}", needle))?;
            // The keyboard path: the focus sits on the control first, so macOS draws its ring
            // (with Full Keyboard Access on), and only then does the activation run.
            window_of(sheet)?.makeFirstResponder(Some(&view));
            let none: Option<&objc2::runtime::AnyObject> = None;
            // SAFETY: the view answers `performClick:` (checked above), on the main thread.
            unsafe {
                let _: () = objc2::msg_send![&*view, performClick: none];
            }
            Ok(())
        }
        Step::Flip(text, nth) => flip(sheet, &text.needle(&localizer), nth),
        Step::Choose(text, index) => choose(sheet, &text.needle(&localizer), index),
        Step::Segment(text) => pick(sheet, &text.needle(&localizer)),
        Step::Type(text, typed) => type_into(sheet, &text.needle(&localizer), typed),
        Step::Wait(_) => Ok(()),
    }
}

/// Runs `steps` one after the other, half a second apart, then `then`. A step that finds no
/// control ends the run: the state was not reached, so there is no PNG to take for it.
fn run_steps(
    runtime: Rc<AppKitRuntimeAdapter>,
    locale: &'static str,
    steps: &'static [Step],
    then: Box<dyn FnOnce()>,
) {
    let Some((step, rest)) = steps.split_first() else {
        return then();
    };
    if let Err(error) = apply(locale, *step) {
        eprintln!("state step failed: {error}");
        std::process::exit(1);
    }
    let wait = match step {
        Step::Wait(ms) => *ms,
        _ => 500,
    };
    let next = Rc::clone(&runtime);
    runtime.once_after(
        Duration::from_millis(wait),
        Box::new(move || run_steps(next, locale, rest, then)),
    );
}

/// The steps that reach `state` on a Mac. Its cards are the monitors, so the second monitor
/// is picked by its card; the monitor tabs the table presses exist only where areas move.
fn steps_of(state: &'static State) -> &'static [Step] {
    if state.name == "areas-segundo-monitor" {
        &[Step::Press(Text::Lit("Vertical"), 0)]
    } else {
        state.steps
    }
}

/// With `TESSERA_PREVIEW_STATE`: drives the window to `state`, then hands it to the capture.
fn reach_state(runtime: &Rc<AppKitRuntimeAdapter>, locale: &'static str, state: &'static State) {
    let then_runtime = Rc::clone(runtime);
    let steps_runtime = Rc::clone(runtime);
    // The window opens, and is pinned, before the first step.
    runtime.once_after(
        Duration::from_millis(900),
        Box::new(move || {
            run_steps(
                steps_runtime,
                locale,
                steps_of(state),
                Box::new(move || {
                    then_runtime.once_after(
                        Duration::from_millis(700),
                        Box::new(move || {
                            let sheet = match state.shot {
                                Shot::Window | Shot::FirstStart => None,
                                Shot::Sheet(title) => {
                                    Some(Localizer::with_locale(locale).text(title))
                                }
                            };
                            hand_over_or_exit(state.name, sheet.as_deref());
                        }),
                    );
                }),
            );
        }),
    );
}

/// `TESSERA_PREVIEW_SIZE=<w>x<h>`: sets the content size of `window` in points. The window of the
/// first start keeps the size the core declares.
fn resize_from_env(window: &NSWindow) {
    if std::env::var("TESSERA_PREVIEW_STATE")
        .ok()
        .and_then(|name| capture::find(&name))
        .is_some_and(|state| matches!(state.shot, Shot::FirstStart))
    {
        return;
    }
    if let Some((w, h)) = std::env::var("TESSERA_PREVIEW_SIZE")
        .ok()
        .and_then(|s| s.split_once('x').map(|(w, h)| (w.to_owned(), h.to_owned())))
        .and_then(|(w, h)| Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?)))
    {
        window.setContentSize(NSSize::new(w, h));
    }
}

/// Fixes the window at its current content size. A capture driver (the `computer` tool) wakes
/// an inactive window with two clicks on its top-left corner; AppKit reads them as a
/// double-click on the window edge and snaps the window up to the top of the screen (780 to
/// 868 pt), whatever the page. Pinned, the window keeps the size the capture asked for, as the
/// app does when the user clicks the sidebar (`clicking_a_sidebar_row_keeps_the_frame`).
fn pin_size(window: &NSWindow) {
    if let Some(content) = window.contentView() {
        let size = content.frame().size;
        window.setContentMinSize(size);
        window.setContentMaxSize(size);
    }
}
/// A click on a colour well activates it, and an active well opens the shared colour panel: this
/// is that same action on the first well of `view`, then writes the panel's window number to
/// `TESSERA_PREVIEW_PANEL_WID` for the capture script (`screencapture -l`).
fn open_color_panel(view: &NSView, mtm: MainThreadMarker) -> Result<(), String> {
    fn activate_first(view: &NSView) -> bool {
        if let Some(well) = view.downcast_ref::<NSColorWell>() {
            well.activate(true);
            return true;
        }
        view.subviews().iter().any(|child| activate_first(&child))
    }
    if !activate_first(view) {
        return Err("no colour well on the page".to_owned());
    }
    let panel = NSColorPanel::sharedColorPanel(mtm);
    panel.orderFront(None);
    let path = std::env::var_os("TESSERA_PREVIEW_PANEL_WID")
        .ok_or("TESSERA_PREVIEW_PANEL_WID is not set")?;
    std::fs::write(path, format!("{}\n", panel.windowNumber())).map_err(|error| error.to_string())
}

/// The color AppKit paints on the face of `button` now, as `[red, green, blue, alpha]` in sRGB: one
/// point of its middle line, between its edge and its title.
fn painted_face(button: &NSButton) -> Result<[u8; 4], String> {
    const FROM_EDGE: f64 = 6.0;
    let bounds = button.bounds();
    let bitmap = button
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .ok_or("the button gives no bitmap")?;
    button.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    let scale = bitmap.pixelsWide() as f64 / bounds.size.width;
    let color = bitmap
        .colorAtX_y((FROM_EDGE * scale) as isize, bitmap.pixelsHigh() / 2)
        .and_then(|color| color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
        .ok_or("the button painted no color")?;
    Ok([
        color.redComponent(),
        color.greenComponent(),
        color.blueComponent(),
        color.alphaComponent(),
    ]
    .map(|part| (part * 255.0).round() as u8))
}

/// `TESSERA_PREVIEW_MEASURE_INTERACTION=hover|pressed`: puts the "New rule" button in that state
/// and returns the face AppKit paints at rest and in it, as the prototype parity gate reads them.
fn measure_interaction(interaction: &str) -> Result<String, String> {
    let locale =
        std::env::var("TESSERA_LANG").unwrap_or_else(|_| tessera_i18n::FALLBACK_LOCALE.to_owned());
    let needle = Text::Id("ui-rules-new").needle(&Localizer::with_locale(&locale));
    let view = nth_view(None, 0, |view| {
        view.downcast_ref::<NSButton>()
            .is_some_and(|button| needle.matches(&button.title().to_string(), false))
    })?;
    let button = view.downcast_ref::<NSButton>().ok_or("not a button")?;
    let rest = painted_face(button)?;
    match interaction {
        "pressed" => button.highlight(true),
        // The message AppKit sends a view when the pointer comes over it.
        "hover" => {
            let window = button.window().ok_or("the button is in no window")?;
            // SAFETY: an event with no tracking area and no user data, on the main thread.
            let entered = unsafe {
                NSEvent::enterExitEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_trackingNumber_userData(
                    NSEventType::MouseEntered,
                    button.convertPoint_toView(button.bounds().origin, None),
                    NSEventModifierFlags::empty(),
                    0.0,
                    window.windowNumber(),
                    None,
                    0,
                    0,
                    std::ptr::null_mut(),
                )
            }
            .ok_or("AppKit built no pointer event")?;
            button.mouseEntered(&entered);
        }
        other => return Err(format!("unknown interaction {other}")),
    }
    let face = painted_face(button)?;
    Ok(format!("{{\"rest\":{rest:?},\"face\":{face:?}}}\n"))
}

fn quiet() -> bool {
    std::env::var_os("TESSERA_PREVIEW_QUIET").is_some()
}

/// The message AppKit sends the chosen row of the sidebar when its window takes the keyboard.
fn emphasize_selection(view: &NSView) {
    if let Some(row) = view.downcast_ref::<NSTableRowView>() {
        row.setEmphasized(row.isSelected());
    }
    for child in view.subviews() {
        emphasize_selection(&child);
    }
}

/// Readies the window `window_of(sheet)` finds for the capture and writes its window number
/// and the pid to `TESSERA_PREVIEW_WID`, where the capture script waits for them.
fn hand_over(sheet: Option<&str>) -> Result<(), String> {
    let window = window_of(sheet)?;
    // Shows the active window: an inactive one draws its accents grey.
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    #[allow(deprecated)]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    window.makeKeyAndOrderFront(None);
    let content = window
        .contentView()
        .ok_or("preferences content view not found")?;
    // A sheet keeps the size the core declares; only the preferences window takes the capture size.
    if sheet.is_none() {
        resize_from_env(&window);
    }
    content.layoutSubtreeIfNeeded();
    let size = content.frame().size;
    eprintln!("content size: {:.0}x{:.0}", size.width, size.height);
    probe_scroll(
        &content,
        std::env::var("TESSERA_PREVIEW_SCROLL")
            .ok()
            .and_then(|value| match value.as_str() {
                "bottom" => Some(f64::MAX),
                number => number.parse().ok(),
            }),
    );
    content.layoutSubtreeIfNeeded();
    if quiet() {
        emphasize_selection(&content);
    }
    if std::env::var_os("TESSERA_PREVIEW_OPEN_COLOR_PANEL").is_some() {
        open_color_panel(&content, mtm)?;
    }
    if let Some(path) = std::env::var_os("TESSERA_PREVIEW_PAGE_SCROLL") {
        let (document, viewport, offset, left) = page_scroll(&content).unwrap_or_else(|| {
            let height = content.bounds().size.height;
            (height, height, 0.0, 0.0)
        });
        let scale = window.backingScaleFactor();
        std::fs::write(
            path,
            format!("{document} {viewport} {offset} {scale} {left}\n"),
        )
        .map_err(|error| error.to_string())?;
    }
    if let Some(path) = std::env::var_os("TESSERA_PREVIEW_DUMP") {
        let path = std::path::Path::new(&path);
        if let Ok(interaction) = std::env::var("TESSERA_PREVIEW_MEASURE_INTERACTION") {
            let seen = if quiet() {
                // AppKit paints the face of a button grey while its window is not the active one.
                "{\"reason\":\"A quiet run has no active window to paint this state\"}\n".to_owned()
            } else {
                measure_interaction(&interaction)?
            };
            std::fs::write(path.with_extension("state.json"), seen)
                .map_err(|error| error.to_string())?;
        }
        crate::dump::write_window(&window, &content, path)?;
    }
    window.display();
    let path = std::env::var_os("TESSERA_PREVIEW_WID").ok_or("TESSERA_PREVIEW_WID is not set")?;
    let parent = if std::env::var_os("TESSERA_PREVIEW_PARENT_RECT").is_some() {
        window
            .sheetParent()
            .map_or(0, |parent| parent.windowNumber())
    } else {
        0
    };
    let line = format!(
        "{} {} {parent}\n",
        window.windowNumber(),
        std::process::id()
    );
    std::fs::write(&path, line).map_err(|error| error.to_string())
}

/// `TESSERA_PREVIEW_FOCUS=<text>`: the keyboard focus on the first button whose title holds the
/// text, so the capture shows the focus ring. Run before the hand-over, with the run loop
/// given time after it, because the activation of the window moves the focus once.
fn focus_for_capture(sheet: Option<&str>) {
    let Ok(needle) = std::env::var("TESSERA_PREVIEW_FOCUS") else {
        return;
    };
    if let Ok(button) = nth_view(sheet, 0, |view| {
        view.downcast_ref::<objc2_app_kit::NSButton>()
            .is_some_and(|button| button.title().to_string().contains(&needle))
    }) && let Ok(window) = window_of(sheet)
    {
        window.makeFirstResponder(Some(&button));
    }
}

/// [`hand_over`], or the end of the run with the reason when the window cannot be handed over.
fn hand_over_or_exit(what: &str, sheet: Option<&str>) {
    if let Err(error) = hand_over(sheet) {
        eprintln!("{what}: hand-over failed: {error}");
        std::process::exit(1);
    }
}

/// Windows the preview lists on the Areas and windows page and in the rule editor, as the
/// macOS backend reports them: the bundle id as the application id, one virtual workspace
/// (area 0) and the monitor each window is on.
/// The pick by click of the preview: nobody clicks, so it answers with the Terminal window of
/// the sample data a moment after it starts, as the reader's click would.
struct ScriptedPicker {
    runtime: std::rc::Weak<AppKitRuntimeAdapter>,
    lang: String,
}

impl WindowPicker for ScriptedPicker {
    fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
        let runtime = self.runtime.upgrade().ok_or(PickStartError::Unsupported)?;
        let lang = self.lang.clone();
        runtime.once_after(
            Duration::from_millis(300),
            Box::new(move || {
                let outcome = sample_windows(&lang)
                    .into_iter()
                    .find(|row| row.app == "com.apple.Terminal")
                    .map_or(ClickPickOutcome::Cancelled, |row| {
                        ClickPickOutcome::Picked(Box::new(row))
                    });
                done(outcome);
            }),
        );
        Ok(())
    }

    fn cancel(&self) {}
}

/// The reference captures are English: the fixture's own names follow `TESSERA_LANG`.
fn tr(lang: &str, pt: &str) -> String {
    let en = lang.starts_with("en");
    match (en, pt) {
        (true, "Documentação do projeto") => "Project documentation",
        (true, "tessera — desenvolvimento") => "tessera — development",
        (true, "Preferências — desenho") => "Preferences — design",
        (true, "Calculadora") => "Calculator",
        (true, "Arquivos") => "Files",
        (true, "Caixa de entrada") => "Inbox",
        _ => pt,
    }
    .to_owned()
}

fn sample_windows(lang: &str) -> Vec<OpenWindowRow> {
    let row = |bundle_id: &str,
               name: &str,
               title: Option<&str>,
               window: u64,
               output: u32,
               floating: bool| OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity {
            reported_class: Some(bundle_id.to_owned()),
            bundle_id: Some(bundle_id.to_owned()),
            ..Default::default()
        },
        app_name: Some(tr(lang, name).to_owned()),
        size: None,
        app: bundle_id.to_owned(),
        instance: bundle_id.to_lowercase(),
        title: title.map(|t| tr(lang, t)),
        placement: Some(WindowPlacement {
            output: Some(output),
            state: if floating {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            scratchpad: title == Some("Calculadora"),
            sticky: title == Some("Downloads"),
            zoomed: title == Some("Caixa de entrada"),
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), 0)
        }),
        workspace: Some(0),
    };
    vec![
        // The window the tester opens on (the first): it matches an exception,
        // so the verdict shows the winning rule and its Edit button.
        row(
            "com.apple.calculator",
            "Calculadora",
            Some("Calculadora"),
            4,
            1,
            true,
        ),
        row(
            "org.mozilla.firefox",
            "Firefox",
            Some("Documentação do projeto"),
            1,
            1,
            false,
        ),
        row(
            "com.apple.Terminal",
            "Terminal",
            Some("tessera — desenvolvimento"),
            2,
            1,
            false,
        ),
        row(
            "com.apple.TextEdit",
            "Editor",
            Some("Preferências — desenho"),
            3,
            1,
            false,
        ),
        row(
            "com.apple.TextEdit",
            "Editor",
            Some("tessera-ui — navigation.rs"),
            5,
            1,
            false,
        ),
        row(
            "com.apple.finder",
            "Arquivos",
            Some("Downloads"),
            6,
            1,
            false,
        ),
        row(
            "org.mozilla.firefox",
            "Firefox",
            Some("Caixa de entrada"),
            7,
            1,
            false,
        ),
        row(
            "com.apple.Music",
            "Música",
            Some("Tocando agora"),
            8,
            2,
            false,
        ),
        row(
            "com.apple.Terminal",
            "Terminal",
            Some("registro do sistema"),
            9,
            2,
            false,
        ),
    ]
}

/// Opens the window with the sections of `extension`, in the state it leaves.
pub(crate) fn main(extension: PreviewExtension) {
    if quiet() {
        tessera_ui_test_support::macos::quiet::begin();
    }
    // `TESSERA_PREVIEW_TEXT_SCALE=<percent>`: the body text grown by that much (150, 200) for
    // the text-scale captures; macOS itself has no text-size setting.
    if let Some(percent) = std::env::var("TESSERA_PREVIEW_TEXT_SCALE")
        .ok()
        .and_then(|value| value.parse().ok())
    {
        tessera_ui_tables::macos::set_text_scale_percent(percent);
    }
    // The shot is one moment: the pictures show their settled frame, not whichever frame of the
    // arrival loop the window server catches (a window still arriving overlaps its neighbours).
    tessera_ui_macos::set_reduce_motion_for_test(Some(
        std::env::var_os("TESSERA_PREVIEW_MOTION").is_none(),
    ));
    // The language the capture asked for; the model, every window and the exports speak it.
    let tag =
        std::env::var("TESSERA_LANG").unwrap_or_else(|_| tessera_i18n::FALLBACK_LOCALE.to_owned());
    let localizer = Localizer::with_locale(&tag);
    let locale = localizer.locale();
    // The state of the capture table the run asked for, if any (`list` prints them all).
    let state = std::env::var("TESSERA_PREVIEW_STATE").ok().map(|name| {
        capture::find(&name).unwrap_or_else(|| {
            for state in capture::all() {
                println!("{}", state.name);
            }
            std::process::exit(if name == "list" { 0 } else { 2 });
        })
    });
    // The edits are refused unless the run (or the state) confirms them.
    let mode = match state.map(|state| state.mode) {
        Some(mode) if mode != Mode::Reject => mode,
        _ if std::env::var_os("TESSERA_PREVIEW_ACCEPT").is_some() => Mode::Accept,
        _ => Mode::Reject,
    };
    // The Mac's wiring (backend facts, monitors, unavailable controls, MCP tools) is the one
    // `tessera-app` uses, shared through `macos_preferences_model`.
    let mut model =
        tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model(&localizer);
    tessera_ui::preferences::preview_monitors(&mut model);
    // The reference's vertical monitor keeps "Lines" once every monitor has its own layout.
    model.workspace_output_layouts = vec![(
        model.active_workspace,
        "Vertical".to_owned(),
        tessera_core::layout::LayoutId::Row,
    )];
    model.layouts.active_cycle = tessera_core::layout::LayoutId::DEFAULT_CYCLE.to_vec();
    model.about.ui_provider = "AppKit".to_owned();
    model.about.session = tessera_ui::preferences::SessionKind::MacosAqua { major: 27 };
    // The reference captures of the Spacing page have margins on: 10 pt between windows,
    // 12 pt from the screen edges.
    model.general.window_margins = true;
    model.general.window_margin_size = 10;
    model.general.screen_padding = tessera_ui::preferences::Margins {
        top: 12,
        right: 12,
        bottom: 12,
        left: 12,
    };
    model.about.language = tessera_i18n::language_name(locale);
    // Rules that float, which a Mac keeps: the app by its bundle id, with or without a title.
    let toolbox = if tag.starts_with("en") {
        "^Toolbox"
    } else {
        "^Caixa de ferramentas"
    };
    model.floating.applications = [
        ("com.apple.calculator", Vec::new()),
        ("Gimp", vec![toolbox.to_owned()]),
    ]
    .into_iter()
    .map(
        |(bundle_id, window_titles)| tessera_settings::FloatingBundle {
            bundle_id: bundle_id.to_owned(),
            window_titles,
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    )
    .collect();
    // The Mouse page reference has the two drag options on and the two pointer options off.
    model.mouse.mouse_swaps_windows = true;
    model.mouse.mouse_resizes_windows = true;
    // Moves a window to monitor 3 with R; the default takes Y, since GNOME
    // records the screen with R.
    for chord in model
        .shortcuts
        .command_accelerators
        .get_mut("throw-screen-3")
        .into_iter()
        .chain(
            model
                .shortcuts
                .rows
                .iter_mut()
                .filter(|row| row.action.action_id() == "throw-screen-3")
                .map(|row| &mut row.accelerator),
        )
    {
        if let Some(stem) = chord.strip_suffix(['y', 'Y']) {
            *chord = format!("{stem}r");
        }
    }
    tessera_ui::preferences::capture::reference(&mut model);
    (extension.reference)(&mut model);
    if let Some(state) = state {
        (state.prepare)(&mut model);
    }
    let preferences = Rc::new(RefCell::new(model));
    let initial = preferences.borrow().clone();
    let mut seeded = sample_windows(&tag);
    if !preferences.borrow().debug.window_manager_reachable() {
        for row in &mut seeded {
            row.placement = None;
        }
    }
    let windows = Rc::new(RefCell::new(seeded));
    let runtime = Rc::new(AppKitRuntimeAdapter::with_pasteboard(if quiet() {
        PasteboardTarget::Named("app.tesseratiling.Smoke.quiet".to_owned())
    } else {
        PasteboardTarget::General
    }));
    if let Some(width) = std::env::var("TESSERA_PREVIEW_WORK_AREA_WIDTH")
        .ok()
        .and_then(|width| width.parse().ok())
    {
        runtime.set_work_area_width_for_test(Some(width));
    }
    if quiet() {
        // The grant is not read: the ad-hoc signed bundle of a quiet run has none.
        runtime.set_accessibility_probe_for_test(Rc::new(
            tessera_ui::preferences::pages::permission::UnsupportedProbe,
        ));
    }
    runtime.set_sections(extension.sections);
    runtime.configure_preferences(
        initial,
        Rc::new({
            let preferences = Rc::clone(&preferences);
            move || preferences.borrow().clone()
        }),
        Rc::new({
            let windows = Rc::clone(&windows);
            move || OpenWindows::Listed(windows.borrow().clone())
        }),
        Some(Rc::new(ScriptedPicker {
            runtime: Rc::downgrade(&runtime),
            lang: tag.clone(),
        })),
        Rc::new(move |change| match (change, mode) {
            (PreferencesChange::SetLanguage(choice), _) => {
                let mut model = preferences.borrow_mut();
                model.general.language = choice;
                model.locale = Localizer::with_locale(choice.unwrap_or(locale)).locale();
                Ok(())
            }
            (change, Mode::Accept) => {
                // A confirmed move puts the window on its area or monitor, as the session would list it.
                match &change {
                    PreferencesChange::MoveWindowToMonitor { window, output } => {
                        windows
                            .borrow_mut()
                            .iter_mut()
                            .filter_map(|row| row.placement.as_mut())
                            .filter(|placement| placement.window == *window)
                            .for_each(|placement| placement.output = Some(*output));
                    }
                    PreferencesChange::MoveWindowToArea { window, area } => {
                        windows
                            .borrow_mut()
                            .iter_mut()
                            .filter(|row| {
                                row.placement.as_ref().is_some_and(|p| p.window == *window)
                            })
                            .for_each(|row| {
                                if let Some(placement) = row.placement.as_mut() {
                                    placement.area = *area;
                                }
                                row.workspace = Some(*area);
                            });
                    }
                    _ => {}
                }
                capture::keep(&mut preferences.borrow_mut(), &change);
                Ok(())
            }
            (_, Mode::NotSaved) => Err(ChangeFailure::NotSaved {
                message: preferences
                    .borrow()
                    .localizer()
                    .text("ui-feedback-not-saved"),
                detail: "TESSERA_PREVIEW_STATE: the write is refused on purpose".to_owned(),
            }),
            (_, Mode::Reject) => Err(ChangeFailure::Rejected(
                preferences
                    .borrow()
                    .localizer()
                    .text("ui-preferences-mcp-mode-read-only"),
            )),
        }),
    );
    runtime.once_after(
        Duration::ZERO,
        Box::new({
            let runtime = Rc::clone(&runtime);
            move || {
                if let Some(mtm) = MainThreadMarker::new() {
                    force_appearance(mtm);
                }
                let page = std::env::var("TESSERA_PREVIEW_PAGE")
                    .ok()
                    .and_then(|id| SectionId::all().iter().copied().find(|s| s.id() == id));
                match (state, page) {
                    (Some(state), _) => runtime.activate_action(&state.action()),
                    (None, Some(section)) => {
                        runtime.activate_action(&preferences_page_action(section));
                    }
                    (None, None) => runtime.activate_action(PREFERENCES_ACTION),
                }
                runtime.once_after(
                    Duration::from_millis(300),
                    Box::new(|| {
                        if let Ok(window) = window_of(None) {
                            resize_from_env(&window);
                            pin_size(&window);
                        }
                    }),
                );
                if let Some(state) = state {
                    reach_state(&runtime, locale, state);
                } else if std::env::var_os("TESSERA_PREVIEW_WID").is_some() {
                    let later = Rc::clone(&runtime);
                    runtime.once_after(
                        Duration::from_secs(1),
                        Box::new(move || {
                            // A page switch from the opened page scrolled to its end.
                            let targets: Vec<_> = std::env::var("TESSERA_PREVIEW_SWITCH_TO")
                                .iter()
                                .flat_map(|ids| ids.split(','))
                                .filter_map(SectionId::from_id)
                                .collect();
                            let mut targets = targets.into_iter();
                            let first = targets.next();
                            for (at, target) in targets.enumerate() {
                                let next = Rc::clone(&later);
                                later.once_after(
                                    Duration::from_secs(5 * (at as u64 + 1)),
                                    Box::new(move || {
                                        next.activate_action(&preferences_page_action(target));
                                    }),
                                );
                            }
                            if let Some(target) = first {
                                if let Some(content) =
                                    window_of(None).ok().and_then(|window| window.contentView())
                                {
                                    probe_scroll(&content, Some(f64::MAX));
                                }
                                later.activate_action(&preferences_page_action(target));
                            }
                            focus_for_capture(None);
                            later.once_after(
                                Duration::from_millis(400),
                                Box::new(|| hand_over_or_exit("page", None)),
                            );
                        }),
                    );
                }
            }
        }),
    );
    if std::env::var_os("TESSERA_PREVIEW_SLOTS").is_some() {
        log_slots(Rc::clone(&runtime), Default::default());
    }
    runtime.run(&[]);
}
