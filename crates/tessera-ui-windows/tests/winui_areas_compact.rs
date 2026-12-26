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
    let inset =
        2.0 * tessera_ui_windows::preferences::paint::MONITOR_BORDER_DIP * f64::from(dpi) / 96.0;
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
fn area_card_is_invokable_and_keeps_its_layout_choice() {
    use std::time::Duration;
    use tessera_core::ApplicationIdentity;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_ui::preferences::{OpenWindowRow, WindowPlacement, WorkspaceLayoutRow};
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern, TreeScope_Descendants,
        UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_ExpandCollapsePatternId,
        UIA_InvokePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    use windows::core::Interface;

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
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("areas window appears");
    let card = common::uia::wait_until(Duration::from_secs(30), || {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: the UIA calls read the live tree and locate the named area card.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_ButtonControlTypeId
                        && String::from_utf16_lossy(&element.CurrentName()?).contains("Right")
                    {
                        return Ok(Some(element));
                    }
                }
                Ok(None)
            }
        })
        .flatten()
    })
    .expect("the Right area card is an invokable button");
    common::uia::with_uia(window, |_, _| {
        // SAFETY: `card` is the live UIA button found in this test's Preferences window.
        unsafe {
            card.GetCurrentPattern(UIA_InvokePatternId)?
                .cast::<IUIAutomationInvokePattern>()?
                .Invoke()
        }
    })
    .expect("the Right area card invocation succeeds");
    common::uia::wait_until(Duration::from_secs(30), || {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: the UIA calls read the live tree after the card press.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut right_window = false;
                let mut choice = None;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    let name = String::from_utf16_lossy(&element.CurrentName()?);
                    right_window |= name.contains("Right Window");
                    if element.CurrentControlType()? == UIA_ComboBoxControlTypeId
                        && name.contains("Right")
                    {
                        choice = Some(element);
                    }
                }
                let Some(choice) = choice.filter(|_| right_window) else {
                    return Ok(None);
                };
                choice
                    .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                    .cast::<IUIAutomationExpandCollapsePattern>()?
                    .Expand()?;
                Ok(Some(()))
            }
        })
        .flatten()
    })
    .expect("the press shows Right Window and its layout choice remains invokable");
    // SAFETY: only close the Preferences window opened by this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
}
