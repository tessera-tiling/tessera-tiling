// SPDX-License-Identifier: GPL-3.0-or-later
//! The compact WinUI Areas page keeps every monitor button inside the window: the canvas
//! scales to the column instead of overflowing it. The tests narrow the desktop work area,
//! which no other live window may share: `.config/nextest.toml` runs them one at a time.
#![cfg(windows)]

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::TreeScope_Descendants;

mod common;

#[test]
fn compact_areas_keep_every_monitor_button_inside_the_window() {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let _restore = common::work_area::narrow_work_area();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_sizes.insert(1, (1920, 1080));
    model.monitor_sizes.insert(2, (3840, 1080));
    model.focused_output = Some(1);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Session));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("areas window appears");
    let buttons = common::uia::wait_until(Duration::from_secs(30), || {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain reads over the live UI Automation tree: `GetElement` indexes
            // below the `Length` just read, and `with_uia` keeps COM initialized on this
            // thread until the closure returns.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut rects = Vec::new();
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    if String::from_utf16_lossy(&element.CurrentAutomationId()?)
                        .contains("monitor:")
                    {
                        rects.push(element.CurrentBoundingRectangle()?);
                    }
                }
                if rects.len() < 2 {
                    return Err(windows::core::Error::empty());
                }
                Ok(rects)
            }
        })
    })
    .expect("the areas page draws its monitor buttons");
    let mut frame = RECT::default();
    // SAFETY: `window` is live and `frame` is a valid out-pointer.
    unsafe { GetWindowRect(window, &raw mut frame) }.expect("window rectangle");
    for rect in &buttons {
        assert!(
            rect.left >= frame.left && rect.right <= frame.right,
            "monitor button {rect:?} sticks out of the compact window {frame:?}"
        );
    }
    // A canvas clipped by the narrow column cuts the right monitor short; a scaled one keeps
    // the 1920 px and the 3840 px monitors in the ratio 1:2.
    let (small, wide) = (buttons[0], buttons[1]);
    // UIA reports the inner buttons, not the tiles' borders.
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    assert_ne!(dpi, 0, "window DPI");
    let inset = 2.0
        * tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_BORDER
        * f64::from(dpi)
        / 96.0;
    let outer = |rect: RECT| f64::from(rect.right - rect.left) + inset;
    let (small, wide) = (outer(small), outer(wide));
    assert!(
        (wide - 2.0 * small).abs() <= 2.0,
        "estimated outer monitor widths are not proportional: {small} and {wide}"
    );
    assert!(
        (wide - 2.0 * small).abs() <= 2.0,
        "estimated outer monitor widths are not proportional: {small} and {wide}"
    );
}

/// Reads the work area in physical pixels without a change to the awareness of the process.
fn physical_work_area() -> RECT {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut area = RECT::default();
    // SAFETY: `SPI_GETWORKAREA` writes one `RECT` into `area`; the context of this thread is put
    // back right after.
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let read = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        SetThreadDpiAwarenessContext(before);
        read
    }
    .expect("read work area");
    area
}

/// The window under test makes the process DPI aware while the area is narrow. Above 100 % an
/// area read before that came back as a smaller one, halved by each test at 200 %.
#[test]
fn the_work_area_comes_back_whole_after_the_window_makes_the_process_dpi_aware() {
    let before = physical_work_area();
    {
        let _guard = common::work_area::narrow_work_area();
        let narrow = physical_work_area();
        assert_eq!(
            narrow.right - narrow.left,
            common::work_area::compact_width(),
            "the area is 430 logical pixels wide"
        );
        // What the WinUI host does when it opens the first window.
        common::work_area::declare_dpi_awareness();
    }
    assert_eq!(physical_work_area(), before);
}

#[test]
fn work_area_recovers_compact_width_left_by_a_killed_run() {
    use common::work_area::{compact_width, narrow_work_area, set_work_area, work_area};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN};

    struct OuterRestore(RECT);
    impl Drop for OuterRestore {
        fn drop(&mut self) {
            let _ = set_work_area(self.0);
        }
    }

    let original = work_area();
    let _outer = OuterRestore(original);

    drop(narrow_work_area());
    assert_eq!(
        work_area(),
        original,
        "normal-width work area round-trips unchanged"
    );

    // SAFETY: `SM_CXSCREEN` queries primary screen width in pixels.
    let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let stale = RECT {
        right: original.left + compact_width(),
        ..original
    };
    let widened = RECT {
        right: original.left + screen_width,
        ..original
    };
    set_work_area(stale).expect("set work area");
    drop(narrow_work_area());
    assert_eq!(work_area(), widened);

    // A live test that never narrows looks its window up through `process_window`: the
    // compact width a killed run left must not open its window in the compact form.
    set_work_area(stale).expect("set work area");
    let _ = common::uia::process_window();
    assert_eq!(
        work_area(),
        widened,
        "looking up the live window widens a work area a killed run left compact"
    );

    // The work area this process narrowed itself stays narrow while it holds it.
    let narrowed = narrow_work_area();
    let _ = common::uia::process_window();
    assert_eq!(work_area(), stale);
    drop(narrowed);
}

#[test]
fn area_card_opens_its_area_with_invoke_pointer_and_keyboard() {
    use common::uia;
    use tessera_core::ApplicationIdentity;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_ui::preferences::{OpenWindowRow, WindowPlacement, WorkspaceLayoutRow};
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Accessibility::{
        ExpandCollapseState_Expanded, IUIAutomationExpandCollapsePattern,
        UIA_ExpandCollapsePatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_SPACE, VK_TAB};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    use windows::core::Interface;

    let _desktop = uia::live_window();

    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = vec![
        WorkspaceLayoutRow {
            workspace: 0,
            name: "Left".into(),
            layout: LayoutId::Tall,
        },
        WorkspaceLayoutRow {
            workspace: 1,
            name: "Right".into(),
            layout: LayoutId::Wide,
        },
    ];
    let snapshot = model.clone();
    let windows = vec![
        OpenWindowRow {
            app: "left-app".into(),
            app_name: Some("Left App".into()),
            instance: String::new(),
            title: Some("Left Window".into()),
            size: Some((800, 600)),
            placement: Some(WindowPlacement::new(WindowId::new(1), 0)),
            workspace: Some(0),
            identity: ApplicationIdentity::new().with_app_id("left-app"),
        },
        OpenWindowRow {
            app: "right-app".into(),
            app_name: Some("Right App".into()),
            instance: String::new(),
            title: Some("Right Window".into()),
            size: Some((800, 600)),
            placement: Some(WindowPlacement::new(WindowId::new(2), 1)),
            workspace: Some(1),
            identity: ApplicationIdentity::new().with_app_id("right-app"),
        },
    ];
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || OpenWindows::Listed(windows.clone())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Session));
    let wait = Duration::from_secs(15);
    let window = uia::wait_until(wait, uia::process_window).expect("Areas window appears");
    let shows = |area, other| {
        uia::has_named_element(window, area) && !uia::has_named_element(window, other)
    };
    let shows_left = || shows("Left Window", "Right Window");
    let shows_right = || shows("Right Window", "Left Window");
    assert!(
        uia::wait_until(wait, || shows_left().then_some(())).is_some(),
        "initial Left area: {}",
        uia::tree_dump(window)
    );

    let left = "Left, 1 organized, 0 floating, layout Main on left";
    let right = "Right, 1 organized, 0 floating, layout Main on top";
    let show_left = || {
        assert!(
            uia::invoke_button(window, left),
            "return to Left through Invoke"
        );
        uia::wait_until(wait, || shows_left().then_some(())).expect("Left Window returns");
    };
    assert!(
        uia::invoke_button(window, right),
        "Right area card has no UI Automation Invoke: {}",
        uia::tree_dump(window)
    );
    uia::wait_until(wait, || shows_right().then_some(())).expect("Invoke shows Right Window");
    show_left();

    assert!(
        uia::bring_to_foreground(window),
        "Preferences receives desktop input"
    );
    let preview = uia::with_uia(window, |automation, root| {
        let button = uia::largest_live_button(automation, root, right)?;
        // SAFETY: reads the live button rectangle. Its top quarter is above its layout choice.
        let rect = unsafe { button.CurrentBoundingRectangle()? };
        Ok((
            (rect.left + rect.right) / 2,
            rect.top + (rect.bottom - rect.top) / 4,
        ))
    })
    .expect("Right area card has a pointer target");
    assert!(
        uia::click_at(preview.0, preview.1),
        "click the Right card preview"
    );
    uia::wait_until(wait, || shows_right().then_some(())).expect("pointer shows Right Window");
    show_left();

    uia::with_uia(window, |automation, root| {
        // SAFETY: focuses the live Left button before tabbing through the card board.
        unsafe { uia::largest_live_button(automation, root, left)?.SetFocus() }
    })
    .expect("focus Left before tabbing to Right");
    let right_focused = || {
        uia::with_uia(window, |automation, _| {
            // SAFETY: reads the accessible name of the focused control on the desktop.
            unsafe {
                Ok(
                    String::from_utf16_lossy(&automation.GetFocusedElement()?.CurrentName()?)
                        == right,
                )
            }
        })
        .unwrap_or(false)
    };
    let reached_right = (0..8).any(|_| {
        assert!(tap_key(VK_TAB), "send Tab to Preferences");
        uia::wait_until(Duration::from_millis(500), || right_focused().then_some(())).is_some()
    });
    assert!(reached_right, "Tab reaches the Right area button");
    assert!(tap_key(VK_SPACE), "send Space to the focused button");
    uia::wait_until(wait, || shows_right().then_some(())).expect("keyboard shows Right Window");
    show_left();

    let choice_expanded = |open| {
        uia::with_uia(window, |automation, root| {
            // SAFETY: opens or reads the live layout choice in the Right card.
            unsafe {
                let choice = uia::largest_live_named(automation, root, "Active layout in Right")?;
                let pattern = choice
                    .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                    .cast::<IUIAutomationExpandCollapsePattern>()?;
                if open {
                    pattern.Expand()?;
                }
                Ok(pattern.CurrentExpandCollapseState()? == ExpandCollapseState_Expanded)
            }
        })
    };
    choice_expanded(true).expect("open the Right layout choice independently");
    uia::wait_until(wait, || choice_expanded(false).filter(|expanded| *expanded))
        .expect("Right layout choice opens");
    assert!(
        shows_left(),
        "opening the layout choice does not select the Right card"
    );
    // SAFETY: closes only the Preferences window opened by this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
}

/// The card of a window keeps its controls when it takes the fill of a selection and when it loses
/// it: the check box that Space presses stays the same element, with the focus.
#[test]
fn a_window_selected_with_space_keeps_the_focus_on_its_check_box() {
    use common::uia;
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::WorkspaceLayoutRow;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Accessibility::{
        IUIAutomationTogglePattern, ToggleState_Off, ToggleState_On, UIA_CheckBoxControlTypeId,
        UIA_TogglePatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_SPACE;
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    use windows::core::Interface;

    let _desktop = uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_sizes = [(1, (1920, 1080)), (2, (1920, 1080))].into();
    model.focused_output = Some(1);
    model.workspace_layout_rows = (1..=2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Area {workspace}"),
            layout: LayoutId::Floating,
        })
        .collect();
    let snapshot = model.clone();
    let rows = vec![common::window(10, "Firefox", 1)];
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || OpenWindows::Listed(rows.clone())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Session));
    let wait = Duration::from_secs(15);
    let window = uia::wait_until(wait, uia::process_window).expect("Areas window appears");
    let check = uia::wait_until(wait, || {
        uia::with_uia(window, |automation, root| {
            // SAFETY: plain reads over the live UI Automation tree: `GetElement` indexes below the
            // `Length` just read.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_CheckBoxControlTypeId {
                        return Ok(element);
                    }
                }
                Err(windows::core::Error::empty())
            }
        })
    })
    .unwrap_or_else(|| panic!("no check box: {}", uia::tree_dump(window)));
    assert!(
        uia::bring_to_foreground(window),
        "Preferences receives desktop input"
    );
    // SAFETY: focuses the live check box of this test.
    uia::with_uia(window, |_, _| unsafe { check.SetFocus() }).expect("focus the check box");
    // The state of the focused element, while that is the check box of before.
    let focused = || {
        uia::with_uia(window, |automation, _| {
            // SAFETY: plain reads of two elements of the desktop.
            unsafe {
                let now = automation.GetFocusedElement()?;
                if !automation.CompareElements(&now, &check)?.as_bool() {
                    return Err(windows::core::Error::empty());
                }
                now.GetCurrentPattern(UIA_TogglePatternId)?
                    .cast::<IUIAutomationTogglePattern>()?
                    .CurrentToggleState()
            }
        })
    };
    let settles = |wanted| {
        uia::wait_until(wait, || focused().filter(|state| *state == wanted)).is_some() && {
            // The page draws the row again after the state of the box has changed.
            uia::pump_for(Duration::from_millis(500));
            focused() == Some(wanted)
        }
    };
    assert!(settles(ToggleState_Off), "the check box has the focus");
    for (wanted, what) in [(ToggleState_On, "selected"), (ToggleState_Off, "free")] {
        assert!(tap_key(VK_SPACE), "send Space to the check box");
        assert!(
            settles(wanted),
            "the check box lost the focus when its window became {what}: {}",
            uia::tree_dump(window)
        );
    }
    // SAFETY: closes only the Preferences window opened by this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
}

fn tap_key(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    };
    let events = [Default::default(), KEYEVENTF_KEYUP].map(|flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    });
    // SAFETY: SendInput reads the two records with their exact item size.
    unsafe { SendInput(&events, size_of::<INPUT>() as i32) == 2 }
}
