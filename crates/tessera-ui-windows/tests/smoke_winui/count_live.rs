// SPDX-License-Identifier: GPL-3.0-or-later
//! The number of main windows (`tessera_app_test_support::count_live`) in the WinUI window under
//! the pointer and the keyboard of the desktop, over the real session with two windows of the test.

use std::rc::Rc;

use tessera_app_test_support::count_live::{CountPage, End, count_moves_the_windows};
use tessera_app_test_support::undo_live::{Desk, TITLES};
use tessera_i18n::Localizer;
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::TreeScope_Descendants;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_A,
    VK_CONTROL, VK_RETURN, VK_TAB,
};

use super::undo_live::{frame, open_form};
use crate::common::uia;

/// The parts of a WinUI number box, by their automation ids.
const UP: &str = "UpSpinButton";
const DOWN: &str = "DownSpinButton";
const TEXT: &str = "InputBox";

struct WinUiCount {
    name: String,
    /// The scroll place of the next look for a part that is not on screen.
    places: std::iter::Cycle<std::array::IntoIter<f64, 3>>,
}

impl WinUiCount {
    /// The middle of a part of the number box and whether it has the keyboard focus. A part that
    /// is off screen scrolls the page for the next look.
    fn part(&mut self, window: HWND, id: &str) -> Option<((i32, i32), bool)> {
        let found = uia::with_uia(window, |automation, root| {
            let number = uia::number_element(automation, root, &self.name)?;
            // SAFETY: plain reads of the live UI Automation tree.
            unsafe {
                let parts =
                    number.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..parts.Length()? {
                    let part = parts.GetElement(index)?;
                    if part.CurrentAutomationId()? == *id && !part.CurrentIsOffscreen()?.as_bool() {
                        let rect = part.CurrentBoundingRectangle()?;
                        let x = if id == TEXT {
                            let inset = ((rect.right - rect.left) / 4).clamp(1, 12);
                            rect.left + inset
                        } else {
                            (rect.left + rect.right) / 2
                        };
                        let target = (x, (rect.top + rect.bottom) / 2);
                        return Ok((target, part.CurrentHasKeyboardFocus()?.as_bool()));
                    }
                }
            }
            Err(windows::core::Error::empty())
        });
        if found.is_none() {
            let place = self.places.next()?;
            uia::with_uia(window, |automation, root| {
                uia::scroll_to(automation, root, place)
            });
        }
        found
    }

    fn click(&mut self, id: &str) -> bool {
        let Some(window) = uia::process_window() else {
            return false;
        };
        let Some(((x, y), _)) = self.part(window, id) else {
            return false;
        };
        uia::bring_to_foreground(window) && uia::click_at(x, y)
    }
}

/// Sends each key press (`true`) and release in order through the input queue.
fn send_keys(events: &[(VIRTUAL_KEY, bool)]) -> bool {
    let inputs: Vec<INPUT> = events
        .iter()
        .map(|&(key, down)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if down {
                        Default::default()
                    } else {
                        KEYEVENTF_KEYUP
                    },
                    ..Default::default()
                },
            },
        })
        .collect();
    // SAFETY: the records live through the synchronous call, and the size is theirs.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize == inputs.len() }
}

impl CountPage for WinUiCount {
    fn shown_count(&self) -> Option<u32> {
        uia::named_number(uia::process_window()?, &self.name, false)
            .map(|value| value.round() as u32)
    }

    fn press(&mut self, more: bool, _: Option<(i32, i32)>) -> bool {
        self.click(if more { UP } else { DOWN })
    }

    fn has_box(&self) -> bool {
        true
    }

    fn type_in(&mut self, count: u32, end: End, _: Option<(i32, i32)>) -> bool {
        let Some(window) = uia::process_window() else {
            return false;
        };
        let Some((_, focused)) = self.part(window, TEXT) else {
            return false;
        };
        if !focused {
            // The next look types, once the click has given the box the focus.
            self.click(TEXT);
            return false;
        }
        let digit = VIRTUAL_KEY(0x30 + u16::try_from(count).expect("one digit"));
        let last = match end {
            End::Return => Some(VK_RETURN),
            End::Leave => Some(VK_TAB),
            End::Open => None,
        };
        let mut keys = vec![
            (VK_CONTROL, true),
            (VK_A, true),
            (VK_A, false),
            (VK_CONTROL, false),
            (digit, true),
            (digit, false),
        ];
        keys.extend(last.into_iter().flat_map(|key| [(key, true), (key, false)]));
        send_keys(&keys)
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn windows_count_moves_the_windows() {
    let _live = uia::live_window();
    let forms = TITLES.map(open_form);
    let windows: Vec<HWND> = forms.iter().map(|(_, window)| *window).collect();
    let page = WinUiCount {
        name: Localizer::with_locale("en").text("ui-label-main-pane-count"),
        places: [0.0, 50.0, 100.0].into_iter().cycle(),
    };
    let desk = Desk::live().expect("the Windows session");
    let result = count_moves_the_windows(
        "Windows (WinUI)",
        Rc::new(Win32RuntimeAdapter::new()),
        &desk,
        page,
        move || windows.iter().map(|window| frame(*window)).collect(),
    );
    drop(forms);
    assert_eq!(result, Ok(()));
}
