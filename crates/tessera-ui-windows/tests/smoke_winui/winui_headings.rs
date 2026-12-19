// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 Rules page as UI Automation sees it: the group titles the core declares as
//! headings are announced with a UIA heading level (what a screen reader navigates by), not as
//! plain text. Needs a Windows desktop session. Off Windows this file is empty (UNRUN).

use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_HeadingLevelPropertyId,
    UIA_ListItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;

const APPEAR: Duration = Duration::from_secs(30);
const LAYOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);
/// `HeadingLevel_None`; `HeadingLevel1` is the next value.
const UIA_HEADING_NONE: i32 = 80050;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_rules_page_title_and_group_titles_are_uia_headings() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot_model = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot_model.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );

    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let window = wait_until(APPEAR, process_window).expect("the Rules preferences window appears");

    let headings = wait_until(LAYOUT, || {
        let found = headings_of(window);
        (!found.is_empty()).then_some(found)
    })
    .expect("UI Automation exposes at least one element with a heading level on the Rules page");
    for (level, name) in &headings {
        println!("heading level {level}: {name}");
    }
    assert!(
        headings.iter().all(|(_, name)| !name.trim().is_empty()),
        "every heading carries the text it heads: {headings:?}"
    );
    // The page head title is the core's level-one heading: the page names itself once.
    let page_title = localizer.text(SectionId::Rules.message_id().as_str());
    let level_one: Vec<_> = headings
        .iter()
        .filter(|(level, _)| *level == 1)
        .map(|(_, name)| name.as_str())
        .collect();
    assert_eq!(
        level_one,
        [page_title.as_str()],
        "the page title is the one level-one heading: {headings:?}"
    );
    let title_texts = page_texts_named(window, &page_title);
    assert_eq!(
        title_texts, 1,
        "the page title {page_title:?} is drawn once, not again as its subtitle"
    );
    assert!(
        headings.iter().any(|(level, _)| *level == 2),
        "the group titles the core declares at level two are level-two headings: {headings:?}"
    );
}

/// The count of elements under `window` named `name` outside the navigation list: a
/// navigation item (a list item) and its own text carry the section name too.
fn page_texts_named(window: HWND, name: &str) -> usize {
    crate::common::uia::on_mta(|| -> windows::core::Result<usize> {
        // SAFETY: `window` is live and COM was initialized on this thread.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let walker = automation.RawViewWalker()?;
            let condition = automation.CreateTrueCondition()?;
            let elements = root.FindAll(TreeScope_Descendants, &condition)?;
            let mut count = 0;
            'elements: for index in 0..elements.Length()? {
                let element = elements.GetElement(index)?;
                if element.CurrentName()?.display().to_string() != name {
                    continue;
                }
                let mut at = Some(element);
                while let Some(current) = at {
                    if current.CurrentControlType()? == UIA_ListItemControlTypeId {
                        continue 'elements;
                    }
                    at = walker.GetParentElement(&current).ok();
                }
                count += 1;
            }
            Ok(count)
        }
    })
    .unwrap_or_default()
}

/// The `(level, name)` of every element under `window` whose UIA heading level is not `None`.
fn headings_of(window: HWND) -> Vec<(i32, String)> {
    crate::common::uia::on_mta(|| -> windows::core::Result<Vec<(i32, String)>> {
        // SAFETY: `window` is live and COM was initialized on this thread.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let condition = automation.CreateTrueCondition()?;
            let elements = root.FindAll(TreeScope_Descendants, &condition)?;
            let mut headings = Vec::new();
            for index in 0..elements.Length()? {
                let element = elements.GetElement(index)?;
                let value = element.GetCurrentPropertyValue(UIA_HeadingLevelPropertyId)?;
                let Ok(raw) = i32::try_from(&value) else {
                    continue;
                };
                if raw > UIA_HEADING_NONE {
                    headings.push((
                        raw - UIA_HEADING_NONE,
                        element.CurrentName()?.display().to_string(),
                    ));
                }
            }
            Ok(headings)
        }
    })
    .unwrap_or_default()
}

fn wait_until<T>(deadline: Duration, mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + deadline;
    loop {
        if let Some(value) = probe() {
            return Some(value);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(POLL);
    }
}

fn process_window() -> Option<HWND> {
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
    // SAFETY: `param` carries the `Option<HWND>` of `process_window`, which lives through this call.
    let found = unsafe { &mut *(param.0 as *mut Option<HWND>) };
    // SAFETY: plain queries about `hwnd`, the window being enumerated.
    let ours = unsafe {
        let mut process = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&raw mut process));
        process == GetCurrentProcessId()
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
