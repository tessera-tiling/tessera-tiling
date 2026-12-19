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

#[test]
fn work_area_recovers_compact_width_left_by_a_killed_run() {
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXSCREEN, SPI_GETWORKAREA, SPI_SETWORKAREA,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    fn get_work_area() -> RECT {
        let mut rect = RECT::default();
        // SAFETY: `SPI_GETWORKAREA` writes one `RECT` into `rect`.
        unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&raw mut rect).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .expect("read work area");
        rect
    }

    fn set_work_area(mut rect: RECT) {
        // SAFETY: `SPI_SETWORKAREA` reads one `RECT` without persisting to profile.
        unsafe {
            SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some((&raw mut rect).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .expect("set work area");
    }

    struct OuterRestore(RECT);
    impl Drop for OuterRestore {
        fn drop(&mut self) {
            // SAFETY: restores the work area the test set, through the same live system parameters.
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

    let original = get_work_area();
    let _outer = OuterRestore(original);

    {
        let _guard = common::work_area::narrow_work_area();
    }
    let after_normal = get_work_area();
    assert_eq!(
        (
            after_normal.left,
            after_normal.top,
            after_normal.right,
            after_normal.bottom
        ),
        (original.left, original.top, original.right, original.bottom),
        "normal-width work area round-trips unchanged"
    );

    // SAFETY: `GetDpiForSystem` and `GetSystemMetrics` take no pointers and read system metrics.
    let dpi = unsafe { GetDpiForSystem() } as i32;
    // SAFETY: `SM_CXSCREEN` queries primary screen width in pixels.
    let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let narrow_width = 430 * dpi / 96;
    let mut stale = original;
    stale.right = stale.left + narrow_width;
    set_work_area(stale);

    {
        let _guard = common::work_area::narrow_work_area();
    }
    let restored = get_work_area();
    assert_eq!(restored.right, stale.left + screen_width);
    assert_eq!(
        (restored.left, restored.top, restored.bottom),
        (stale.left, stale.top, stale.bottom)
    );

    // A live test that never narrows looks its window up through `process_window`: the
    // compact width a killed run left must not open its window in the compact form.
    set_work_area(stale);
    let _ = common::uia::process_window();
    assert_eq!(
        get_work_area().right,
        stale.left + screen_width,
        "looking up the live window widens a work area a killed run left compact"
    );

    // The work area this process narrowed itself stays narrow while it holds it.
    let narrowed = common::work_area::narrow_work_area();
    let _ = common::uia::process_window();
    assert_eq!(get_work_area().right, stale.left + narrow_width);
    drop(narrowed);
}
