// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page's "Edit in Shortcuts" link keeps its trailing arrow and UIA name at the narrow
//! width, as at the wide one. Its content includes the chevron glyph the core's `Symbol::Disclosure`
//! names. Needs a Windows desktop session. Off Windows this file is empty (UNRUN).

use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_HyperlinkControlTypeId,
    UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible, SWP_NOMOVE,
    SWP_NOZORDER, SetWindowPos,
};
use windows::core::BOOL;

const APPEAR: Duration = Duration::from_secs(30);

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_mouse_shortcuts_link_keeps_its_arrow_at_narrow_width() {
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
    adapter.activate_action(&preferences_page_action(SectionId::Mouse));
    let window = wait_until(APPEAR, process_window).expect("the Mouse preferences window appears");
    let (width, height) = (
        crate::common::uia::px(window, 430),
        crate::common::uia::px(window, 760),
    );
    // SAFETY: `window` is live.
    let _ = unsafe { SetWindowPos(window, None, 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER) };
    let link_text = localizer.text("ui-mouse-shortcuts-link");
    let Some((name, link, text)) = wait_until(APPEAR, || arrow_after_link(window, &link_text))
    else {
        panic!(
            "no link and arrow glyph on the narrow Mouse page; the UIA elements: {}",
            dump(window)
        );
    };
    assert_eq!(name, link_text, "the HyperlinkButton UIA name is its text");
    assert!(
        link.left < text.left,
        "the arrow stands after the text: {link:?} {text:?}"
    );
}

fn arrow_after_link(window: HWND, link_text: &str) -> Option<(String, RECT, RECT)> {
    let result =
        crate::common::uia::on_mta(|| -> windows::core::Result<Option<(String, RECT, RECT)>> {
            // SAFETY: COM is initialized on this thread and `window` is live; every interface is
            // dropped before the closure returns.
            unsafe {
                let automation: IUIAutomation =
                    CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
                let root = automation.ElementFromHandle(window)?;
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut text = None;
                let mut containers = Vec::new();
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    let rect = element.CurrentBoundingRectangle()?;
                    if rect.right <= rect.left {
                        continue;
                    }
                    let kind = element.CurrentControlType()?;
                    if element.CurrentName()? == link_text && kind == UIA_TextControlTypeId {
                        text = Some(rect);
                    } else if kind == UIA_HyperlinkControlTypeId {
                        containers.push((element.CurrentName()?.display().to_string(), rect));
                    }
                }
                // The link is the control that holds its text: its right edge is the text, the
                // padding and the arrow glyph after it.
                Ok(text.and_then(|t| {
                    containers
                        .into_iter()
                        .find(|(_, c)| {
                            c.left <= t.left
                                && c.right >= t.right
                                && c.top <= t.top
                                && c.bottom >= t.bottom
                        })
                        .map(|(name, c)| (name, c, t))
                }))
            }
        });
    result.ok().flatten()
}

/// Every named UIA element of the window with its rectangle, for the failure message.
fn dump(window: HWND) -> String {
    let lines = crate::common::uia::on_mta(|| -> windows::core::Result<Vec<String>> {
        // SAFETY: COM is initialized on this thread and `window` is live.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut lines = Vec::new();
            for i in 0..all.Length()? {
                let element = all.GetElement(i)?;
                let name = element.CurrentName()?.display().to_string();
                let r = element.CurrentBoundingRectangle()?;
                if !name.is_empty() {
                    lines.push(format!(
                        "{name:?} {}x{} at {},{} type {:?}",
                        r.right - r.left,
                        r.bottom - r.top,
                        r.left,
                        r.top,
                        element.CurrentControlType()?
                    ));
                }
            }
            Ok(lines)
        }
    });
    format!("{:#?}", lines)
}

fn wait_until<T>(deadline: Duration, mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + deadline;
    loop {
        if let Some(found) = probe() {
            return Some(found);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn process_window() -> Option<HWND> {
    let mut found: Option<HWND> = None;
    // SAFETY: the callback only reads its arguments and stores one handle.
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
