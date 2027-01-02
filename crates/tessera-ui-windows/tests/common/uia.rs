// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows-only UI Automation and message-pump helpers the live-window tests share.
// Each test binary includes this shared module but uses a different subset of it.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, VARIANT_TRUE};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::Variant::{VARIANT, VT_BOOL, VT_BSTR};
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationCondition, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationRangeValuePattern, IUIAutomationScrollPattern, IUIAutomationTogglePattern,
    IUIAutomationValuePattern, PropertyConditionFlags, PropertyConditionFlags_MatchSubstring,
    PropertyConditionFlags_None, ToggleState_On, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_InvokePatternId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsScrollPatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId, UIA_MenuItemControlTypeId, UIA_NamePropertyId,
    UIA_RangeValuePatternId, UIA_ScrollPatternId, UIA_ScrollPatternNoScroll,
    UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, GW_OWNER, GetDesktopWindow, GetWindow, GetWindowThreadProcessId,
    IsWindowVisible, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, TranslateMessage,
};
use windows::core::{BOOL, Interface};

/// How often `wait_until` probes.
pub const POLL: Duration = Duration::from_millis(100);

pub fn wait_until<T>(deadline: Duration, mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + deadline;
    let poll_ms = u32::try_from(POLL.as_millis()).unwrap_or(u32::MAX);
    let mut longest = Duration::ZERO;
    loop {
        pump_messages();
        let started = Instant::now();
        let found = probe();
        longest = longest.max(started.elapsed());
        if found.is_some() {
            return found;
        }
        if Instant::now() >= end {
            // A failed wait says what the process showed: a probe as long as a UI Automation
            // timeout means the window's thread did not answer.
            eprintln!(
                "wait_until gave up after {deadline:?}: longest probe {longest:?}, last UI \
                 Automation error {:?}, windows of this process {:?}",
                LAST_UIA_ERROR.with(|last| *last.borrow()),
                process_windows()
            );
            return None;
        }
        // SAFETY: `pHandles` is None (0 handles), waiting on this thread's input queue up to `POLL`.
        let _ =
            unsafe { MsgWaitForMultipleObjectsEx(None, poll_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    }
}

/// Drains this thread's message queue: the runtime's hidden window lives here, and a
/// preferences change is answered only once its wake message is dispatched.
pub fn pump_messages() {
    let mut message = MSG::default();
    // SAFETY: plain queue drain; `message` is filled by `PeekMessageW` before it is used.
    while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        // SAFETY: `message` was filled by `PeekMessageW`.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Dispatches the messages of this thread for `duration`.
pub fn pump_for(duration: Duration) {
    let end = Instant::now() + duration;
    loop {
        pump_messages();
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        let left = u32::try_from(left.as_millis()).unwrap_or(u32::MAX).max(1);
        // SAFETY: `pHandles` is None (0 handles), waiting on this thread's input queue up to `left`.
        let _ =
            unsafe { MsgWaitForMultipleObjectsEx(None, left, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    }
}

/// `pixels` of the screen as logical pixels at the DPI of `window`. UI Automation measures in
/// physical pixels, and the core declares every length in logical ones.
pub fn dip(window: HWND, pixels: i32) -> f64 {
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    assert_ne!(dpi, 0, "window DPI");
    f64::from(pixels) * 96.0 / f64::from(dpi)
}

/// `dips` logical pixels as physical pixels at the DPI of `window`.
pub fn px(window: HWND, dips: u32) -> i32 {
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    (f64::from(dips) * f64::from(dpi) / 96.0).round() as i32
}

/// Closes `window` as its close box does and waits until this process has no window: the next one
/// opens anew.
pub fn close(window: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    // SAFETY: a message to this process's own window.
    let _ = unsafe {
        PostMessageW(
            Some(window),
            WM_CLOSE,
            Default::default(),
            Default::default(),
        )
    };
    wait_until(Duration::from_secs(30), || {
        process_window().is_none().then_some(())
    });
}

pub fn process_window() -> Option<HWND> {
    super::work_area::heal_stale_work_area();
    let mut found: Option<HWND> = None;
    // SAFETY: the callback only reads what `EnumWindows` passes and stores one handle.
    let _ = unsafe {
        EnumWindows(
            Some(collect_visible_window),
            LPARAM((&raw mut found) as isize),
        )
    };
    found
}

unsafe extern "system" fn collect_visible_window(hwnd: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` carries the `Option<HWND>` of `process_window`, which
    // lives through this call.
    let found = unsafe { &mut *(param.0 as *mut Option<HWND>) };
    // SAFETY: plain queries about `hwnd`, the window being enumerated.
    let ours = unsafe {
        let mut process = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&raw mut process));
        use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, InternalGetWindowText};
        let (mut class, mut title) = ([0u16; 64], [0u16; 32]);
        let class_len = GetClassNameW(hwnd, &mut class).max(0) as usize;
        // Read without a message: another thread of this process may not be pumping.
        let title_len = InternalGetWindowText(hwnd, &mut title).max(0) as usize;
        // The shell's own windows (tray icon host, menu host, message window) are never a page.
        let internal = ["windows-notifyicon", "TransientMenuHost"]
            .contains(&String::from_utf16_lossy(&title[..title_len]).as_str())
            || String::from_utf16_lossy(&class[..class_len]) == "TesseraRuntime";
        process == GetCurrentProcessId()
            && !internal
            && GetWindow(hwnd, GW_OWNER).is_err()
            && IsWindowVisible(hwnd).as_bool()
    };
    if ours {
        *found = Some(hwnd);
        BOOL(0)
    } else {
        BOOL(1)
    }
}

/// Makes `window` the foreground window and answers whether it became one. Windows refuses that to
/// a process without the last user input, so a window that is not in front first gets a tap of Alt,
/// which counts as such input, and a refused try is repeated.
pub fn bring_to_foreground(window: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: reads the foreground window.
    let in_front = || (unsafe { GetForegroundWindow() } == window).then_some(());
    (0..5).any(|_| {
        if in_front().is_none() {
            raise(window);
        }
        wait_until(Duration::from_secs(1), in_front).is_some()
    })
}

/// One try to put `window` in front. This thread joins the input queue of the window in front for
/// the call.
fn raise(window: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_MENU,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, SetForegroundWindow,
    };
    let alt = [Default::default(), KEYEVENTF_KEYUP].map(|flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MENU,
                dwFlags: flags,
                ..Default::default()
            },
        },
    });
    // SAFETY: the events live through the call; the rest are plain thread and window calls. The
    // input queues are attached only for the raise and detached before return.
    unsafe {
        SendInput(&alt, size_of::<INPUT>() as i32);
        let front_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let this_thread = GetCurrentThreadId();
        let attached = front_thread != 0
            && front_thread != this_thread
            && AttachThreadInput(this_thread, front_thread, true).as_bool();
        let _ = BringWindowToTop(window);
        let _ = SetForegroundWindow(window);
        if attached {
            let _ = AttachThreadInput(this_thread, front_thread, false);
        }
    }
}

std::thread_local! {
    /// The last error a UI Automation probe of this thread met, for a failed wait to report.
    static LAST_UIA_ERROR: std::cell::RefCell<Option<windows::core::HRESULT>> =
        const { std::cell::RefCell::new(None) };
}

/// Every top-level window of this process: class, title, visible, owned, and rectangle.
pub fn process_windows() -> Vec<String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetWindowRect, InternalGetWindowText,
    };
    unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: `param` carries the `Vec<String>` of `process_windows`, alive for the call;
        // the rest are plain queries about `hwnd` into local buffers.
        unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&raw mut process));
            if process == GetCurrentProcessId() {
                let (mut class, mut title) = ([0u16; 64], [0u16; 64]);
                let class_len = GetClassNameW(hwnd, &mut class).max(0) as usize;
                let title_len = InternalGetWindowText(hwnd, &mut title).max(0) as usize;
                let mut rect = RECT::default();
                let _ = GetWindowRect(hwnd, &raw mut rect);
                (*(param.0 as *mut Vec<String>)).push(format!(
                    "{:?} {:?} visible={} owned={} ({},{},{},{})",
                    String::from_utf16_lossy(&class[..class_len]),
                    String::from_utf16_lossy(&title[..title_len]),
                    IsWindowVisible(hwnd).as_bool(),
                    GetWindow(hwnd, GW_OWNER).is_ok(),
                    rect.left,
                    rect.top,
                    rect.right,
                    rect.bottom
                ));
            }
        }
        BOOL(1)
    }
    let mut found = Vec::new();
    // SAFETY: `collect` only pushes into `found`, which outlives the enumeration.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM((&raw mut found) as isize)) };
    found
}

/// Runs `probe` on a fresh thread in the multithreaded COM apartment while this thread keeps
/// draining its queue. A UI Automation client in a single-threaded apartment, the one the
/// window under test calls back into, can stall the window's thread until the process hangs.
pub fn on_mta<T>(probe: impl FnOnce() -> T) -> T {
    /// Moves the probe and its answer across the scoped thread.
    struct Handoff<V>(V);
    // SAFETY: the calling thread only drains its own queue until the probe returns, so nothing
    // the probe captures or answers is used by two threads at once.
    unsafe impl<V> Send for Handoff<V> {}
    impl<V> Handoff<V> {
        fn into_inner(self) -> V {
            self.0
        }
    }

    report_single_threaded_caller();
    let job = Handoff(probe);
    let answer = std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
            let probe = job.into_inner();
            // SAFETY: plain apartment initialization of this fresh thread.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
                .ok()
                .expect("a fresh thread joins the multithreaded COM apartment");
            // No `CoUninitialize`: an error or answer may still hold a COM pointer the calling
            // thread releases later, which needs the multithreaded apartment alive.
            Handoff(probe())
        });
        while !worker.is_finished() {
            pump_messages();
            // SAFETY: `pHandles` is None (0 handles), waiting on this thread's input queue.
            let _ =
                unsafe { MsgWaitForMultipleObjectsEx(None, 10, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        }
        worker
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    });
    answer.into_inner()
}

/// Says once per process that a test thread sits in a single-threaded apartment, the reason
/// [`on_mta`] moves UI Automation off it.
fn report_single_threaded_caller() {
    use windows::Win32::System::Com::{APTTYPE, APTTYPE_STA, APTTYPEQUALIFIER, CoGetApartmentType};
    static REPORTED: std::sync::Once = std::sync::Once::new();
    let (mut kind, mut qualifier) = (APTTYPE::default(), APTTYPEQUALIFIER::default());
    // SAFETY: plain query of this thread's apartment into two locals.
    let queried = unsafe { CoGetApartmentType(&raw mut kind, &raw mut qualifier) };
    if queried.is_ok() && kind == APTTYPE_STA {
        REPORTED.call_once(|| {
            eprintln!("UI Automation probes leave a test thread in a single-threaded apartment");
        });
    }
}

/// Runs `probe` over the window's UI Automation tree, from the multithreaded apartment.
pub fn with_uia<T>(
    window: HWND,
    probe: impl FnOnce(&IUIAutomation, &IUIAutomationElement) -> windows::core::Result<T>,
) -> Option<T> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Accessibility::CUIAutomation;

    on_mta(|| {
        // SAFETY: `window` is live and `on_mta` initialized COM on this thread.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            probe(&automation, &root)
        }
    })
    .inspect_err(|error| {
        LAST_UIA_ERROR.with(|last| *last.borrow_mut() = Some(error.code()));
    })
    .ok()
}

/// The condition that matches an element by its exact accessible name.
pub fn named_condition(
    automation: &IUIAutomation,
    name: &str,
) -> windows::core::Result<IUIAutomationCondition> {
    name_condition(automation, name, PropertyConditionFlags_None)
}

fn name_condition(
    automation: &IUIAutomation,
    name: &str,
    flags: PropertyConditionFlags,
) -> windows::core::Result<IUIAutomationCondition> {
    let mut value = VARIANT::default();
    // SAFETY: the zeroed variant is empty; its union is set to the BSTR it owns, as VT_BSTR,
    // and the condition is built over a live automation object.
    unsafe {
        let fields = &mut *value.Anonymous.Anonymous;
        fields.vt = VT_BSTR;
        fields.Anonymous.bstrVal = std::mem::ManuallyDrop::new(windows::core::BSTR::from(name));
        automation.CreatePropertyConditionEx(UIA_NamePropertyId, &value, flags)
    }
}

/// Whether any menu item of the desktop, a flyout of the process included, has a name that
/// contains `part`: a flyout is a window of its own, outside the window's UI Automation tree,
/// and a label of the page with the same words is no menu item.
pub fn desktop_has_menu_item_containing(part: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        let named = name_condition(automation, part, PropertyConditionFlags_MatchSubstring)?;
        // SAFETY: plain query over the live UI Automation tree.
        unsafe {
            let item = automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_MenuItemControlTypeId.0),
            )?;
            root.FindFirst(
                TreeScope_Descendants,
                &automation.CreateAndCondition(&named, &item)?,
            )?
        };
        Ok(true)
    })
    .unwrap_or(false)
}

/// The centre of the on-screen desktop button whose name contains `part`: the notification-area
/// icon the WinUI shell declares with that tooltip. `None` while the shell shows no such button.
pub fn desktop_button_center(part: &str) -> Option<(i32, i32)> {
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        let named = name_condition(automation, part, PropertyConditionFlags_MatchSubstring)?;
        // SAFETY: plain query over the live UI Automation tree.
        unsafe {
            let button = automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ButtonControlTypeId.0),
            )?;
            let found = root.FindFirst(
                TreeScope_Descendants,
                &automation.CreateAndCondition(&named, &button)?,
            )?;
            let rect = found.CurrentBoundingRectangle()?;
            if rect.right <= rect.left || rect.bottom <= rect.top {
                return Err(windows::core::Error::empty());
            }
            Ok(((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2))
        }
    })
}

/// The centre of the notification-area icon whose tooltip contains `tooltip`. Windows 11 keeps a
/// new icon in the hidden-icons flyout, whose buttons are in the tree only while it is open, and
/// closes it with Explorer: when the icon is not on the taskbar the flyout is opened (and left open).
pub fn tray_icon_center(tooltip: &str) -> Option<(i32, i32)> {
    desktop_button_center(tooltip).or_else(|| {
        click_desktop_button("Show Hidden Icons").then_some(())?;
        wait_until(Duration::from_secs(2), || desktop_button_center(tooltip))
    })
}

/// A left click on the on-screen desktop button whose name contains `part`, through the input queue.
/// `false` when no such button is shown.
pub fn click_desktop_button(part: &str) -> bool {
    desktop_button_center(part).is_some_and(|(x, y)| click_at(x, y))
}

/// A left click at the screen point `(x, y)`, through the input queue.
pub fn click_at(x: i32, y: i32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
        SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
    let button = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [button(MOUSEEVENTF_LEFTDOWN), button(MOUSEEVENTF_LEFTUP)];
    // SAFETY: a cursor move to an on-screen point, then a two-event input array of the size passed.
    unsafe { SetCursorPos(x, y).is_ok() && SendInput(&inputs, size_of::<INPUT>() as i32) == 2 }
}

/// The names of every desktop button, in tree order: what a failed look for the tray icon saw.
pub fn desktop_button_names() -> Vec<String> {
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        // SAFETY: plain query over the live UI Automation tree.
        unsafe {
            let button = automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ButtonControlTypeId.0),
            )?;
            let all = root.FindAll(TreeScope_Descendants, &button)?;
            let mut names = Vec::new();
            for index in 0..all.Length()? {
                names.push(String::from_utf16_lossy(
                    &all.GetElement(index)?.CurrentName()?,
                ));
            }
            Ok(names)
        }
    })
    .unwrap_or_default()
}

/// The desktop menu item exactly named `name`: its accessible name and enabled state.
/// A flyout is a window of its own, so the desktop root is the only tree that holds it.
/// `None` when no menu item of that name is on screen.
pub fn desktop_menu_state(name: &str) -> Option<(String, bool)> {
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        let element = menu_item_named(automation, root, name)?;
        // SAFETY: plain state queries over the live UI Automation tree.
        unsafe {
            Ok((
                String::from_utf16_lossy(&element.CurrentName()?),
                element.CurrentIsEnabled()?.as_bool(),
            ))
        }
    })
}

/// Expands the open submenu `name` through UI Automation, so its items join the tree.
pub fn desktop_expand(name: &str) -> bool {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, UIA_ExpandCollapsePatternId,
    };
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        // SAFETY: a live menu, read in one test.
        unsafe {
            menu_item_named(automation, root, name)?
                .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                .cast::<IUIAutomationExpandCollapsePattern>()?
                .Expand()?;
            Ok(())
        }
    })
    .is_some()
}

/// Collapses the expanded submenu `name` again, leaving the top-level items reachable.
pub fn desktop_collapse(name: &str) -> bool {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, UIA_ExpandCollapsePatternId,
    };
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        // SAFETY: a live menu, read in one test.
        unsafe {
            menu_item_named(automation, root, name)?
                .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                .cast::<IUIAutomationExpandCollapsePattern>()?
                .Collapse()?;
            Ok(())
        }
    })
    .is_some()
}

/// Whether the open menu item `name` is the selected member of its single-choice group
/// (a radio item's selection state, or a toggle's on state). `None` when it is missing or
/// has neither pattern.
pub fn desktop_menu_chosen(name: &str) -> Option<bool> {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationLegacyIAccessiblePattern, IUIAutomationSelectionItemPattern,
        UIA_LegacyIAccessiblePatternId,
    };
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        // SAFETY: a live menu, read in one test.
        unsafe {
            let item = match menu_item_named(automation, root, name) {
                Ok(item) => item,
                Err(_) => named_element(automation, root, name)?,
            };
            let selection = item
                .GetCurrentPattern(UIA_SelectionItemPatternId)
                .ok()
                .and_then(|pattern| pattern.cast::<IUIAutomationSelectionItemPattern>().ok());
            let toggle = item
                .GetCurrentPattern(UIA_TogglePatternId)
                .ok()
                .and_then(|pattern| pattern.cast::<IUIAutomationTogglePattern>().ok());
            let legacy = item
                .GetCurrentPattern(UIA_LegacyIAccessiblePatternId)
                .ok()
                .and_then(|pattern| pattern.cast::<IUIAutomationLegacyIAccessiblePattern>().ok());
            eprintln!(
                "PROBE chosen {name:?} control type {} selection {} toggle {} legacy {}",
                item.CurrentControlType()?.0,
                selection.is_some(),
                toggle.is_some(),
                legacy.is_some()
            );
            if let Some(selection) = selection {
                return Ok(selection.CurrentIsSelected()?.as_bool());
            }
            if let Some(toggle) = toggle {
                return Ok(toggle.CurrentToggleState()? == ToggleState_On);
            }
            // STATE_SYSTEM_CHECKED of the legacy accessible state.
            let state = legacy
                .ok_or_else(windows::core::Error::empty)?
                .CurrentState()?;
            eprintln!("PROBE chosen {name:?} legacy state {state:#x}");
            Ok(state & 0x10 != 0)
        }
    })
}

/// Presses the desktop menu item exactly named `name`, including checkable items.
pub fn desktop_invoke(name: &str) -> bool {
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        press_element(&menu_item_named(automation, root, name)?)?;
        Ok(true)
    })
    .unwrap_or(false)
}

/// The desktop menu item exactly named `name`: a label elsewhere with the same words
/// is no menu item.
fn menu_item_named(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> windows::core::Result<IUIAutomationElement> {
    // SAFETY: plain query over the live UI Automation tree.
    unsafe {
        let item = automation.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_MenuItemControlTypeId.0),
        )?;
        root.FindFirst(
            TreeScope_Descendants,
            &automation.CreateAndCondition(&named_condition(automation, name)?, &item)?,
        )
    }
}
/// The element with the exact accessible name `name`.
pub fn named_element(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> windows::core::Result<IUIAutomationElement> {
    // SAFETY: plain query over the live UI Automation tree.
    unsafe {
        let condition = named_condition(automation, name)?;
        root.FindFirst(TreeScope_Descendants, &condition)
    }
}

/// Of the elements exactly named `name`, the biggest one that is on screen and enabled: a row
/// label shares the name of the control it labels, and the control is the larger of the two.
pub fn largest_live_named(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> windows::core::Result<IUIAutomationElement> {
    largest_live(root, &named_condition(automation, name)?)
}

/// Of the buttons exactly named `name`, the biggest one that is on screen and enabled: the
/// button a row label or a caption shares its name with, which can be the smaller of the two.
pub fn largest_live_button(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> windows::core::Result<IUIAutomationElement> {
    let mut kind = VARIANT::default();
    // SAFETY: the zeroed variant is empty; its union is set to the i32 it holds, as VT_I4, and
    // the conditions are built over a live automation object.
    unsafe {
        let fields = &mut *kind.Anonymous.Anonymous;
        fields.vt = windows::Win32::System::Variant::VT_I4;
        fields.Anonymous.lVal = windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId.0;
        let button = automation.CreatePropertyCondition(
            windows::Win32::UI::Accessibility::UIA_ControlTypePropertyId,
            &kind,
        )?;
        let both = automation.CreateAndCondition(&named_condition(automation, name)?, &button)?;
        largest_live(root, &both)
    }
}

fn largest_live(
    root: &IUIAutomationElement,
    condition: &IUIAutomationCondition,
) -> windows::core::Result<IUIAutomationElement> {
    // SAFETY: plain queries over the live UI Automation tree.
    unsafe {
        let found = root.FindAll(TreeScope_Descendants, condition)?;
        let mut best: Option<(i64, IUIAutomationElement)> = None;
        for index in 0..found.Length()? {
            let element = found.GetElement(index)?;
            if element.CurrentIsOffscreen()?.as_bool() || !element.CurrentIsEnabled()?.as_bool() {
                continue;
            }
            let rect = element.CurrentBoundingRectangle()?;
            let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
            if best.as_ref().is_none_or(|(top, _)| area > *top) {
                best = Some((area, element));
            }
        }
        best.map(|(_, element)| element)
            .ok_or_else(windows::core::Error::empty)
    }
}

/// The name, control type and rectangle of every element of the window inside `area`, one per
/// line: what a click inside `area` can reach.
pub fn describe_within(window: HWND, area: windows::Win32::Foundation::RECT) -> String {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let found = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut lines = Vec::new();
            for index in 0..found.Length()? {
                let element = found.GetElement(index)?;
                let rect = element.CurrentBoundingRectangle()?;
                if rect.left >= area.left
                    && rect.right <= area.right
                    && rect.top >= area.top
                    && rect.bottom <= area.bottom
                {
                    lines.push(format!(
                        "{:?} type={} [{},{},{},{}]",
                        element.CurrentName()?.display().to_string(),
                        element.CurrentControlType()?.0,
                        rect.left,
                        rect.top,
                        rect.right,
                        rect.bottom
                    ));
                }
            }
            Ok(lines.join("\n"))
        }
    })
    .unwrap_or_default()
}

/// Every named element of the window with its control type, for a failure message that shows
/// what the tree held instead of the name that was missing.
pub fn tree_dump(window: HWND) -> String {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let started = Instant::now();
            let mut lines = vec![format!("{} elements", all.Length()?)];
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                let name = element.CurrentName()?.display().to_string();
                if !name.is_empty() {
                    lines.push(format!(
                        "{}:{name}{}",
                        element.CurrentControlType()?.0,
                        if element.CurrentIsOffscreen()?.as_bool() {
                            " (offscreen)"
                        } else {
                            ""
                        }
                    ));
                }
            }
            lines.insert(0, format!("walk took {:?}", started.elapsed()));
            Ok(lines.join(" | "))
        }
    })
    .unwrap_or_default()
}

/// Whether an element with the exact accessible name `name` is on screen.
pub fn has_named_element(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, root| {
        named_element(automation, root, name)?;
        Ok(true)
    })
    .unwrap_or(false)
}

/// A `VARIANT_TRUE` boolean variant, the value of a "pattern is available" property condition.
fn true_variant() -> VARIANT {
    let mut available = VARIANT::default();
    // SAFETY: the zeroed variant is empty; its union is set to a plain VT_BOOL.
    unsafe {
        let fields = &mut *available.Anonymous.Anonymous;
        fields.vt = VT_BOOL;
        fields.Anonymous.boolVal = VARIANT_TRUE;
    }
    available
}

/// Scrolls every vertically scrollable element under `root` to its end, as a reader would:
/// content below the window's fold is not realized until then.
pub fn scroll_to_end(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
) -> windows::core::Result<()> {
    scroll_to(automation, root, 100.0)
}

/// Scrolls the page through its extent until `probe` answers: an element outside the view has no
/// geometry, and how much of a page shows depends on the height of the screen.
pub fn scroll_until<T: PartialEq>(
    window: HWND,
    deadline: Duration,
    mut probe: impl FnMut(&IUIAutomation, &IUIAutomationElement) -> windows::core::Result<T>,
) -> Option<T> {
    let mut places = [0.0, 25.0, 50.0, 75.0, 100.0].into_iter().cycle();
    wait_until(deadline, || {
        let place = places.next()?;
        // A page that fits its window has nothing to scroll.
        let _ = with_uia(window, |automation, root| {
            scroll_to(automation, root, place)
        });
        // An element that is still moving has the geometry of the old place.
        wait_until(Duration::from_secs(1), || {
            with_uia(window, |automation, root| {
                let mut arrived = true;
                for view in vertical_views(automation, root)? {
                    // SAFETY: plain read of a live pattern.
                    let now = unsafe { view.CurrentVerticalScrollPercent()? };
                    arrived &= (now - place).abs() < 1.0;
                }
                Ok(arrived)
            })
            .filter(|arrived| *arrived)
        })?;
        // The view reports its new position before the page has stopped moving: the target is at
        // rest when two frames in a row show it at the same place.
        let mut last = with_uia(window, &mut probe)?;
        wait_until(Duration::from_secs(1), || {
            // SAFETY: takes no argument; waits for the frame that is being composed.
            let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
            let now = with_uia(window, &mut probe)?;
            let still = now == last;
            last = now;
            still.then_some(())
        })?;
        Some(last)
    })
}

/// Scrolls every vertically scrollable element under `root` to `percent` of its height.
pub fn scroll_to(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    percent: f64,
) -> windows::core::Result<()> {
    for view in vertical_views(automation, root)? {
        // SAFETY: a scroll through a live pattern.
        unsafe { view.SetScrollPercent(UIA_ScrollPatternNoScroll, percent)? };
    }
    Ok(())
}

/// The scroll pattern of every vertically scrollable element under `root`.
pub fn vertical_views(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
) -> windows::core::Result<Vec<IUIAutomationScrollPattern>> {
    let available = true_variant();
    let mut views = Vec::new();
    // SAFETY: plain queries over the live UI Automation tree; `GetElement` indexes below the
    // `Length` read from the same collection.
    unsafe {
        let scrollable = root.FindAll(
            TreeScope_Descendants,
            &automation
                .CreatePropertyCondition(UIA_IsScrollPatternAvailablePropertyId, &available)?,
        )?;
        for index in 0..scrollable.Length()? {
            let pattern = scrollable
                .GetElement(index)?
                .GetCurrentPattern(UIA_ScrollPatternId)?
                .cast::<IUIAutomationScrollPattern>()?;
            if pattern.CurrentVerticallyScrollable()?.as_bool() {
                views.push(pattern);
            }
        }
    }
    Ok(views)
}

/// The toggle pattern of the element named `name`: a label with the same name does not hide
/// the switch, only an element that offers the pattern counts.
pub fn named_toggle(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> windows::core::Result<IUIAutomationTogglePattern> {
    let available = true_variant();
    // SAFETY: plain query over the live UI Automation tree.
    unsafe {
        let condition = automation.CreateAndCondition(
            &named_condition(automation, name)?,
            &automation
                .CreatePropertyCondition(UIA_IsTogglePatternAvailablePropertyId, &available)?,
        )?;
        root.FindFirst(TreeScope_Descendants, &condition)?
            .GetCurrentPattern(UIA_TogglePatternId)?
            .cast()
    }
}

/// The number control named `name`: the one that offers a range value, not the label or the inner
/// text box of the same name.
pub fn number_element(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> windows::core::Result<IUIAutomationElement> {
    let available = true_variant();
    // SAFETY: plain query over the live UI Automation tree.
    unsafe {
        let condition = automation.CreateAndCondition(
            &named_condition(automation, name)?,
            &automation
                .CreatePropertyCondition(UIA_IsRangeValuePatternAvailablePropertyId, &available)?,
        )?;
        root.FindFirst(TreeScope_Descendants, &condition)
    }
}

/// The box of the stepper of the number `name`, or its button with the sign `sign`: the box has
/// the name of the number, a button its sign as name and the name of the number as help.
pub fn stepper_part(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
    sign: Option<&str>,
) -> windows::core::Result<IUIAutomationElement> {
    let kind = sign.map_or(UIA_EditControlTypeId, |_| UIA_ButtonControlTypeId);
    // SAFETY: plain queries over the live UI Automation tree.
    unsafe {
        let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
        for index in 0..all.Length()? {
            let part = all.GetElement(index)?;
            if part.CurrentControlType()? == kind
                && part.CurrentName()? == *sign.unwrap_or(name)
                && (sign.is_none() || part.CurrentHelpText()? == *name)
            {
                return Ok(part);
            }
        }
    }
    Err(windows::core::Error::empty())
}

/// The number in the box of the stepper `name`.
pub fn stepper_number(window: HWND, name: &str) -> Option<f64> {
    with_uia(window, |automation, root| {
        let part = stepper_part(automation, root, name, None)?;
        // SAFETY: a plain read of the value of a live element.
        let text = unsafe {
            part.GetCurrentPattern(UIA_ValuePatternId)?
                .cast::<IUIAutomationValuePattern>()?
                .CurrentValue()?
        };
        String::from_utf16_lossy(&text)
            .parse()
            .map_err(|_| windows::core::Error::empty())
    })
}

/// Brings the stepper `name` to `value`, which is above its lowest number: writes one less into
/// the box and presses plus, which steps from the text in the box.
pub fn set_stepper(window: HWND, name: &str, value: u32) -> bool {
    with_uia(window, |automation, root| {
        let part = stepper_part(automation, root, name, None)?;
        // SAFETY: one value set on a live element of the UIA tree.
        unsafe {
            part.GetCurrentPattern(UIA_ValuePatternId)?
                .cast::<IUIAutomationValuePattern>()?
                .SetValue(&windows::core::BSTR::from((value - 1).to_string()))?;
        }
        press_element(&stepper_part(automation, root, name, Some("+"))?)
    })
    .is_some()
}

/// The value of the number control named `name`, read through its range-value pattern (a
/// number box offers it; its inner text box does not), and focus on it when `focus`.
pub fn named_number(window: HWND, name: &str, focus: bool) -> Option<f64> {
    with_uia(window, |automation, root| {
        let element = number_element(automation, root, name)?;
        // SAFETY: plain reads and one focus call on elements of the live UIA tree.
        unsafe {
            if focus {
                element.SetFocus()?;
            }
            element
                .GetCurrentPattern(UIA_RangeValuePatternId)?
                .cast::<IUIAutomationRangeValuePattern>()?
                .CurrentValue()
        }
    })
}

/// Sets the number control named `name` through its range-value pattern, as assistive technology
/// does; `false` when it is missing or disabled.
pub fn set_named_number(window: HWND, name: &str, value: f64) -> bool {
    with_uia(window, |automation, root| {
        let element = number_element(automation, root, name)?;
        // SAFETY: plain reads and one value set on a live element of the UIA tree.
        unsafe {
            if !element.CurrentIsEnabled()?.as_bool() {
                return Ok(false);
            }
            element
                .GetCurrentPattern(UIA_RangeValuePatternId)?
                .cast::<IUIAutomationRangeValuePattern>()?
                .SetValue(value)?;
        }
        Ok(true)
    })
    .unwrap_or(false)
}

/// Toggles the switch named `name` through its UI Automation toggle pattern.
pub fn toggle_named_switch(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: the pattern acts on the live switch under test.
        unsafe { named_toggle(automation, root, name)?.Toggle()? };
        Ok(true)
    })
    .unwrap_or(false)
}

/// Prefer Invoke. Only a missing pattern permits Toggle, never a failed press.
fn press_element(element: &IUIAutomationElement) -> windows::core::Result<()> {
    // SAFETY: both patterns act on the same live element under test.
    unsafe {
        match element.GetCurrentPattern(UIA_InvokePatternId) {
            Ok(pattern) => pattern.cast::<IUIAutomationInvokePattern>()?.Invoke(),
            Err(_) => element
                .GetCurrentPattern(UIA_TogglePatternId)?
                .cast::<IUIAutomationTogglePattern>()?
                .Toggle(),
        }
    }
}

/// Presses a named control that may be a toggle button, through Invoke or Toggle.
pub fn press_named(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, root| {
        press_element(&named_element(automation, root, name)?)
    })
    .is_some()
}

/// Presses the button named `name` through its UI Automation invoke pattern.
pub fn invoke_named(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: the pattern acts on the live button under test.
        unsafe {
            named_element(automation, root, name)?
                .GetCurrentPattern(UIA_InvokePatternId)?
                .cast::<IUIAutomationInvokePattern>()?
                .Invoke()?;
        }
        Ok(true)
    })
    .unwrap_or(false)
}

/// Presses the button named `name` through its UI Automation invoke pattern, also when a group,
/// a label or a field before it has the same name.
pub fn invoke_button(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: the pattern acts on the live button under test.
        unsafe {
            largest_live_button(automation, root, name)?
                .GetCurrentPattern(UIA_InvokePatternId)?
                .cast::<IUIAutomationInvokePattern>()?
                .Invoke()?;
        }
        Ok(true)
    })
    .unwrap_or(false)
}

/// Holds the process's one preferences window for the length of a test: the WinUI run is
/// process-wide, so tests that open it take turns instead of reconfiguring each other's page.
pub fn live_window() -> std::sync::MutexGuard<'static, ()> {
    static LIVE_WINDOW: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = LIVE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    tessera_ui_test_support::windows_live::wait_for_clear_desktop();
    guard
}

/// The window as `PrintWindow` composes it, read in screen coordinates.
pub struct Printed {
    pub bounds: windows::Win32::Foundation::RECT,
    pixels: Vec<u32>,
    pub dpi: u32,
}

impl Printed {
    pub fn of(window: HWND) -> Self {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn PrintWindow(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, flags: u32) -> i32;
        }
        // SAFETY: draws the live window into the bitmap of `read`.
        Self::read(window, |dc, _| unsafe { PrintWindow(window, dc, 2) != 0 })
    }

    /// The part of the screen where `window` stands, with what shows through the window.
    pub fn on_screen(window: HWND) -> Self {
        use windows::Win32::Graphics::Gdi::{BitBlt, GetDC, ReleaseDC, SRCCOPY};
        Self::read(window, |dc, at| {
            let (width, height) = (at.right - at.left, at.bottom - at.top);
            // SAFETY: copies a part of the screen into the bitmap of `read`.
            unsafe {
                let screen = GetDC(None);
                let copied = BitBlt(
                    dc,
                    0,
                    0,
                    width,
                    height,
                    Some(screen),
                    at.left,
                    at.top,
                    SRCCOPY,
                );
                ReleaseDC(None, screen);
                copied.is_ok()
            }
        })
    }

    /// `draw` fills the bitmap of its device context, as large as the place of the window.
    fn read(
        window: HWND,
        draw: impl FnOnce(windows::Win32::Graphics::Gdi::HDC, windows::Win32::Foundation::RECT) -> bool,
    ) -> Self {
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
        };
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDpiForWindow(hwnd: HWND) -> u32;
        }
        // SAFETY: GDI and window queries target the live window and a bitmap owned here.
        unsafe {
            let mut bounds = windows::Win32::Foundation::RECT::default();
            GetWindowRect(window, &mut bounds).expect("window bounds");
            let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap =
                CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("DIB");
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid() && !bits.is_null());
            let old = SelectObject(dc, bitmap.into());
            let printed = draw(dc, bounds);
            let pixels =
                std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bitmap.into());
            assert!(printed, "the window was not captured");
            Self {
                bounds,
                pixels,
                dpi: GetDpiForWindow(window),
            }
        }
    }

    /// The (r, g, b) at screen point (`x`, `y`). A point outside the window is a fault of the
    /// caller's geometry: it panics, and never reads a neighbouring row.
    pub fn at(&self, x: i32, y: i32) -> [i32; 3] {
        let index = pixel_index(&self.bounds, x, y)
            .unwrap_or_else(|| panic!("({x}, {y}) is outside the window {:?}", self.bounds));
        let p = self.pixels[index];
        [(p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff].map(|c| c as i32)
    }
}

/// The place of screen point (`x`, `y`) in a row-major capture of `bounds`, if it is in it.
pub fn pixel_index(bounds: &windows::Win32::Foundation::RECT, x: i32, y: i32) -> Option<usize> {
    let inside = x >= bounds.left && x < bounds.right && y >= bounds.top && y < bounds.bottom;
    inside.then(|| ((y - bounds.top) * (bounds.right - bounds.left) + x - bounds.left) as usize)
}
