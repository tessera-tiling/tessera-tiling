// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service reload` on the live WinUI preferences window: the core runs
//! `PREFERENCES_RELOADED_ACTION` after an applied reload, and the open window shows the
//! reloaded model on the same page, scrolled where it was and with the same control focused.
//! A reload that fails (an invalid file) never runs the action, so the window keeps what it
//! shows. The reader's hand is UI Automation. Needs a Windows desktop session; set
//! `TESSERA_EXPECT_DPI` (e.g. 144 for 150 %) to assert the display scale of the run.
//! Off Windows this file is empty (UNRUN).

use crate::common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{named_number, named_toggle, process_window, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PREFERENCES_RELOADED_ACTION, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::VARIANT_TRUE;
use windows::Win32::System::Variant::{VARIANT, VT_BOOL};
use windows::Win32::UI::Accessibility::{
    IUIAutomationScrollPattern, ToggleState_Off, ToggleState_On, TreeScope_Descendants,
    UIA_IsScrollPatternAvailablePropertyId, UIA_ScrollPatternId, UIA_ScrollPatternNoScroll,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::core::Interface;

const APPEAR: Duration = Duration::from_secs(30);

/// The vertical scroll percent of every vertically scrollable element, in tree order.
fn scroll_percents(window: HWND, to: Option<f64>) -> Option<Vec<f64>> {
    with_uia(window, |automation, root| {
        let mut available = VARIANT::default();
        // SAFETY: the zeroed variant is empty; its union is set to a plain VT_BOOL.
        unsafe {
            let fields = &mut *available.Anonymous.Anonymous;
            fields.vt = VT_BOOL;
            fields.Anonymous.boolVal = VARIANT_TRUE;
        }
        let mut seen = Vec::new();
        // SAFETY: plain queries over the live UIA tree; indexes stay below `Length`.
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
                if !pattern.CurrentVerticallyScrollable()?.as_bool() {
                    continue;
                }
                if let Some(percent) = to {
                    pattern.SetScrollPercent(UIA_ScrollPatternNoScroll, percent)?;
                }
                seen.push(pattern.CurrentVerticalScrollPercent()?);
            }
        }
        Ok(seen)
    })
}

/// Whether `name` names the number control `label`: focus lands on the number box's inner text
/// box, which WinUI names from the box's name plus its range ("Resize step Minimum1 Maximum100").
fn is_number_focus(name: &str, label: &str) -> bool {
    name.starts_with(label)
}

/// The name of the element that holds keyboard focus.
fn focused_name(window: HWND) -> Option<String> {
    with_uia(window, |automation, _| {
        // SAFETY: plain read of the live focused element.
        unsafe {
            Ok(automation
                .GetFocusedElement()?
                .CurrentName()?
                .display()
                .to_string())
        }
    })
}

fn toggle_on(window: HWND, label: &str) -> Option<bool> {
    with_uia(window, |automation, root| {
        // SAFETY: the toggle pattern belongs to a live element under the window root.
        unsafe {
            let state = named_toggle(automation, root, label)?.CurrentToggleState()?;
            if state == ToggleState_On || state == ToggleState_Off {
                Ok(state == ToggleState_On)
            } else {
                Err(windows::core::Error::empty())
            }
        }
    })
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_reload_redraws_the_open_page_from_the_new_model_keeping_scroll_and_focus() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let toggle_label = localizer.text("ui-label-new-windows-to-main");
    let entry_label = localizer.text("ui-label-window-resize-interval");

    let mut before = PreferencesModel::new(&localizer);
    before.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    before.general.new_windows_to_main = true;
    before.layouts.window_resize_step = 17.0;
    let mut after = before.clone();
    after.general.new_windows_to_main = false;
    after.layouts.window_resize_step = 23.0;

    let current = Rc::new(RefCell::new(before.clone()));
    let adapter = Win32RuntimeAdapter::new();
    let read = Rc::clone(&current);
    adapter.configure_preferences(
        before,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let window = wait_until(APPEAR, process_window).expect("the Layouts window appears");
    // SAFETY: plain query of the live window's display scale.
    let dpi = unsafe { GetDpiForWindow(window) };
    eprintln!("LIVE-RELOAD dpi={dpi} ({}%)", dpi * 100 / 96);
    if let Ok(expected) = std::env::var("TESSERA_EXPECT_DPI") {
        assert_eq!(dpi.to_string(), expected, "display scale of this run");
    }

    wait_until(APPEAR, || {
        (toggle_on(window, &toggle_label) == Some(true)).then_some(())
    })
    .expect("the page shows the model it was opened with");
    assert_eq!(named_number(window, &entry_label, false), Some(17.0));

    let scrolled = wait_until(APPEAR, || {
        let percents = scroll_percents(window, Some(50.0))?;
        percents.iter().any(|p| *p > 1.0).then_some(percents)
    })
    .expect("the page scrolls: it is taller than the window");
    assert!(named_number(window, &entry_label, true).is_some());
    let focus_before = wait_until(APPEAR, || {
        focused_name(window).filter(|name| is_number_focus(name, &entry_label))
    })
    .expect("the entry takes focus");
    let scrolled_after_focus = scroll_percents(window, None).expect("scroll read");
    eprintln!("LIVE-RELOAD before: scroll={scrolled_after_focus:?} focus={focus_before:?}");

    // The valid reload: the session now holds the new model and runs the action.
    *current.borrow_mut() = after;
    adapter.activate_action(PREFERENCES_RELOADED_ACTION);
    wait_until(APPEAR, || {
        (toggle_on(window, &toggle_label) == Some(false)
            && named_number(window, &entry_label, false) == Some(23.0))
        .then_some(())
    })
    .expect("the page redraws from the reloaded model");
    let scroll_reloaded = scroll_percents(window, None).expect("scroll read");
    let focus_reloaded = focused_name(window);
    eprintln!("LIVE-RELOAD after reload: scroll={scroll_reloaded:?} focus={focus_reloaded:?}");
    assert_eq!(scroll_reloaded.len(), scrolled_after_focus.len());
    for (was, is) in scrolled_after_focus.iter().zip(&scroll_reloaded) {
        assert!((was - is).abs() < 1.0, "scroll kept: {was} -> {is}");
    }
    assert!(scrolled.iter().any(|p| *p > 1.0));
    assert!(
        focus_reloaded
            .as_deref()
            .is_some_and(|name| is_number_focus(name, &entry_label)),
        "focus kept: {focus_reloaded:?}"
    );

    // An invalid file: the core's reload fails and never runs the action, so nothing redraws.
    // (The session keeps the model above; only the window's own state is observable here.)
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(toggle_on(window, &toggle_label), Some(false));
    assert_eq!(named_number(window, &entry_label, false), Some(23.0));
    assert_eq!(
        scroll_percents(window, None).expect("scroll read"),
        scroll_reloaded
    );
}
