// SPDX-License-Identifier: GPL-3.0-or-later
//! The XAML objects stay on the window thread. Only the measured values cross.
use super::*;
use std::sync::Mutex;
use std::time::Duration;
use tessera_ui::EnvironmentAppearance;
use tessera_ui_platform_windows::{WindowsEnvironmentAppearance, contrast_theme};
use tessera_ui_test_support::conformance::guide::{Value, fixture, json, verify};
use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_IsDialogPropertyId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_ESCAPE, keybd_event,
};
use windows_reactor::test::inspection::{Element, canvas};

#[path = "../../tests/common/mod.rs"]
mod common;
use common::uia::{
    bring_to_foreground, invoke_button, largest_live_button, process_window, wait_until, with_uia,
};

const WAIT: Duration = Duration::from_secs(15);
static REQUEST: Mutex<Option<std::sync::mpsc::Sender<Value>>> = Mutex::new(None);

fn label(element: Element) -> Option<Element> {
    if element.is_text() {
        Some(element)
    } else {
        element.children().into_iter().find_map(label)
    }
}

fn cell(tile: Element) -> Option<Value> {
    let child = tile.children().into_iter().next()?;
    let edit = child.is_button();
    let (x, y) = tile.position();
    let (width, height) = tile.size();
    // A picture with a badge is the first child of the grid that holds both.
    if child.is_picture() || child.children().iter().any(Element::is_picture) {
        return Some(
            json!({"text":"","name":tile.name(),"edit":false,"drawing":true,
            "x":x as i32,"y":y as i32,"width":width as i32,"height":height as i32,
            "radius":tile.radius() as i32,"fill":tile.fill(),
            "line":tile.outline().map(|(n,c)|(n as i32,c))}),
        );
    }
    let text = label(child)?;
    Some(
        json!({"drawing":false,"text":text.text(),"name":tile.name(),"edit":edit,
        "x":x as i32,"y":y as i32,"width":width as i32,"height":height as i32,
        "radius":tile.radius() as i32,"size":text.font_size() as i32,"ink":text.ink(),
        "fill":tile.fill(),"line":tile.outline().map(|(n,c)|(n as i32,c))}),
    )
}

pub(super) fn on_tick() {
    let mut slot = REQUEST.lock().unwrap();
    if slot.is_none() {
        return;
    }
    let Some(canvas) = canvas() else {
        return;
    };
    let Some(cells) = canvas
        .children()
        .into_iter()
        .map(cell)
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    if cells.is_empty() {
        return;
    }
    let (width, height) = canvas.size();
    let _ = slot
        .take()
        .unwrap()
        .send(json!({"cells":cells,"width":width as i32,"height":height as i32}));
}

fn observe() -> Value {
    let window = wait_until(WAIT, process_window).unwrap();
    let (title, is_dialog) = wait_until(WAIT, || {
        with_uia(window, |automation, root| {
            // SAFETY: the root and descendants belong to the live test window.
            unsafe {
                let title = String::from_utf16_lossy(&root.CurrentName()?);
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut is_dialog = false;
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    if String::from_utf16_lossy(&element.CurrentName()?) == title {
                        let value = element.GetCurrentPropertyValue(UIA_IsDialogPropertyId)?;
                        is_dialog |= bool::try_from(&value).unwrap_or(false);
                    }
                }
                Ok((title, is_dialog))
            }
        })
    })
    .unwrap();
    let (send, recv) = std::sync::mpsc::channel();
    *REQUEST.lock().unwrap() = Some(send);
    let mut frame = recv.recv_timeout(WAIT).expect("WinUI canvas paint");
    frame["title"] = json!(title);
    frame["role"] = json!(if is_dialog { "dialog" } else { "other" });
    frame
}

/// Only in the isolated Windows test desktop. Always release simulated modifiers.
struct Keys(Vec<u8>);
impl Keys {
    fn down(&self) {
        for key in &self.0 {
            // SAFETY: valid virtual key codes on the dedicated test desktop.
            unsafe { keybd_event(*key, 0, KEYBD_EVENT_FLAGS(0), 0) };
        }
    }
}
impl Drop for Keys {
    fn drop(&mut self) {
        for key in self.0.iter().rev() {
            // SAFETY: pair each down event with its matching release.
            unsafe { keybd_event(*key, 0, KEYEVENTF_KEYUP, 0) };
        }
    }
}

fn terminal(guide: &mut Guide) -> PanelEvent {
    wait_until(WAIT, || {
        guide.event().filter(|e| !matches!(e, PanelEvent::Held(_)))
    })
    .unwrap()
}

/// The panel has colours of its own in both appearances, so one desktop shows the two; a contrast
/// theme replaces them.
#[test]
#[ignore = "requires an isolated Windows VM desktop"]
fn shortcuts_panel_reads_winui_elements() {
    let desktop = WindowsEnvironmentAppearance::default().color_scheme();
    let palette = contrast_theme().map(contrast);
    let modes: &[&str] = if palette.is_some() {
        &["contrast"]
    } else {
        &["light", "dark"]
    };
    for mode in modes {
        eprintln!("shortcuts panel: {mode} on a {desktop:?} desktop");
        reads_winui_elements(mode, palette);
        wait_until(WAIT, || process_window().is_none().then_some(())).unwrap();
    }
}

fn reads_winui_elements(mode: &str, palette: Option<Contrast>) {
    let mut panel = fixture(mode);
    let mut guide = Guide::new();
    guide.show(&panel);
    let idle = observe();
    let window = process_window().unwrap();
    assert!(bring_to_foreground(window));
    let k = panel.bands[0].chord;
    let keys = Keys(
        [
            (k.ctrl, VK_CONTROL),
            (k.alt, VK_MENU),
            (k.shift, VK_SHIFT),
            (k.meta, VK_LWIN),
        ]
        .into_iter()
        .filter_map(|(on, key)| on.then_some(key.0 as u8))
        .collect(),
    );
    keys.down();
    let held = wait_until(WAIT, || {
        guide
            .event()
            .filter(|e| matches!(e,PanelEvent::Held(h) if *h==k))
    })
    .unwrap();
    panel.held = k;
    guide.show(&panel);
    let lit = observe();
    drop(keys);
    panel.held = Default::default();
    let released = wait_until(WAIT, || {
        guide
            .event()
            .filter(|e| matches!(e,PanelEvent::Held(h) if *h==panel.held))
    })
    .unwrap();
    guide.show(&panel);
    let plain = observe();
    let action = plain["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["edit"] == true)
        .unwrap();
    assert!(invoke_button(window, action["text"].as_str().unwrap()));
    let change = terminal(&mut guide);
    wait_until(WAIT, || process_window().is_none().then_some(())).unwrap();
    let mut second = Guide::new();
    second.show(&panel);
    let other = wait_until(WAIT, process_window).unwrap();
    assert!(bring_to_foreground(other));
    observe();
    Keys(vec![VK_ESCAPE.0 as u8]).down();
    let closed = terminal(&mut second);
    verify(
        "winui",
        mode,
        palette,
        [idle, lit, plain],
        [held, released, change, closed],
    );
}

/// Nobody touches the panel before Esc, so only the panel itself can have come to the front and
/// taken the keyboard.
#[test]
#[ignore = "requires an isolated Windows VM desktop"]
fn each_opening_takes_the_keyboard_once() {
    let mut panel = fixture("dark");
    for opening in 1..=2 {
        let mut guide = Guide::new();
        guide.show(&panel);
        observe();
        let window = process_window().unwrap();
        // SAFETY: reads the foreground window.
        let front = || (unsafe { GetForegroundWindow() } == window).then_some(());
        wait_until(WAIT, front).unwrap_or_else(|| panic!("opening {opening} is behind"));
        Keys(vec![VK_ESCAPE.0 as u8]).down();
        assert!(
            matches!(terminal(&mut guide), PanelEvent::Closed),
            "opening {opening}"
        );
        wait_until(WAIT, || process_window().is_none().then_some(())).unwrap();
    }

    let mut guide = Guide::new();
    guide.show(&panel);
    let edit = observe()["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["edit"] == true)
        .and_then(|cell| cell["text"].as_str().map(str::to_owned))
        .unwrap();
    let window = process_window().unwrap();
    assert!(bring_to_foreground(window));
    let on_edit = |take: bool| {
        with_uia(window, |automation, root| {
            // SAFETY: plain calls on the live button under test.
            unsafe {
                let button = largest_live_button(automation, root, &edit)?;
                if take {
                    button.SetFocus()?;
                }
                Ok(button.CurrentHasKeyboardFocus()?.as_bool())
            }
        }) == Some(true)
    };
    on_edit(true);
    wait_until(WAIT, || on_edit(false).then_some(())).expect("the button has the keyboard");
    panel.held = panel.bands[0].chord;
    guide.show(&panel);
    observe();
    assert!(
        on_edit(false),
        "a new scene leaves the keyboard where it is"
    );
    guide.close();
    wait_until(WAIT, || process_window().is_none().then_some(())).unwrap();
}
