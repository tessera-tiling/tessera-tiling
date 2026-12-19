// SPDX-License-Identifier: GPL-3.0-or-later
//! Exercises compact navigation on the real WinUI preferences window.

use std::rc::Rc;
use std::time::{Duration, Instant};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_TextControlTypeId,
};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, GW_OWNER, GetWindow, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, SPI_GETWORKAREA, SPI_SETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, TranslateMessage,
};
use windows::core::BOOL;

use crate::common;

/// Evidence snapshot: every real `HMONITOR` with its own `GetDpiForMonitor` X/Y, printed per
/// handle for the run records. No fixed monitor count, no synthetic scale, and it proves no
/// mixed-DPI behavior.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn monitor_dpi_snapshot_reports_each_real_monitor() {
    let snapshot = common::monitor_dpi_by_handle();
    assert!(!snapshot.is_empty(), "at least one monitor is attached");
    let mut seen = Vec::new();
    for (handle, dpi_x, dpi_y) in &snapshot {
        assert!(
            !seen.contains(handle),
            "monitor handle {handle:#x} is enumerated exactly once"
        );
        assert!(
            *dpi_x > 0 && *dpi_y > 0,
            "monitor {handle:#x} reports nonzero dpi, got {dpi_x}x{dpi_y}"
        );
        println!("monitor handle={handle:#x} dpi_x={dpi_x} dpi_y={dpi_y}");
        seen.push(*handle);
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn compact_navigation_selector_can_receive_keyboard_focus() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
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
    let _narrow = NarrowWorkArea::new(430);
    adapter.activate_action(PREFERENCES_ACTION);
    let window = wait_until(process_window).expect("preferences window appears");
    // SAFETY: `window` is the live window created by this test.
    let dpi = unsafe { GetDpiForWindow(window) };
    let compact = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32;
    // The window is shown before its first layout fits it to the work area.
    let fitted = wait_until(|| {
        let mut rect = RECT::default();
        // SAFETY: `window` is live and `rect` is a valid out-pointer.
        unsafe { GetWindowRect(window, &mut rect) }.ok()?;
        ((rect.right - rect.left) * 96 <= compact * dpi as i32).then_some(())
    });
    assert!(
        fitted.is_some(),
        "window must open narrower than the core's compact width"
    );
    let mut why = String::new();
    let focused = wait_until(|| focus_navigation_selector(window, &mut why)).is_some();
    assert!(
        focused,
        "the narrow window shows the Section caption and a wide selector that takes the focus, and no pane toggle ({why}); buttons: {}",
        dump_navigation(window)
    );
    assert!(
        wait_until(|| search_box_visible(window).then_some(())).is_some(),
        "the sidebar search stays visible in the narrow window (PROTO-NARROW-SEARCH)"
    );
}

/// On the narrow Application page a pop-up row puts its combo under the title across the row,
/// and the accent colour row keeps its title on one line beside a swatch.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn compact_rows_stretch_their_combo_and_keep_the_accent_title_on_one_line() {
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};

    let _live = common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.general.accent_follow = false;
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    let _narrow = NarrowWorkArea::new(430);
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window = wait_until(process_window).expect("preferences window appears");
    let language = localizer.text("ui-label-language");
    let accent = localizer.text("ui-label-accent-color");
    // (frame width, combo width, accent title height, one title line height)
    let measured = wait_until(|| {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UIA tree under `root`.
            unsafe {
                let mut frame = RECT::default();
                GetWindowRect(window, &mut frame)?;
                let combo = common::uia::largest_live_named(automation, root, &language)?
                    .CurrentBoundingRectangle()?;
                let named = root.FindAll(
                    TreeScope_Descendants,
                    &common::uia::named_condition(automation, &accent)?,
                )?;
                let lines = root.FindAll(
                    TreeScope_Descendants,
                    &common::uia::named_condition(automation, &language)?,
                )?;
                let text = |found: &windows::Win32::UI::Accessibility::IUIAutomationElementArray| -> windows::core::Result<RECT> {
                    for index in 0..found.Length()? {
                        let element = found.GetElement(index)?;
                        if element.CurrentControlType()? == UIA_TextControlTypeId {
                            return element.CurrentBoundingRectangle();
                        }
                    }
                    Err(windows::core::Error::empty())
                };
                let title = text(&named)?;
                let line = text(&lines)?;
                Ok((
                    frame.right - frame.left,
                    combo.right - combo.left,
                    title.bottom - title.top,
                    line.bottom - line.top,
                ))
            }
        })
    })
    .expect("the Language combo and the accent colour title are on the page");
    let (frame, combo, title_height, line_height) = measured;
    assert!(
        combo * 3 >= frame * 2,
        "the stacked Language combo spans the row: {combo} px in a {frame} px window"
    );
    assert!(
        title_height < line_height * 2,
        "the accent colour title stays on one line beside its swatch: {title_height} px high, one line is {line_height} px"
    );
}

/// Picking a page in the narrow "Section" selector shows that page.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn picking_a_page_in_the_section_selector_shows_it() {
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, UIA_ExpandCollapsePatternId,
    };
    use windows::core::Interface;

    let _live = common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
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
    let _narrow = NarrowWorkArea::new(430);
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window = wait_until(process_window).expect("preferences window appears");
    let section = localizer.text("ui-nav-section");
    let rules = localizer.text(SectionId::Rules.message_id());
    let new_rule = localizer.text("ui-rules-new");
    assert!(
        !common::uia::has_named_element(window, &new_rule),
        "the Application page shows no \"{new_rule}\" button"
    );
    let expanded = wait_until(|| {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: the selector of the live window under test.
            unsafe {
                common::uia::largest_live_button(automation, root, &section)?
                    .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                    .cast::<IUIAutomationExpandCollapsePattern>()?
                    .Expand()
            }
        })
    });
    assert!(
        expanded.is_some(),
        "the \"{section}\" selector opens its list"
    );
    assert!(
        wait_until(|| common::uia::desktop_invoke(&rules).then_some(())).is_some(),
        "the open selector lists \"{rules}\""
    );
    assert!(
        wait_until(|| common::uia::has_named_element(window, &new_rule).then_some(())).is_some(),
        "picking \"{rules}\" shows the Rules page and its \"{new_rule}\" button"
    );
}

fn search_box_visible(window: HWND) -> bool {
    crate::common::uia::on_mta(|| -> windows::core::Result<bool> {
        // SAFETY: COM calls on interfaces created and released inside this scope.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let elements =
                root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..elements.Length()? {
                let e = elements.GetElement(index)?;
                if e.CurrentControlType()? == UIA_EditControlTypeId
                    && !e.CurrentIsOffscreen()?.as_bool()
                {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

fn dump_navigation(window: HWND) -> String {
    let mut out = String::new();
    let _ = crate::common::uia::on_mta(|| -> windows::core::Result<()> {
        // SAFETY: COM calls on interfaces created and released inside this scope.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let elements =
                root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..elements.Length()? {
                let e = elements.GetElement(index)?;
                if e.CurrentControlType()? == UIA_ButtonControlTypeId {
                    out.push_str(&format!(
                        "[name={:?} id={:?} offscreen={}] ",
                        String::from_utf16_lossy(&e.CurrentName()?),
                        String::from_utf16_lossy(&e.CurrentAutomationId()?),
                        e.CurrentIsOffscreen()?.as_bool()
                    ));
                }
            }
        }
        Ok(())
    });
    out
}

/// The narrow page selector: no pane toggle (hamburger) on screen, a "Section" caption, and the
/// selector itself, a button named "Section" across most of the window, which takes the focus.
fn focus_navigation_selector(window: HWND, why: &mut String) -> Option<()> {
    let section = Localizer::with_locale("en").text("ui-nav-section");
    let result = crate::common::uia::on_mta(|| -> windows::core::Result<Result<(), String>> {
        // SAFETY: COM calls on interfaces created and released inside this scope.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let condition = automation.CreateTrueCondition()?;
            let elements = root.FindAll(TreeScope_Descendants, &condition)?;
            let mut caption = false;
            for index in 0..elements.Length()? {
                let element = elements.GetElement(index)?;
                if element.CurrentIsOffscreen()?.as_bool() {
                    continue;
                }
                if element.CurrentAutomationId()? == "TogglePaneButton" {
                    return Ok(Err("pane toggle shown".into()));
                }
                caption |= element.CurrentControlType()? == UIA_TextControlTypeId
                    && String::from_utf16_lossy(&element.CurrentName()?) == section;
            }
            let selector = common::uia::largest_live_button(&automation, &root, &section)?;
            let mut frame = RECT::default();
            GetWindowRect(window, &mut frame)?;
            let width = selector.CurrentBoundingRectangle()?;
            let kind = selector.CurrentControlType()?;
            if !caption
                || kind != UIA_ButtonControlTypeId
                || (width.right - width.left) * 2 < frame.right - frame.left
            {
                return Ok(Err(format!(
                    "caption {caption}, selector type {} width {} in {}",
                    kind.0,
                    width.right - width.left,
                    frame.right - frame.left
                )));
            }
            selector.SetFocus()?;
            Ok(if selector.CurrentHasKeyboardFocus()?.as_bool() {
                Ok(())
            } else {
                Err("selector did not take the focus".into())
            })
        }
    })
    .unwrap_or_else(|error| Err(error.to_string()));
    result.map_err(|reason| *why = reason).ok()
}

fn wait_until<T>(mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let mut msg = MSG::default();
        // SAFETY: plain message pump on this thread; `msg` is a valid out-pointer.
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: `msg` was filled by PeekMessageW.
            let _ = unsafe { TranslateMessage(&msg) };
            // SAFETY: same message as above.
            unsafe { DispatchMessageW(&msg) };
        }
        if let Some(value) = probe() {
            return Some(value);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn process_window() -> Option<HWND> {
    let mut found = None;
    // SAFETY: `collect_window` only reads `found` through the pointer, which outlives the call.
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM((&raw mut found) as isize)) };
    found
}

unsafe extern "system" fn collect_window(hwnd: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` is the `&raw mut Option<HWND>` passed by `process_window`, alive for the call.
    let found = unsafe { &mut *(param.0 as *mut Option<HWND>) };
    let mut process = 0;
    // SAFETY: `hwnd` is a live handle from EnumWindows; `process` is a valid out-pointer.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
    // SAFETY: plain queries on the live `hwnd`.
    let ours = process == unsafe { GetCurrentProcessId() }
        && unsafe { IsWindowVisible(hwnd) }.as_bool()
        && unsafe { GetWindow(hwnd, GW_OWNER) }.is_err();
    if ours {
        *found = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

/// Shrinks the primary work area to `logical` px before the window opens; restores it on drop.
struct NarrowWorkArea(RECT);

impl NarrowWorkArea {
    fn new(logical: i32) -> Self {
        let mut old = RECT::default();
        // SAFETY: `old` is a valid RECT out-pointer for SPI_GETWORKAREA.
        unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&raw mut old).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .expect("work area is readable");
        let mut narrow = old;
        // SAFETY: plain system query.
        narrow.right = old.left + logical * unsafe { GetDpiForSystem() } as i32 / 96;
        // SAFETY: `narrow` is a valid RECT; no SPIF_UPDATEINIFILE, so nothing persists.
        unsafe {
            SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some((&raw mut narrow).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .expect("work area is writable");
        Self(old)
    }
}

impl Drop for NarrowWorkArea {
    fn drop(&mut self) {
        // SAFETY: restores the RECT read in `new`.
        let _ = unsafe {
            SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some((&raw mut self.0).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
    }
}

/// In the narrow window the title bar keeps its own content clear of the caption buttons: the
/// organization line and its switch end left of the minimize button, which the system draws.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_narrow_title_bar_keeps_the_organization_switch_left_of_the_caption_buttons() {
    const CAPTION_BUTTONS: &str = "AppWindow Custom Title Bar";

    let _live = common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("pt-BR");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.tiling_enabled = true;
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    let _narrow = NarrowWorkArea::new(430);
    adapter.activate_action(PREFERENCES_ACTION);
    let window = wait_until(process_window).expect("preferences window appears");
    let switch = localizer.text("ui-header-tiling-switch");
    let line = localizer.text("ui-header-tiling-on");
    let mut frame = RECT::default();
    let mut why = String::new();
    // (caption buttons' left edge, switch right edge, status line right edge), on screen.
    let measured = wait_until(|| {
        // SAFETY: `window` is live and `frame` is a valid out-pointer.
        unsafe { GetWindowRect(window, &mut frame) }.ok()?;
        let parts = common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UIA tree under `root`.
            unsafe {
                // The pane the App SDK puts over the minimize, maximize and close buttons.
                let caption = common::uia::named_element(automation, root, CAPTION_BUTTONS)?
                    .CurrentBoundingRectangle()?;
                let switch = common::uia::largest_live_named(automation, root, &switch)?
                    .CurrentBoundingRectangle()?;
                let status = common::uia::named_element(automation, root, &line)?
                    .CurrentBoundingRectangle()?;
                Ok((caption.left, switch.right, status.right))
            }
        });
        if parts.is_none() {
            why = format!(
                "no \"{CAPTION_BUTTONS}\" pane, \"{switch}\" switch or \"{line}\" line on screen"
            );
        }
        parts
    });
    let title_row = RECT {
        bottom: frame.top + (frame.bottom - frame.top).min(64),
        ..frame
    };
    let Some((caption_left, switch_right, status_right)) = measured else {
        panic!(
            "the caption buttons, the organization switch and its line are on screen ({why}); title row:\n{}",
            common::uia::describe_within(window, title_row)
        );
    };
    assert!(
        switch_right <= caption_left && status_right <= caption_left,
        "the organization line (right {status_right}) and switch (right {switch_right}) end left of the caption buttons at {caption_left}; title row:\n{}",
        common::uia::describe_within(window, title_row)
    );
}
