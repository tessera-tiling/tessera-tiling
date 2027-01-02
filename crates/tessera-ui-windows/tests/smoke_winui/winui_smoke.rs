// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 preferences window as the provider opens it. The "Preferences"
//! action opens the WinUI window when the `ui-style` the snapshot carries names
//! it, its close box hides it for the tray lifecycle (`SW_HIDE`), and the action
//! shows it again behind the notification area. Needs a Windows desktop
//! session. Off Windows this file is empty (UNRUN).

use crate::common;

use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    has_named_element, named_condition, named_element, named_toggle, process_window, pump_messages,
    toggle_named_switch, wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::sections::page_description_id;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, PreferencesWindowPolicy,
};
use tessera_ui::toolkit::layout::Size;
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::Accessibility::{
    ToggleState_On, TreeScope_Descendants, UIA_TogglePatternId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LWIN, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, IsWindow, IsWindowVisible,
    IsZoomed, MINMAXINFO, PostMessageW, SC_MAXIMIZE, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SW_SHOWMAXIMIZED, SendMessageTimeoutW, SendMessageW, SetForegroundWindow, WINDOWPLACEMENT,
    WM_CLOSE, WM_GETMINMAXINFO, WM_NULL, WM_SYSCOMMAND, WS_MAXIMIZEBOX, WS_THICKFRAME,
};

/// The first start loads the XAML runtime before the window shows.
const APPEAR: Duration = Duration::from_secs(30);
const HIDE: Duration = Duration::from_secs(10);
const SHOW: Duration = Duration::from_secs(10);

/// The window keeps the core's frame: the fixed width of `WindowSpec::PREFERENCES.fit(work
/// area)`, no maximize box, no maximize from the system menu or Win+Up, and a height that still
/// resizes. All of it measured on the live window, after its queued work ran.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_provider_action_opens_the_winui_window_and_close_keeps_the_process_alive() {
    let _live = crate::common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.tiling_enabled = true;
    let held_model = model.clone();
    // The session confirms the switch's edit: the snapshot follows it, so the window redraws
    // from the model the change answered with.
    let held = Rc::new(std::cell::RefCell::new(model.clone()));
    let confirmed = Rc::clone(&held);
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            if let PreferencesChange::SetTilingEnabled(on) = change {
                confirmed.borrow_mut().tiling_enabled = on;
            }
            Ok(())
        }),
    );

    adapter.activate_action(PREFERENCES_ACTION);
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    let switch_name = localizer.text("ui-header-tiling-switch");
    assert!(
        wait_until(APPEAR, || has_core_shell_switch(window, &switch_name)
            .then_some(()))
        .is_some(),
        "the core shell's organization switch must be a UI Automation toggle named by the catalog"
    );
    // The status line and the switch share one row in the title bar, and
    // toggling the switch redraws both from the model the session answered with.
    let on_text = localizer.text("ui-header-tiling-on");
    let off_text = localizer.text("ui-header-tiling-off");
    assert!(
        wait_until(APPEAR, || has_named_element(window, &on_text).then_some(())).is_some(),
        "the status line says organization is on"
    );
    assert!(
        switch_shares_row_with(window, &switch_name, &on_text),
        "the switch and the status line sit on one row in the title bar"
    );
    assert_eq!(switch_is_on(window, &switch_name), Some(true));
    assert!(
        toggle_named_switch(window, &switch_name),
        "the core shell's switch toggles through UI Automation"
    );
    assert!(
        wait_until(APPEAR, || has_named_element(window, &off_text)
            .then_some(()))
        .is_some(),
        "the status line redraws from the returned model after the toggle"
    );
    assert!(
        wait_until(APPEAR, || (!has_named_element(window, &on_text))
            .then_some(()))
        .is_some(),
        "the old status line is gone after the toggle"
    );
    assert_eq!(
        switch_is_on(window, &switch_name),
        Some(false),
        "the switch redraws from the returned model"
    );
    // The description of a page comes from the core's page head only.
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let description = localizer.text(page_description_id(SectionId::Application, &held_model));
    let _ = wait_until(APPEAR, || {
        has_named_element(window, &description).then_some(())
    });
    assert_eq!(
        named_element_count(window, &description),
        1,
        "the page description reaches the screen once"
    );
    let (work, frame) = (monitor_work_area(window), visible_frame(window));
    assert!(
        frame.left >= work.left
            && frame.top >= work.top
            && frame.right <= work.right
            && frame.bottom <= work.bottom,
        "the window {frame:?} opens inside the work area {work:?}, clear of the taskbar"
    );
    let fixed_width = expected_frame_width(window);
    assert!(
        wait_until(APPEAR, || (visible_width(window) == fixed_width)
            .then_some(()))
        .is_some(),
        "the visible frame takes the width of WindowSpec::PREFERENCES.fit(work area)"
    );
    assert_eq!(
        window_style(window) & WS_MAXIMIZEBOX.0 as isize,
        0,
        "the title bar offers no maximize box"
    );
    assert_ne!(
        window_style(window) & WS_THICKFRAME.0 as isize,
        0,
        "the frame still resizes the height"
    );
    let tracks = track_sizes(window);
    assert_eq!(
        tracks.ptMinTrackSize.x, tracks.ptMaxTrackSize.x,
        "the reader's resize cannot change the width"
    );
    assert_eq!(
        tracks.ptMaxTrackSize.x,
        fixed_width + shadow_width(window),
        "the width the resize stops at leaves the visible frame at the core's fitted width"
    );
    assert!(
        tracks.ptMaxTrackSize.y > tracks.ptMinTrackSize.y,
        "the height stays free between the core's least and the work area"
    );

    let before = outer_rect(window);
    // SAFETY: `window` is the live window under test; the command is the one the system menu
    // sends, delivered synchronously.
    unsafe {
        SendMessageW(
            window,
            WM_SYSCOMMAND,
            Some(WPARAM(SC_MAXIMIZE as usize)),
            Some(LPARAM(0)),
        )
    };
    drain(window);
    assert!(!is_zoomed(window), "SC_MAXIMIZE is ignored");
    assert_eq!(
        outer_rect(window),
        before,
        "SC_MAXIMIZE leaves the rectangle alone"
    );
    assert_eq!(
        visible_width(window),
        fixed_width,
        "the maximize command leaves the visible frame width alone"
    );
    // Win+Up is what the keyboard sends for the same command.
    // SAFETY: plain foreground request for the live window under test.
    let _ = unsafe { SetForegroundWindow(window) };
    send_win_up();
    std::thread::sleep(Duration::from_millis(800));
    pump_messages();
    drain(window);
    assert!(!is_zoomed(window), "Win+Up does not maximize");
    assert_eq!(
        outer_rect(window),
        before,
        "Win+Up leaves the rectangle alone"
    );
    let mut placement = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: `placement` is a valid out-structure with `length` set.
    unsafe { GetWindowPlacement(window, &mut placement) }.expect("the placement is readable");
    assert_ne!(
        placement.showCmd, SW_SHOWMAXIMIZED.0 as u32,
        "the window is not in the maximized state"
    );

    // SAFETY: `window` is the live window this test just found; the message is
    // its close box.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close reaches the window");
    assert!(
        wait_until(HIDE, || {
            // SAFETY: plain visibility query on the window under test.
            (!unsafe { IsWindowVisible(window) }.as_bool()).then_some(())
        })
        .is_some(),
        "the close box hides the window"
    );
    // SAFETY: plain liveness query on the window under test.
    let alive = unsafe { IsWindow(Some(window)) }.as_bool();
    assert!(alive, "the window survives the close behind the tray");

    adapter.activate_action(PREFERENCES_ACTION);
    assert!(
        wait_until(SHOW, || {
            // SAFETY: plain visibility query on the window under test.
            unsafe { IsWindowVisible(window) }.as_bool().then_some(())
        })
        .is_some(),
        "the action shows the hidden window again: the run behind the tray is alive"
    );
}

/// The core shell's switch: a toggle whose accessible name is the catalog's own, not any
/// toggle the pages happen to hold.
fn has_core_shell_switch(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let condition = named_condition(automation, name)?;
            let elements = root.FindAll(TreeScope_Descendants, &condition)?;
            for index in 0..elements.Length()? {
                if elements
                    .GetElement(index)?
                    .GetCurrentPattern(UIA_TogglePatternId)
                    .is_ok()
                {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

/// How many elements carry the exact accessible name `name`.
fn named_element_count(window: HWND, name: &str) -> i32 {
    with_uia(window, |automation, root| {
        // SAFETY: plain query over the live UI Automation tree.
        unsafe {
            let condition = named_condition(automation, name)?;
            root.FindAll(TreeScope_Descendants, &condition)?.Length()
        }
    })
    .unwrap_or(0)
}

/// The window's outer rectangle as `(left, top, right, bottom)`.
fn outer_rect(window: HWND) -> (i32, i32, i32, i32) {
    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid out-rectangle for the live window under test.
    unsafe { GetWindowRect(window, &mut rect) }.expect("the window rectangle is readable");
    (rect.left, rect.top, rect.right, rect.bottom)
}

fn is_zoomed(window: HWND) -> bool {
    // SAFETY: plain state query about the window under test.
    unsafe { IsZoomed(window) }.as_bool()
}

/// Types Win+Up into the foreground window.
fn send_win_up() {
    let key = |code: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                ..Default::default()
            },
        },
    };
    let inputs = [
        key(VK_LWIN, false),
        key(VK_UP, false),
        key(VK_UP, true),
        key(VK_LWIN, true),
    ];
    // SAFETY: `inputs` are fully initialized keyboard events.
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

/// The on/off state of the switch named `name`; `None` when it is not found.
fn switch_is_on(window: HWND, name: &str) -> Option<bool> {
    with_uia(window, |automation, root| {
        // SAFETY: plain state query about the live switch under test.
        Ok(
            unsafe { named_toggle(automation, root, name)?.CurrentToggleState()? }
                == ToggleState_On,
        )
    })
}

/// Whether the switch and the status line sit on one row: their rectangles overlap vertically.
fn switch_shares_row_with(window: HWND, switch: &str, line: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: plain rectangle queries about the live elements under test.
        unsafe {
            let switch_rect =
                named_element(automation, root, switch)?.CurrentBoundingRectangle()?;
            let line_rect = named_element(automation, root, line)?.CurrentBoundingRectangle()?;
            Ok(switch_rect.top < line_rect.bottom && line_rect.top < switch_rect.bottom)
        }
    })
    .unwrap_or(false)
}

/// The DPI the window draws at, at the provider's own floor.
fn window_dpi(window: HWND) -> u32 {
    // SAFETY: plain query about the live window under test.
    unsafe { GetDpiForWindow(window) }.max(96)
}

/// The work area of the monitor that holds `window`, in physical pixels.
fn monitor_work_area(window: HWND) -> RECT {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with `cbSize` set.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    // SAFETY: `info` is the valid out-pointer filled from the window's monitor.
    let reported = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    assert!(reported, "the window's monitor reports its work area");
    info.rcWork
}

/// The work area of the monitor that holds `window`, in logical pixels.
fn work_area(window: HWND, dpi: u32) -> Size {
    let work = monitor_work_area(window);
    Size {
        width: logical(work.right - work.left, dpi),
        height: logical(work.bottom - work.top, dpi),
    }
}

/// The visible frame width the core's policy asks for on this monitor.
fn expected_frame_width(window: HWND) -> i32 {
    let dpi = window_dpi(window);
    let policy = PreferencesWindowPolicy::for_work_area(work_area(window, dpi));
    physical(policy.fixed_width, dpi)
}

/// The live visible frame: what the reader sees, without the drop shadow.
fn visible_frame(window: HWND) -> RECT {
    let mut frame = RECT::default();
    // SAFETY: `frame` is a valid out-structure for the DWM bounds.
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .expect("the visible frame is readable");
    frame
}

/// The width of the live visible frame.
fn visible_width(window: HWND) -> i32 {
    let frame = visible_frame(window);
    frame.right - frame.left
}

/// The drop shadow the outer rectangle adds to the visible frame.
fn shadow_width(window: HWND) -> i32 {
    let mut outer = RECT::default();
    // SAFETY: `outer` is a valid out-rectangle for the live window under test.
    unsafe { GetWindowRect(window, &mut outer) }.expect("the window rectangle is readable");
    (outer.right - outer.left) - visible_width(window)
}

/// The window's current style bits.
fn window_style(window: HWND) -> isize {
    // SAFETY: plain style query about the live window under test.
    unsafe { GetWindowLongPtrW(window, GWL_STYLE) }
}

/// The sizes the reader's resize obeys, answered by the window's own procedure.
fn track_sizes(window: HWND) -> MINMAXINFO {
    let mut info = MINMAXINFO::default();
    // SAFETY: `info` is a valid out-structure for the window's answer.
    unsafe {
        SendMessageW(
            window,
            WM_GETMINMAXINFO,
            None,
            Some(LPARAM((&raw mut info) as isize)),
        )
    };
    info
}

/// Waits for the queued messages to be handled: a sent message is answered only after the posted
/// ones in front of it.
fn drain(window: HWND) {
    // SAFETY: plain barrier message to the live window under test.
    let _ = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_BLOCK | SMTO_ABORTIFHUNG,
            5000,
            None,
        )
    };
}

/// `dips` in physical pixels at `dpi`, rounded.
fn physical(dips: u32, dpi: u32) -> i32 {
    i32::try_from((i64::from(dips) * i64::from(dpi) + 48) / 96).unwrap_or(i32::MAX)
}

/// `pixels` in logical pixels at `dpi`, rounded.
fn logical(pixels: i32, dpi: u32) -> u32 {
    u32::try_from((i64::from(pixels.max(0)) * 96 + i64::from(dpi) / 2) / i64::from(dpi))
        .unwrap_or(0)
}
