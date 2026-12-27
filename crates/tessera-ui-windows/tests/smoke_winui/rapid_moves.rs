// SPDX-License-Identifier: GPL-3.0-or-later
use std::{cell::RefCell, rc::Rc, time::Duration};

use tessera_i18n::Localizer;
use tessera_ui::{
    ActionBus, PreferencesHost, SectionId,
    preferences::{OpenWindows, layout_label, navigation::preferences_page_action},
};
use tessera_ui_test_support::conformance::rapid_moves::{
    self, HoldFirst, LAYOUTS, MoveInput, RULES,
};
use tessera_ui_windows::WinUiRuntimeAdapter;
use windows::Win32::{
    Foundation::HWND,
    UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
        VK_DOWN, VK_MENU, VK_SPACE,
    },
};

use crate::common::uia;

fn focus(window: HWND, name: &str) -> bool {
    uia::with_uia(window, |automation, root| {
        let element = uia::named_element(automation, root, name)?;
        // SAFETY: the automation element belongs to the live test window.
        unsafe { element.SetFocus() }
    })
    .is_some()
}

fn key(code: VIRTUAL_KEY, alt: bool) {
    let make = |wVk, dwFlags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk,
                dwFlags,
                ..Default::default()
            },
        },
    };
    let events = [
        make(VK_MENU, Default::default()),
        make(code, Default::default()),
        make(code, KEYEVENTF_KEYUP),
        make(VK_MENU, KEYEVENTF_KEYUP),
    ];
    let events = if alt { &events[..] } else { &events[1..3] };
    // SAFETY: the input records remain valid for the call, in the dedicated test desktop.
    assert_eq!(
        unsafe { SendInput(events, i32::try_from(std::mem::size_of::<INPUT>()).unwrap()) },
        u32::try_from(events.len()).unwrap()
    );
}

#[test]
#[ignore = "requires a live WinUI desktop"]
fn rapid_move_native_conformance() {
    let _live = uia::live_window();
    let localizer = Localizer::with_locale("en");
    let layout_names = LAYOUTS.map(|id| layout_label(id, &localizer));
    let menu =
        localizer.text_with_pairs("ui-label-move-layout", &[("name", layout_names[0].clone())]);
    for section in [SectionId::Rules, SectionId::Layouts] {
        for input in [MoveInput::Button, MoveInput::Key] {
            let held = Rc::new(RefCell::new(rapid_moves::model()));
            let sent = Rc::new(RefCell::new(Vec::new()));
            let hold = Rc::new(HoldFirst::default());
            let read = Rc::clone(&held);
            let (answer, sink) = (Rc::clone(&hold), Rc::clone(&sent));
            let adapter = WinUiRuntimeAdapter::new();
            adapter.configure_preferences(
                rapid_moves::model(),
                Rc::new(move || read.borrow().clone()),
                Rc::new(|| OpenWindows::Unsupported),
                None,
                Rc::new(move |change| {
                    answer.before_answer();
                    rapid_moves::advance(&mut held.borrow_mut(), &change);
                    sink.borrow_mut().push(change);
                    Ok(())
                }),
            );
            adapter.activate_action(&preferences_page_action(section));
            let timeout = Duration::from_secs(6);
            let window = uia::wait_until(timeout, uia::process_window).expect("Preferences window");
            assert!(uia::bring_to_foreground(window));
            let later = format!(
                "Move the rule {} · all windows → Open on Workspace 1 later",
                RULES[0]
            );
            let first = layout_names[0].clone();
            let menu = menu.clone();
            hold.press_twice(move || match (section, input) {
                (SectionId::Rules, MoveInput::Button) => assert!(uia::invoke_named(window, &later)),
                (SectionId::Rules, MoveInput::Key) => {
                    assert!(focus(window, &later));
                    key(VK_SPACE, false);
                }
                (SectionId::Layouts, MoveInput::Key) => {
                    assert!(focus(window, &first));
                    key(VK_DOWN, true);
                }
                (SectionId::Layouts, MoveInput::Button) => {
                    assert!(uia::invoke_named(window, &menu));
                    assert!(
                        uia::wait_until(timeout, || uia::invoke_named(window, "Move later")
                            .then_some(()))
                        .is_some()
                    );
                }
                _ => unreachable!(),
            });
            let _ = uia::wait_until(timeout, || (sent.borrow().len() >= 2).then_some(()));
            let names = if section == SectionId::Rules {
                RULES.map(str::to_owned)
            } else {
                layout_names.clone()
            };
            let (order, moved_has_focus) = uia::with_uia(window, |automation, root| {
                let mut ranked = Vec::new();
                for (id, name) in names.iter().enumerate() {
                    let element = uia::named_element(automation, root, name)?;
                    // SAFETY: read only from UI Automation elements in the test window.
                    let (bounds, focused) = unsafe {
                        (
                            element.CurrentBoundingRectangle()?,
                            element.CurrentHasKeyboardFocus()?.as_bool(),
                        )
                    };
                    ranked.push((bounds.top, id, focused));
                }
                ranked.sort_by_key(|(top, _, _)| *top);
                Ok((std::array::from_fn(|at| ranked[at].1), ranked[2].2))
            })
            .expect("native rows and focus");
            rapid_moves::assert_native_move(section, input, &sent.borrow(), order, moved_has_focus);
            drop(adapter);
        }
    }
}
