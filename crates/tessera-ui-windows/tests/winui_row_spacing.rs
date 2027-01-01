// SPDX-License-Identifier: GPL-3.0-or-later
//! WinUI exposes the real number box alongside the slider on the Spacing page.
#![cfg(windows)]

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::UI::Accessibility::TreeScope_Descendants;
use windows::Win32::UI::HiDpi::GetDpiForWindow;

mod common;

#[path = "winui_row_spacing/row_lines.rs"]
mod row_lines;

#[test]
fn the_appearance_margin_number_box_is_32_logical_pixels_high() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Spacing));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("appearance window appears");
    let bounds = common::uia::wait_until(Duration::from_secs(30), || {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: with_uia initializes COM; indices are within the UIA array's length.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    if String::from_utf16_lossy(&element.CurrentClassName()?).contains("NumberBox")
                        && element.CurrentName()? == "Gap size (px)"
                    {
                        let bounds = element.CurrentBoundingRectangle()?;
                        if bounds.bottom > bounds.top {
                            return Ok(bounds);
                        }
                    }
                }
                Err(windows::core::Error::empty())
            }
        })
    })
    .expect("the margin number box is laid out");
    // SAFETY: window is the live Preferences window returned by process_window.
    let dpi = unsafe { GetDpiForWindow(window) } as i32;
    assert_ne!(dpi, 0, "Preferences window DPI");
    let expected = (32 * dpi + 48) / 96;
    let actual = bounds.bottom - bounds.top;
    assert!(
        actual.abs_diff(expected) <= 1,
        "height {actual}, expected {expected} physical pixels at {dpi} DPI"
    );
}

mod spacing_preview {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use crate::common;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{Margins, OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_windows::{Win32RuntimeAdapter, platform};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Accessibility::{
        IUIAutomationRangeValuePattern, TreeScope_Descendants, UIA_RangeValuePatternId,
    };
    use windows::core::Interface;

    #[test]
    fn margin_edit_updates_the_realized_spacing_preview() {
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        model.general.window_margins = true;
        model.general.window_margin_size = 7;
        model.general.screen_padding = Margins {
            top: 5,
            right: 5,
            bottom: 5,
            left: 5,
        };
        model.general.smart_gaps = tessera_settings::SmartGapsMode::Off;
        let mut expected_model = model.clone();

        let margin_size = Rc::new(Cell::new(model.general.window_margin_size));
        let snapshot_model = model.clone();
        let snapshot_margin_size = Rc::clone(&margin_size);
        let changed_margin_size = Rc::clone(&margin_size);
        adapter.configure_preferences(
            model,
            Rc::new(move || {
                let mut snapshot = snapshot_model.clone();
                snapshot.general.window_margin_size = snapshot_margin_size.get();
                snapshot
            }),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change| {
                if let PreferencesChange::SetMargins(margins) = change {
                    changed_margin_size.set(margins.top);
                }
                Ok(())
            }),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Spacing));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("Appearance preferences window appears");

        let before = common::uia::wait_until(Duration::from_secs(30), || {
            let name = spacing_preview_name(window)?;
            (name.contains("margin of 7 px") && name.contains("border of 5 px")).then_some(name)
        })
        .expect("the realized preview reports the initial margin and screen padding");
        let before_pixels = preview_pixels(window);
        let (before_observed, before_expected) =
            preview_edge(&before_pixels, &expected_model).expect("initial rendered preview edge");
        assert!(
            (before_observed - before_expected).abs() <= 1.0,
            "the first window starts at {before_observed}, not {before_expected}"
        );

        assert_eq!(set_margin_size(window, 23.0), Some(true));
        let after = common::uia::wait_until(Duration::from_secs(30), || {
            let name = spacing_preview_name(window)?;
            (name.contains("margin of 23 px") && name.contains("border of 5 px")).then_some(name)
        })
        .expect("the realized preview reports the edited margin and unchanged screen padding");
        expected_model.general.window_margin_size = 23;
        common::uia::wait_until(Duration::from_secs(30), || {
            let pixels = preview_pixels(window);
            let (observed, expected) = preview_edge(&pixels, &expected_model)?;
            ((observed - expected).abs() <= 1.0
                && ((observed - before_observed) - (expected - before_expected)).abs() <= 1.0)
                .then_some(())
        })
        .expect("the rendered preview band follows the edited core geometry");
        assert_ne!(before, after, "the preview accessibility name changes");
    }

    /// The spacing picture as the window draws it.
    struct Preview {
        /// Its size, in logical pixels: the core plans the picture in them.
        width: f64,
        height: f64,
        /// The length of one physical pixel, in logical ones.
        pixel: f64,
        /// The colours along its middle, one for each physical pixel.
        row: Vec<u32>,
    }

    fn preview_pixels(window: HWND) -> Preview {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
        };
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn PrintWindow(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, flags: u32) -> i32;
        }

        let preview = common::uia::with_uia(window, |automation, root| {
            // SAFETY: the UI Automation calls run against the live window root.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    let name = String::from_utf16_lossy(&element.CurrentName()?);
                    if name.starts_with("Preview: ") && name.contains(" with a margin of ") {
                        return element.CurrentBoundingRectangle();
                    }
                }
                Err(windows::core::Error::empty())
            }
        })
        .expect("preview bounds");
        // SAFETY: GDI and window queries target the live window and a bitmap owned here.
        unsafe {
            let mut bounds = RECT::default();
            GetWindowRect(window, &mut bounds).expect("window bounds");
            let width = bounds.right - bounds.left;
            let height = bounds.bottom - bounds.top;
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
            let printed = PrintWindow(window, dc, 2) != 0;
            let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize);
            let y = (preview.top + preview.bottom) / 2;
            let row = (preview.left.max(bounds.left)..preview.right.min(bounds.right))
                .map(|x| {
                    pixels[((y - bounds.top) * width + x - bounds.left) as usize] & 0x00ff_ffff
                })
                .collect();
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bitmap.into());
            assert!(printed, "PrintWindow failed");
            Preview {
                width: common::uia::dip(window, preview.right - preview.left),
                height: common::uia::dip(window, preview.bottom - preview.top),
                pixel: common::uia::dip(window, 1),
                row,
            }
        }
    }

    /// Where the first window of the picture starts, seen and planned, in logical pixels.
    fn preview_edge(preview: &Preview, model: &PreferencesModel) -> Option<(f64, f64)> {
        let row = &preview.row;
        let spacing = tessera_ui::preferences::pages::previews::spacing_of(model);
        let plan = tessera_ui::preview::spacing_plan(
            &spacing,
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            preview.width,
            preview.height,
        )
        .expect("core spacing picture");
        let expected = plan.fit.left + plan.windows[0].body.rect.x * plan.fit.scale;
        // The border of the picture is one logical pixel, so two of them reach the background.
        let inside = (2.0 / preview.pixel).ceil() as usize;
        let background = row[inside];
        let observed = (inside + 1..row.len() / 4).find(|&x| row[x] != background)?;
        Some(((observed as f64 + 0.5) * preview.pixel, expected))
    }

    fn spacing_preview_name(window: HWND) -> Option<String> {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: the preview name is read from the live UIA tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    let name = String::from_utf16_lossy(&element.CurrentName()?);
                    if name.starts_with("Preview: ") && name.contains(" with a margin of ") {
                        return Ok(name);
                    }
                }
            }
            Err(windows::core::Error::empty())
        })
    }

    fn set_margin_size(window: HWND, value: f64) -> Option<bool> {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: the NumberBox and its range value pattern are read from the live UIA tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if String::from_utf16_lossy(&element.CurrentClassName()?).contains("NumberBox")
                        && element.CurrentName()? == "Gap size (px)"
                    {
                        let pattern = element
                            .GetCurrentPattern(UIA_RangeValuePatternId)?
                            .cast::<IUIAutomationRangeValuePattern>()?;
                        pattern.SetValue(value)?;
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        })
    }
}
