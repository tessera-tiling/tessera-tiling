// SPDX-License-Identifier: GPL-3.0-or-later
//! The custom-layout command fits below its tabs inside the painted card.

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::extension::Feature;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

use crate::common::uia::{self, largest_live_named, named_element, process_window, wait_until};

#[test]
fn layout_command_has_its_own_line_at_1120() {
    check_command(1120);
}

#[test]
fn layout_command_has_its_own_line_at_430() {
    check_command(430);
}

fn check_command(width: i32) {
    let _live = uia::live_window();
    let _area = (width == 430).then(crate::common::work_area::narrow_work_area);
    // The window is as wide as asked, or as a narrower work area lets it be.
    let width = width.min(crate::common::work_area::primary_work_area().width() as i32);
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.features = [Feature::CUSTOM_LAYOUTS].into_iter().collect();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let wait = Duration::from_secs(15);
    let window = wait_until(wait, process_window).expect("Layouts window appears");
    assert!(uia::bring_to_foreground(window), "show the Layouts window");
    let frame = wait_until(wait, || {
        let frame = visible_frame(window)?;
        (uia::dip(window, frame.right - frame.left).round() as i32 == width).then_some(frame)
    })
    .unwrap_or_else(|| {
        panic!(
            "expected {width} DIP, visible frame: {:?}",
            visible_frame(window)
        )
    });
    let copy_name = localizer.text(tessera_i18n::ids::UI_LAYOUTS_CLI_COPY);
    let (title, command, copy, tabs_bottom) =
        uia::scroll_until(window, wait, |automation, root| {
            // SAFETY: reads bounds of the live window's automation elements.
            unsafe {
                let title = largest_live_named(automation, root, "JS Studio")?
                    .CurrentBoundingRectangle()?;
                let command = largest_live_named(automation, root, "tessera layout new my-layout")?
                    .CurrentBoundingRectangle()?;
                let copy =
                    named_element(automation, root, &copy_name)?.CurrentBoundingRectangle()?;
                let mut bottom = i32::MIN;
                for tab in ["New", "Check", "Watch"] {
                    bottom = bottom.max(
                        named_element(automation, root, tab)?
                            .CurrentBoundingRectangle()?
                            .bottom,
                    );
                }
                Ok((title, command, copy, bottom))
            }
        })
        .unwrap_or_else(|| {
            panic!(
                "the {width} DIP command area is visible: {}",
                uia::tree_dump(window)
            )
        });
    let card = painted_card(frame, title);
    eprintln!(
        "{width} DIP: card={card:?}; tabs_bottom={tabs_bottom}; command={command:?}; copy={copy:?}"
    );
    assert!(
        command.top >= tabs_bottom && copy.top >= tabs_bottom,
        "{width} DIP: the command and Copy share the tabs' line"
    );
    let card =
        card.unwrap_or_else(|reason| panic!("read the painted JS Studio card edges: {reason}"));
    for rect in [command, copy] {
        assert!(
            rect.left >= card.left
                && rect.right <= card.right
                && rect.right > rect.left
                && rect.top >= card.top
                && rect.bottom <= card.bottom
                && rect.bottom > rect.top,
            "{width} DIP: {rect:?} is not inside the JS Studio card {card:?}"
        );
    }
    // SAFETY: only close the Preferences window opened by this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    wait_until(Duration::from_secs(30), || {
        (process_window() != Some(window)).then_some(())
    })
    .expect("window closes");
}

fn visible_frame(window: HWND) -> Option<RECT> {
    let mut bounds = RECT::default();
    // SAFETY: DWM writes one RECT to the valid out pointer.
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut bounds).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some(bounds)
}

/// Read the card fill just above the title, then follow it to the four painted edges.
fn painted_card(frame: RECT, title: RECT) -> Result<RECT, String> {
    // SAFETY: the screen DC is released below, and GetPixel accepts these screen coordinates.
    unsafe {
        let dc = GetDC(None);
        if dc.is_invalid() {
            return Err("screen DC unavailable".to_owned());
        }
        let (x, y) = (title.left - 1, title.top - 1);
        let sample = |x, y| GetPixel(dc, x, y).0;
        let fill = sample(x, y);
        let inside = |x, y| {
            let pixel = sample(x, y);
            [0, 8, 16]
                .into_iter()
                .all(|shift| ((pixel >> shift) as u8).abs_diff((fill >> shift) as u8) <= 4)
        };
        let left = (frame.left..x).rev().find(|&px| !inside(px, y));
        let right = (x + 1..frame.right).find(|&px| !inside(px, y));
        let top = (frame.top..y).rev().find(|&py| !inside(x, py));
        let bottom = (y + 1..frame.bottom).find(|&py| !inside(x, py));
        ReleaseDC(None, dc);
        let missing = format!(
            "frame={frame:?} title={title:?} sample=({x},{y}) fill={fill:#x} edges left={left:?} right={right:?} top={top:?} bottom={bottom:?}"
        );
        Ok(RECT {
            left: left.ok_or_else(|| missing.clone())? + 1,
            top: top.ok_or_else(|| missing.clone())? + 1,
            right: right.ok_or_else(|| missing.clone())?,
            bottom: bottom.ok_or(missing)?,
        })
    }
}
