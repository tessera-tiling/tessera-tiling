// SPDX-License-Identifier: GPL-3.0-or-later
//! The live WinUI "Start at login" switch: toggling it through UI Automation reaches the session
//! as `SetAutostart`, and the session's answer decides what the switch shows. Needs a Windows
//! desktop session. Off Windows this file is empty (UNRUN).
#![cfg(windows)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    live_window, named_toggle, process_window, toggle_named_switch, wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_ui::autostart::AutostartState;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost, SectionId};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::UI::Accessibility::ToggleState_On;

const APPEAR: Duration = Duration::from_secs(30);

#[test]
fn toggling_the_live_start_at_login_switch_asks_the_session_to_turn_it_off() {
    let _window = live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.application.autostart = AutostartState::Enabled;
    let held = Rc::new(RefCell::new(model.clone()));
    let asked = Rc::new(RefCell::new(Vec::new()));
    adapter.configure_preferences(
        model,
        Rc::new({
            let held = Rc::clone(&held);
            move || held.borrow().clone()
        }),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new({
            let (held, asked) = (Rc::clone(&held), Rc::clone(&asked));
            move |change| {
                if let PreferencesChange::SetAutostart(on) = change {
                    held.borrow_mut().application.autostart = if on {
                        AutostartState::Enabled
                    } else {
                        AutostartState::Disabled
                    };
                }
                asked.borrow_mut().push(change);
                Ok(())
            }
        }),
    );

    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    let name = localizer.text(tessera_i18n::ids::UI_LABEL_AUTOSTART);
    let switch_is_on = || {
        with_uia(window, |automation, root| {
            // SAFETY: plain read of the live switch's toggle state.
            Ok(
                unsafe { named_toggle(automation, root, &name)?.CurrentToggleState()? }
                    == ToggleState_On,
            )
        })
    };
    assert_eq!(
        wait_until(APPEAR, switch_is_on),
        Some(true),
        "the Application page shows the switch on for a model that has it on"
    );

    assert!(
        toggle_named_switch(window, &name),
        "the switch toggles through UI Automation"
    );
    assert!(
        wait_until(APPEAR, || {
            common::uia::pump_messages();
            (*asked.borrow() == [PreferencesChange::SetAutostart(false)]).then_some(())
        })
        .is_some(),
        "turning the switch off asks the session for SetAutostart(false); asked: {:?}",
        asked.borrow()
    );
}
