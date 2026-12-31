// SPDX-License-Identifier: GPL-3.0-or-later
//! The new pages at the redesign's minimum width (1120 logical px, `WINDOW_WIDTH`) in the
//! longest catalogs, German and Russian: nothing scrolls sideways and no shown label is
//! pushed out of the window. Windows are per section, so each one is activated, sized and
//! checked in turn.
#![cfg(windows)]

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Accessibility::{
    IUIAutomationScrollPattern, TreeScope_Descendants, UIA_ScrollPatternId, UIA_TextControlTypeId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, PostMessageW, SWP_ASYNCWINDOWPOS, SWP_NOMOVE, SWP_NOZORDER,
    SetWindowPos, WM_CLOSE,
};
use windows::core::Interface;

mod common;

use common::uia::{largest_live_named, process_window, wait_until, with_uia};

/// The redesign's minimum width (`WINDOW_WIDTH` in `tessera-ui/src/preferences.rs`).
const WIDTH: i32 = 1120;
/// The compact layout's width (680 logical px or less).
const NARROW_WIDTH: i32 = 680;
/// A width with room to spare beside the page description: every part takes what it asks for.
const ROOMY_WIDTH: i32 = 2000;
const HEIGHT: i32 = 900;
const APPEAR: Duration = Duration::from_secs(30);
/// Physical pixels of slack at each edge (borders, subpixel layout).
const TOLERANCE: i32 = 4;

#[test]
fn drag_modifier_keys_share_a_line_at_430_pixels() {
    drag_modifier_keys_share_a_line("en");
}

#[test]
fn german_drag_modifier_keys_share_a_line_at_430_pixels() {
    drag_modifier_keys_share_a_line("de");
}
#[test]
fn four_drag_modifier_keys_remain_visible_at_430_pixels() {
    let _restore = common::work_area::narrow_work_area();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let names = [
        localizer.text(tessera_i18n::ids::UI_KEY_CTRL),
        localizer.text(tessera_i18n::ids::UI_KEY_ALT),
        localizer.text(tessera_i18n::ids::UI_KEY_SHIFT),
        localizer.text(tessera_i18n::ids::UI_KEY_WIN),
    ];
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.general.terms.modifier_names = tessera_ui::preferences::ModifierNames::Win;
    model.shortcuts.modifier_groups[0] = Some(
        ["control", "option", "shift", "command"]
            .map(str::to_owned)
            .into(),
    );
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Mouse));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    size_window(window, 430);
    let rects = wait_until(APPEAR, || {
        with_uia(window, |automation, root| {
            // SAFETY: UI Automation reads this test's live window.
            unsafe {
                let mut rects = Vec::new();
                for name in &names {
                    let rect =
                        largest_live_named(automation, root, name)?.CurrentBoundingRectangle()?;
                    if rect.right <= rect.left {
                        return Ok(None);
                    }
                    rects.push(rect);
                }
                Ok(Some(rects))
            }
        })
        .flatten()
    })
    .expect("all four modifier keys are visible");
    eprintln!("four modifier key bounds: {rects:?}");
    assert!(
        rects
            .windows(2)
            .all(|pair| pair[1].top + TOLERANCE >= pair[0].top)
    );
    // SAFETY: this asks the test's own window to close.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
}

fn drag_modifier_keys_share_a_line(locale: &str) {
    let _restore = common::work_area::narrow_work_area();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale(locale);
    let names = [
        localizer.text(tessera_i18n::ids::UI_KEY_ALT),
        "+".to_owned(),
        localizer.text(tessera_i18n::ids::UI_KEY_SHIFT),
    ];
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Mouse));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    size_window(window, 430);
    wait_until(APPEAR, || {
        let content = content_rect(window)?;
        ((common::uia::dip(window, content.right - content.left) - 430.0).abs() <= 4.0)
            .then_some(())
    })
    .expect("the window reaches 430 logical pixels");
    let mut last = None;
    let rects = wait_until(APPEAR, || {
        let rects = with_uia(window, |automation, root| {
            // SAFETY: these are reads of the live UI Automation tree.
            unsafe {
                Ok(names.each_ref().map(|name| {
                    largest_live_named(automation, root, name)
                        .and_then(|element| element.CurrentBoundingRectangle())
                        .unwrap_or_default()
                }))
            }
        })?;
        let settled = last == Some(rects) && rects.iter().any(|r| r.right > r.left);
        last = Some(rects);
        settled.then_some(rects)
    })
    .unwrap_or_else(|| {
        let names = with_uia(window, |automation, root| {
            // SAFETY: read the live automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut names = Vec::new();
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    names.push(String::from_utf16_lossy(&element.CurrentName()?));
                }
                Ok(names)
            }
        });
        panic!("the drag modifier keys do not settle: {names:?}");
    });
    with_uia(window, |automation, root| {
        // SAFETY: UI Automation only reads this test window's live elements.
        unsafe {
            let walker = automation.RawViewWalker()?;
            for name in &names {
                let mut element = largest_live_named(automation, root, name)?;
                for depth in 0..4 {
                    let rect = element.CurrentBoundingRectangle()?;
                    eprintln!(
                        "{locale} {name:?} depth={depth} class={:?} bounds={rect:?} width={}",
                        element.CurrentClassName()?,
                        rect.right - rect.left
                    );
                    match walker.GetParentElement(&element) {
                        Ok(parent) => element = parent,
                        Err(_) => break,
                    }
                }
            }
            Ok(())
        }
    })
    .expect("read key cap ancestors");
    // SAFETY: this asks the test's own window to close.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    eprintln!(
        "key bounds: {rects:?}; widths: {:?}; gaps: {:?}",
        rects.map(|r| r.right - r.left),
        [
            rects[1].left - rects[0].right,
            rects[2].left - rects[1].right
        ]
    );
    assert!(
        rects.iter().all(|r| r.right > r.left),
        "modifier keys clipped: {rects:?}"
    );
    assert!(
        rects[1..]
            .iter()
            .all(|rect| (rects[0].top - rect.top).abs() <= TOLERANCE),
        "modifier keys wrap: {rects:?}"
    );
}

#[test]
fn the_new_pages_fit_at_the_minimum_width_in_the_longest_locale() {
    fit(
        &["de", "ru"],
        &[WIDTH],
        &[
            SectionId::Session,
            SectionId::Rules,
            SectionId::Layouts,
            SectionId::Shortcuts,
            SectionId::About,
        ],
    );
}

/// The page header action in German: the page description wraps at its measure and must not
/// squeeze the Shortcuts "Spickzettel" button beside it. At the minimum width the button is as
/// wide as when the window has room to spare, and it ends inside the window.
#[test]
fn the_page_header_action_keeps_its_width_at_the_minimum_width_in_german() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("de");
    let name = localizer.text(tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET);
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    let button = |width: i32| {
        size_window(window, width);
        // The layout has settled after the resize once two consecutive reads agree.
        let mut last = None;
        wait_until(APPEAR, || {
            let rect = with_uia(window, |automation, root| {
                // SAFETY: plain reads of the live UI Automation tree.
                unsafe {
                    let rect =
                        largest_live_named(automation, root, &name)?.CurrentBoundingRectangle()?;
                    Ok((rect.right > rect.left).then_some(rect))
                }
            })
            .flatten();
            let settled = rect.is_some() && rect == last;
            last = rect;
            settled.then_some(rect).flatten()
        })
    };
    let roomy = button(ROOMY_WIDTH).expect("the header action shows with room to spare");
    let tight = button(WIDTH);
    let content = content_rect(window).expect("the window has a client area");
    // SAFETY: `window` is live and WM_CLOSE only asks it to close.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    let tight = tight.unwrap_or_default();
    assert!(
        (tight.right - tight.left) >= (roomy.right - roomy.left) - TOLERANCE
            && tight.right <= content.right + TOLERANCE,
        "{name:?} at [{}, {}] is narrower than its {} px with room, or ends past the window at {}",
        tight.left,
        tight.right,
        roomy.right - roomy.left,
        content.right
    );
}

/// The first window in German: its visible frame stands inside the work area of its monitor, no
/// label is cut, and the login choice and both buttons are whole in it. It holds on any work area;
/// the printed line says on which one it was read.
#[test]
fn the_first_window_stands_in_its_work_area_in_german() {
    use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };

    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("de");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.welcome = Some(tessera_ui::preferences::Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    });
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(tessera_ui::PREFERENCES_ACTION);
    let window = wait_until(APPEAR, process_window).expect("the first window appears");

    let places = || {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut frame = RECT::default();
        // SAFETY: plain queries about the live window into valid out-structures of the sizes given.
        unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                &mut info,
            )
            .ok()
            .ok()?;
            DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut frame).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .ok()?;
        }
        Some((info.rcWork, frame))
    };
    let faults = || {
        let Some((work, frame)) = places() else {
            return vec!["the window has no frame or no monitor".to_owned()];
        };
        let mut faults = match page_faults(window) {
            Some((labels, faults)) if labels > 0 => faults,
            _ => vec!["the window showed no label in UI Automation".to_owned()],
        };
        let inside = |part: RECT, room: RECT| {
            part.left >= room.left
                && part.top >= room.top
                && part.right <= room.right
                && part.bottom <= room.bottom
        };
        if !inside(frame, work) {
            faults.push(format!("{frame:?} stands outside the work area {work:?}"));
        }
        for key in ["ui-welcome-login", "ui-welcome-later", "ui-welcome-arrange"] {
            let name = localizer.text(key);
            let part = with_uia(window, |automation, root| {
                // SAFETY: read the live control's screen bounds.
                unsafe { largest_live_named(automation, root, &name)?.CurrentBoundingRectangle() }
            });
            if !part.is_some_and(|part| part.bottom > part.top && inside(part, frame)) {
                faults.push(format!("{name:?} is not whole in {frame:?}: {part:?}"));
            }
        }
        faults
    };
    if wait_until(APPEAR, || faults().is_empty().then_some(())).is_none() {
        let faults = faults();
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
    let (work, frame) = places().expect("the window has a frame");
    println!(
        "first window de: work area {}x{}, frame {frame:?} in {work:?}",
        work.right - work.left,
        work.bottom - work.top
    );
}

/// Every section in Japanese, whose glyphs are wide and wrap anywhere, at the minimum width and
/// at the narrow width of the compact layout: no label is cut and nothing scrolls sideways.
/// The window refuses a width below its minimum, so the narrow pass measures what it allows.
#[test]
fn every_page_fits_in_japanese_at_the_narrow_and_the_minimum_width() {
    fit(&["ja"], &[NARROW_WIDTH, WIDTH], SectionId::all());
}

fn fit(locales: &[&str], widths: &[i32], sections: &[SectionId]) {
    for locale in locales {
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale(locale);
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        for &width in widths {
            for &section in sections {
                adapter.activate_action(&preferences_page_action(section));
                let window =
                    wait_until(APPEAR, process_window).expect("the preferences window appears");
                size_window(window, width);
                let settled = wait_until(APPEAR, || match page_faults(window) {
                    Some((labels, faults)) if labels > 0 && faults.is_empty() => Some(()),
                    _ => None,
                });
                if settled.is_none() {
                    let faults = match page_faults(window) {
                        Some((labels, faults)) if labels > 0 => faults,
                        _ => vec!["the page showed no label in UI Automation".into()],
                    }
                    .into_iter()
                    .map(|fault| format!("{locale} {width}px {section:?} {fault}"))
                    .collect::<Vec<_>>();
                    assert!(faults.is_empty(), "{}", faults.join("\n"));
                }
                // Windows are per section: close this one so the next wait sees the next window.
                // SAFETY: `window` is live and WM_CLOSE only asks it to close.
                unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                    .expect("the close is posted");
                wait_until(APPEAR, || (process_window() != Some(window)).then_some(()))
                    .expect("the closed preferences window goes away");
            }
        }
    }
}

/// Sizes the window to `width`×`HEIGHT` logical pixels at the window's own DPI. The request is
/// posted, not sent: the window lives on the WinUI thread, and a send waits on that thread with
/// no bound. It returns once the frame moves, or after a short wait when the window refuses
/// the width.
fn size_window(window: HWND, width: i32) {
    // SAFETY: `window` is the live window this test drives.
    let dpi = unsafe { GetDpiForWindow(window) } as i32;
    let frame = || {
        let mut rect = RECT::default();
        // SAFETY: `window` is live and `rect` is a valid out-pointer.
        unsafe { GetWindowRect(window, &raw mut rect) }.ok()?;
        Some(rect)
    };
    let before = frame();
    // SAFETY: `window` is live; the flags keep the position and z-order as they are and only
    // post the change to the window's thread.
    let _ = unsafe {
        SetWindowPos(
            window,
            None,
            0,
            0,
            width * dpi / 96,
            HEIGHT * dpi / 96,
            SWP_NOMOVE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        )
    };
    // The window takes the size on its own thread; a width it refuses leaves it as it was.
    let _ = wait_until(Duration::from_secs(2), || (frame() != before).then_some(()));
}

/// The window's content rectangle in screen coordinates.
fn content_rect(window: HWND) -> Option<RECT> {
    let mut client = RECT::default();
    // SAFETY: `window` is live and `client` is a valid out-pointer.
    unsafe { GetClientRect(window, &mut client) }.ok()?;
    let mut origin = POINT::default();
    // SAFETY: `window` is live and `origin` is a valid out-pointer.
    if !unsafe { ClientToScreen(window, &raw mut origin) }.as_bool() {
        return None;
    }
    Some(RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + client.right,
        bottom: origin.y + client.bottom,
    })
}

/// The page's label count and fit faults; `None` while the COM probe cannot run. A fault
/// names the element and what it violates.
fn page_faults(window: HWND) -> Option<(usize, Vec<String>)> {
    let content = content_rect(window)?;
    with_uia(window, |automation, root| {
        // SAFETY: the automation objects are live for this probe and every call here
        // only reads the UIA tree.
        unsafe {
            let elements =
                root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut faults = Vec::new();
            let mut labels = 0;
            for index in 0..elements.Length()? {
                let element = elements.GetElement(index)?;
                if let Ok(pattern) = element.GetCurrentPattern(UIA_ScrollPatternId)
                    && let Ok(scroll) = pattern.cast::<IUIAutomationScrollPattern>()
                    && scroll.CurrentHorizontallyScrollable()?.as_bool()
                {
                    faults.push(format!(
                        "scrolls sideways: {:?}",
                        String::from_utf16_lossy(&element.CurrentName()?)
                    ));
                }
                if element.CurrentControlType()? != UIA_TextControlTypeId {
                    continue;
                }
                let name = String::from_utf16_lossy(&element.CurrentName()?);
                if name.is_empty() {
                    continue;
                }
                let rect = element.CurrentBoundingRectangle()?;
                // An element UIA gives an empty rectangle is not drawn (a collapsed or
                // virtualised row): nothing of it can be cut.
                if rect.right <= rect.left {
                    continue;
                }
                labels += 1;
                if rect.left < content.left - TOLERANCE || rect.right > content.right + TOLERANCE {
                    faults.push(format!(
                        "clipped label {name:?} at [{}, {}] outside [{}, {}]",
                        rect.left, rect.right, content.left, content.right
                    ));
                }
            }
            Ok((labels, faults))
        }
    })
}

/// Navigation items fill the open pane, with the same native margins in both locales.
/// Keep Layouts active so the Session name only identifies the navigation row.
#[test]
fn the_open_pane_grows_for_the_german_session_name() {
    let row_width = |locale: &str| {
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale(locale);
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
        size_window(window, WIDTH);
        let name = SectionId::Session.title(&localizer);
        let mut last = None;
        let width = wait_until(APPEAR, || {
            let rect = with_uia(window, |automation, root| {
                // SAFETY: read the live navigation item's screen bounds.
                unsafe { largest_live_named(automation, root, &name)?.CurrentBoundingRectangle() }
            })?;
            let settled = last == Some(rect) && rect.right > rect.left;
            last = Some(rect);
            settled.then_some(rect.right - rect.left)
        })
        .expect("the Session navigation row settles");
        // SAFETY: only close the test's own live window.
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .expect("the close is posted");
        wait_until(APPEAR, || (process_window() != Some(window)).then_some(()))
            .expect("the closed preferences window goes away");
        width
    };
    let english = row_width("en");
    let german = row_width("de");
    assert!(
        german > english,
        "Session row in pixels: de={german}, en={english}"
    );
}
