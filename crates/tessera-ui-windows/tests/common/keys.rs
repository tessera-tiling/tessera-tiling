// SPDX-License-Identifier: GPL-3.0-or-later
//! Real key events for one window of this process, and what UI Automation reads of its controls.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationSelectionItemPattern, TreeScope_Descendants,
    UIA_CONTROLTYPE_ID, UIA_HeadingLevelPropertyId, UIA_SelectionItemPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::Interface as _;

use super::uia::{bring_to_foreground, process_windows, pump_for, wait_until, with_uia};

/// More steps than a window has controls.
const STEPS: usize = 160;

/// One element as assistive technology reads it. The rectangle is in physical screen pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub name: String,
    pub id: String,
    pub help: String,
    pub kind: UIA_CONTROLTYPE_ID,
    pub bounds: RECT,
    pub offscreen: bool,
    pub enabled: bool,
    /// `None` for an element that is no choice of a list.
    pub selected: Option<bool>,
    /// The level of a heading, 1 for the highest.
    pub heading: Option<i32>,
}

/// # Safety
/// COM is initialized on this thread, as [`with_uia`] does.
unsafe fn read(element: &IUIAutomationElement) -> windows::core::Result<Read> {
    // SAFETY: plain reads of a live element; the caller initialized COM.
    unsafe {
        let selected = element
            .GetCurrentPattern(UIA_SelectionItemPatternId)
            .and_then(|pattern| pattern.cast::<IUIAutomationSelectionItemPattern>())
            .and_then(|pattern| pattern.CurrentIsSelected())
            .ok()
            .map(|selected| selected.as_bool());
        // HeadingLevel_None is 80050, and HeadingLevel1 follows it.
        let heading = element
            .GetCurrentPropertyValue(UIA_HeadingLevelPropertyId)
            .ok()
            .and_then(|value| i32::try_from(&value).ok())
            .map(|value| value - 80050)
            .filter(|level| *level > 0);
        Ok(Read {
            name: element.CurrentName()?.display().to_string(),
            id: element.CurrentAutomationId()?.display().to_string(),
            help: element.CurrentHelpText()?.display().to_string(),
            kind: element.CurrentControlType()?,
            bounds: element.CurrentBoundingRectangle()?,
            offscreen: element.CurrentIsOffscreen()?.as_bool(),
            enabled: element.CurrentIsEnabled()?.as_bool(),
            selected,
            heading,
        })
    }
}

/// Every element of `window`, in the order of the tree. An element that goes away during the walk
/// is left out.
pub fn elements(window: HWND) -> Vec<Read> {
    with_uia(window, |automation, root| {
        // SAFETY: `with_uia` initialized COM; the indexes stay below the length of the same list.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            Ok((0..all.Length()?)
                .filter_map(|index| read(&all.GetElement(index).ok()?).ok())
                .collect())
        }
    })
    .unwrap_or_default()
}

/// The element that has the keyboard.
pub fn focused(window: HWND) -> Option<Read> {
    // SAFETY: `with_uia` initialized COM for this read.
    with_uia(window, |automation, _| unsafe {
        read(&automation.GetFocusedElement()?)
    })
}

fn in_front(window: HWND) -> bool {
    // SAFETY: reads the foreground window.
    unsafe { GetForegroundWindow() == window }
}

fn send(window: HWND, keys: &[(VIRTUAL_KEY, u16, KEYBD_EVENT_FLAGS)]) {
    assert!(
        in_front(window) || bring_to_foreground(window),
        "no key was sent: another window is in front of {:?}",
        process_windows()
    );
    inject(keys);
    // The window answers a key in its own message loop; no event says that it did.
    pump_for(Duration::from_millis(150));
}

fn inject(keys: &[(VIRTUAL_KEY, u16, KEYBD_EVENT_FLAGS)]) {
    let events: Vec<INPUT> = keys
        .iter()
        .map(|(key, scan, flags)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: *key,
                    wScan: *scan,
                    dwFlags: *flags,
                    ..Default::default()
                },
            },
        })
        .collect();
    // SAFETY: the events are initialized and live through the call.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, events.len(), "Windows takes every key");
}

/// Presses `key` with `held` down. Another program can take the front at any time: the window gets
/// one chance to come back, and no key goes to a window of another program.
pub fn press_with(window: HWND, held: &[VIRTUAL_KEY], key: VIRTUAL_KEY) {
    let down = KEYBD_EVENT_FLAGS::default();
    let mut keys: Vec<_> = held.iter().map(|key| (*key, 0, down)).collect();
    keys.extend([(key, 0, down), (key, 0, KEYEVENTF_KEYUP)]);
    keys.extend(held.iter().rev().map(|key| (*key, 0, KEYEVENTF_KEYUP)));
    send(window, &keys);
}

/// Holds `modifier` and `key` as a finger does: `times` key-downs, `every` apart, and the key-ups
/// after the last one. Answers how many key-downs went out: none goes to another program.
pub fn hold(
    window: HWND,
    modifier: VIRTUAL_KEY,
    key: VIRTUAL_KEY,
    times: usize,
    every: Duration,
) -> usize {
    assert!(
        in_front(window) || bring_to_foreground(window),
        "no key was sent: another window is in front of {:?}",
        process_windows()
    );
    let down = KEYBD_EVENT_FLAGS::default();
    inject(&[(modifier, 0, down)]);
    let sent = (0..times)
        .take_while(|at| {
            if *at > 0 {
                pump_for(every);
            }
            let front = in_front(window);
            if front {
                inject(&[(key, 0, down)]);
            }
            front
        })
        .count();
    inject(&[(key, 0, KEYEVENTF_KEYUP), (modifier, 0, KEYEVENTF_KEYUP)]);
    sent
}

pub fn press(window: HWND, key: VIRTUAL_KEY) {
    press_with(window, &[], key);
}

/// Types `text` as a keyboard of any layout does.
pub fn type_text(window: HWND, text: &str) {
    let keys: Vec<_> = text
        .encode_utf16()
        .flat_map(|unit| {
            [
                (VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE),
                (VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]
        })
        .collect();
    send(window, &keys);
}

/// Presses Tab until `wanted` holds for the element with the keyboard, and gives that element.
pub fn tab_to(window: HWND, what: &str, wanted: impl Fn(&Read) -> bool) -> Read {
    let mut passed = Vec::new();
    for _ in 0..STEPS {
        if let Some(at) = focused(window) {
            if wanted(&at) {
                return at;
            }
            passed.push(at.name);
        }
        press(window, VK_TAB);
    }
    panic!("Tab does not reach {what}, it passed {passed:?}");
}

/// Waits until `wanted` holds for the element with the keyboard.
pub fn focus_when(window: HWND, what: &str, wanted: impl Fn(&Read) -> bool) -> Read {
    wait_until(Duration::from_secs(20), || focused(window).filter(&wanted)).unwrap_or_else(|| {
        panic!(
            "{what} does not get the focus, it is on {:?}",
            focused(window)
        )
    })
}
