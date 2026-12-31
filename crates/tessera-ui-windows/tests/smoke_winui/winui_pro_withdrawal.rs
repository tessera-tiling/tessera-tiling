// SPDX-License-Identifier: GPL-3.0-or-later
//! Pro ends while the reader works in another application: the window goes to the Activate page,
//! puts the focus on its row and stays behind.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::shell::nav_item_id;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PREFERENCES_RELOADED_ACTION, PreferencesHost};
use tessera_ui_test_support::conformance::{
    BackgroundProjection, assert_pro_withdrawal_in_background,
};
use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationSelectionItemPattern, TreeScope_Descendants,
    UIA_SelectionItemPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::Interface;

use crate::common::uia;
use crate::witness::Witness;

const WAIT: Duration = Duration::from_secs(30);

/// The section whose navigation row `element` is.
fn section_of(element: &IUIAutomationElement) -> windows::core::Result<Option<SectionId>> {
    // SAFETY: a plain read of a live element.
    let id = unsafe { element.CurrentAutomationId()? }
        .display()
        .to_string();
    Ok(SectionId::all()
        .iter()
        .copied()
        .find(|section| nav_item_id(*section).to_string() == id))
}

/// The section of the selected navigation row.
fn selected(window: HWND) -> Option<SectionId> {
    uia::with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                let Some(section) = section_of(&element)? else {
                    continue;
                };
                if let Ok(pattern) = element.GetCurrentPattern(UIA_SelectionItemPatternId)
                    && pattern
                        .cast::<IUIAutomationSelectionItemPattern>()?
                        .CurrentIsSelected()?
                        .as_bool()
                {
                    return Ok(Some(section));
                }
            }
            Ok(None)
        }
    })
    .flatten()
}

/// The section of the navigation row with the keyboard focus, while `window` is in front.
fn focused(window: HWND) -> Option<SectionId> {
    uia::with_uia(window, |automation, _| {
        // SAFETY: a plain read of the focused element.
        section_of(&unsafe { automation.GetFocusedElement()? })
    })
    .flatten()
}

#[test]
#[ignore = "requires an isolated Windows VM desktop"]
fn pro_ends_behind_another_application_with_the_focus_on_activate() {
    let _live = uia::live_window();
    let pages = register();
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let sections = update(&mut model, true);
    let (activate, pro_page) = (sections[0].0, sections[1].0);
    let held = Rc::new(RefCell::new(model.clone()));
    let read = Rc::clone(&held);
    let adapter = Win32RuntimeAdapter::new();
    adapter.set_sections(pages);
    adapter.configure_preferences(
        model,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(pro_page));
    let window = uia::wait_until(WAIT, uia::process_window).expect("the window appears");
    uia::wait_until(WAIT, || (selected(window) == Some(pro_page)).then_some(()))
        .unwrap_or_else(|| panic!("the Pro page opens: {}", uia::tree_dump(window)));

    let witness = Witness::in_front();
    uia::pump_for(Duration::from_secs(1));
    let ended = Cell::new(false);
    assert_pro_withdrawal_in_background(
        activate,
        pro_page,
        || {
            // SAFETY: reads the foreground window.
            let preferences_active = unsafe { GetForegroundWindow() } == window;
            let other_active = witness.is_in_front();
            let section = selected(window);
            // UI Automation names the focus of the window in front alone. The reader comes back
            // to the window only after its place behind the other one is read.
            let focused = ended.get().then(|| {
                assert!(uia::bring_to_foreground(window), "the reader comes back");
                uia::wait_until(Duration::from_secs(5), || focused(window)).map(nav_item_id)
            });
            BackgroundProjection {
                section,
                focused: focused.flatten(),
                preferences_active,
                other_active,
            }
        },
        || {
            update(&mut held.borrow_mut(), false);
            adapter.activate_action(PREFERENCES_RELOADED_ACTION);
            uia::wait_until(WAIT, || (selected(window) == Some(activate)).then_some(()))
                .unwrap_or_else(|| panic!("Activate opens: {}", uia::tree_dump(window)));
            // A window that comes forward late still fails the check.
            uia::pump_for(Duration::from_secs(2));
            ended.set(true);
        },
    );
}
