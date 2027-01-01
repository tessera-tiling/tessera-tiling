// SPDX-License-Identifier: GPL-3.0-or-later
//! A real mouse drag in the native list of the layout cycle saves the order it leaves.

use crate::common;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_test_support::assert_eq;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_ListItemControlTypeId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

const CYCLE: [LayoutId; 3] = [LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];

/// The accessible names and rectangles of the rows of the cycle list (the list named `cycle`),
/// top to bottom.
pub(super) fn list_items(
    window: windows::Win32::Foundation::HWND,
    cycle: &str,
) -> Option<Vec<(String, RECT)>> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        UIA_ControlTypePropertyId, UIA_ListControlTypeId, UIA_NamePropertyId,
    };
    common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UIA tree under `root`.
        unsafe {
            let list = root.FindFirst(
                TreeScope_Descendants,
                &automation.CreateAndCondition(
                    &automation.CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_ListControlTypeId.0),
                    )?,
                    &automation.CreatePropertyCondition(
                        UIA_NamePropertyId,
                        &VARIANT::from(windows::core::BSTR::from(cycle)),
                    )?,
                )?,
            )?;
            let items = automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ListItemControlTypeId.0),
            )?;
            let found = list.FindAll(TreeScope_Descendants, &items)?;
            let mut rows = Vec::new();
            let mut seen = Vec::new();
            for index in 0..found.Length()? {
                let element = found.GetElement(index)?;
                let rect = element.CurrentBoundingRectangle()?;
                let name = element.CurrentName()?.display().to_string();
                seen.push(format!(
                    "{name:?} offscreen={} {rect:?}",
                    element.CurrentIsOffscreen()?.as_bool()
                ));
                if !element.CurrentIsOffscreen()?.as_bool() {
                    rows.push((name, rect));
                }
            }
            rows.sort_by_key(|(_, rect)| rect.top);
            eprintln!("CYCLE ITEMS {seen:?}");
            Ok(rows)
        }
    })
    .filter(|rows| rows.len() == CYCLE.len())
}

/// Scrolls every vertically scrollable element under the window to `percent` of its extent.
fn scroll_to(window: windows::Win32::Foundation::HWND, percent: f64) {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationScrollPattern, UIA_ScrollPatternId, UIA_ScrollPatternNoScroll,
    };
    use windows::core::Interface;
    let _ = common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain queries and scrolls over the live UI Automation tree under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                if let Ok(pattern) = all
                    .GetElement(index)?
                    .GetCurrentPattern(UIA_ScrollPatternId)
                    .and_then(|pattern| pattern.cast::<IUIAutomationScrollPattern>())
                    && pattern.CurrentVerticallyScrollable()?.as_bool()
                {
                    pattern.SetScrollPercent(UIA_ScrollPatternNoScroll, percent)?;
                }
            }
            Ok(())
        }
    });
    std::thread::sleep(Duration::from_millis(300));
}

/// The on-screen rows of the cycle list, scrolling the page through its extent when the list
/// lies below the fold.
pub(super) fn seek_items(
    window: windows::Win32::Foundation::HWND,
    cycle: &str,
) -> Option<Vec<(String, RECT)>> {
    list_items(window, cycle).or_else(|| {
        [100.0, 0.0, 50.0, 25.0, 75.0]
            .into_iter()
            .find_map(|percent| {
                scroll_to(window, percent);
                list_items(window, cycle)
            })
    })
}

/// One mouse event at the screen point `(x, y)`.
pub fn mouse_at(x: i32, y: i32, flags: MOUSE_EVENT_FLAGS) {
    // SAFETY: plain metric reads and one fully initialized mouse event.
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2);
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: (x - left) * 65535 / (width - 1),
                    dy: (y - top) * 65535 / (height - 1),
                    dwFlags: flags
                        | MOUSEEVENTF_MOVE
                        | MOUSEEVENTF_ABSOLUTE
                        | MOUSEEVENTF_VIRTUALDESK,
                    ..Default::default()
                },
            },
        };
        SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
    std::thread::sleep(Duration::from_millis(30));
    common::uia::pump_messages();
}

/// Opens the Layouts page over the cycle [`CYCLE`] and returns the adapter that keeps it open
/// with its on-screen cycle rows; every change the page saves lands in `changes`.
pub(super) fn open_cycle(
    changes: &Rc<RefCell<Vec<PreferencesChange>>>,
) -> (Win32RuntimeAdapter, Vec<(String, RECT)>) {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let cycle =
        tessera_ui::toolkit::component::TextRef::new(tessera_i18n::ids::UI_SECTION_LAYOUTS_CYCLE)
            .resolve(&localizer);
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.layouts.active_cycle = CYCLE.to_vec();
    let snapshot = model.clone();
    let sink = changes.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            sink.borrow_mut().push(change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("layouts window appears");
    assert!(
        common::uia::bring_to_foreground(window),
        "the window takes the foreground"
    );
    let rows = common::uia::wait_until(Duration::from_secs(30), || seek_items(window, &cycle))
        .expect("the cycle shows one list item per layout");
    (adapter, rows)
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn each_cycle_row_is_read_as_its_position_and_name() {
    let _live = common::uia::live_window();
    let (_adapter, rows) = open_cycle(&Rc::new(RefCell::new(Vec::new())));
    for (index, (name, _)) in rows.iter().enumerate() {
        let position = format!("Position {}: ", index + 1);
        assert!(
            name.starts_with(&position) && name.len() > position.len(),
            "row {index} is read as its position and name, not {name:?}"
        );
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn dragging_the_first_layout_below_the_last_saves_the_new_cycle() {
    let _live = common::uia::live_window();
    let changes = Rc::new(RefCell::new(Vec::<PreferencesChange>::new()));
    let (_adapter, rows) = open_cycle(&changes);
    let (first, last) = (rows[0].1, rows[rows.len() - 1].1);
    let x = (first.left + first.right) / 2;
    let (from, to) = ((first.top + first.bottom) / 2, last.bottom - 4);
    mouse_at(x, from, MOUSE_EVENT_FLAGS(0));
    mouse_at(x, from, MOUSEEVENTF_LEFTDOWN);
    for step in 1..=20 {
        mouse_at(x, from + (to - from) * step / 20, MOUSE_EVENT_FLAGS(0));
    }
    std::thread::sleep(Duration::from_millis(300));
    mouse_at(x, to, MOUSEEVENTF_LEFTUP);

    let saved = common::uia::wait_until(Duration::from_secs(10), || {
        changes.borrow().iter().find_map(|change| match change {
            PreferencesChange::SetLayoutCycle(cycle) => Some(cycle.clone()),
            _ => None,
        })
    })
    .expect("the drop saves the layout cycle");
    assert_eq!(
        saved,
        vec![LayoutId::Wide, LayoutId::Maximized, LayoutId::Tall],
        "the dragged layout lands last and the others keep their order"
    );
}
