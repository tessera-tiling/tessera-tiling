// SPDX-License-Identifier: GPL-3.0-or-later
//! The five-step slider of the main pane on the real WinUI control, moved by real keys and a real
//! pointer. The cases and the sizes are the ones every provider shares.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{TextArg, TextRef};
use tessera_ui::{ActionBus, PREFERENCES_RELOADED_ACTION, PreferencesHost};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    MAIN_PANE_KEPT_SIZES, main_pane_arrow_cases, main_pane_pointer_cases,
};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_TextControlTypeId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, VK_LEFT, VK_RIGHT, keybd_event,
};

use crate::common::uia;
use crate::winui_reorder_live::mouse_at;

const WAIT: Duration = Duration::from_secs(30);

/// The size a change asks for, on its own or for one monitor.
fn asked(change: &PreferencesChange) -> Option<u32> {
    match change {
        PreferencesChange::SetMainPaneRatio(size) => Some(*size),
        PreferencesChange::OnOutput { change, .. } => asked(change),
        _ => None,
    }
}

/// The value the core gives the knob of `size`.
fn knob(size: u32) -> f64 {
    let [first, .., last] = MAIN_PANE_SIZES;
    f64::from(size.clamp(first, last))
}

/// The Layouts page over a session that holds what the slider asks for.
struct Page {
    adapter: Win32RuntimeAdapter,
    held: Rc<RefCell<PreferencesModel>>,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
    window: HWND,
    localizer: Localizer,
    name: String,
}

impl Page {
    fn open(size: u32) -> Self {
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        model.main_pane_ratio_percent = size;
        let held = Rc::new(RefCell::new(model.clone()));
        let sent = Rc::new(RefCell::new(Vec::new()));
        let (read, write, sink) = (Rc::clone(&held), Rc::clone(&held), Rc::clone(&sent));
        let adapter = Win32RuntimeAdapter::new();
        adapter.configure_preferences(
            model,
            Rc::new(move || read.borrow().clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change| {
                if let Some(size) = asked(&change) {
                    write.borrow_mut().main_pane_ratio_percent = size;
                }
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        let window = uia::wait_until(WAIT, uia::process_window).expect("the window appears");
        let name = localizer.text(tessera_i18n::ids::UI_LABEL_MAIN_PANE_RATIO);
        let page = Self {
            adapter,
            held,
            sent,
            window,
            localizer,
            name,
        };
        page.waits_for(size, "the page opens");
        page
    }

    /// The session holds `size` from somewhere else, and the open page reads it again.
    fn hold(&self, size: u32) {
        self.held.borrow_mut().main_pane_ratio_percent = size;
        self.sent.borrow_mut().clear();
        self.adapter.activate_action(PREFERENCES_RELOADED_ACTION);
        self.waits_for(size, "the session holds the size");
    }

    /// The value and the help UI Automation reads from the slider, and the percentages drawn.
    fn read(&self) -> Option<(f64, String, Vec<String>)> {
        let value = uia::named_number(self.window, &self.name, false)?;
        uia::with_uia(self.window, |automation, root| {
            // SAFETY: plain reads over the live UI Automation tree.
            unsafe {
                let help = uia::number_element(automation, root, &self.name)?
                    .CurrentHelpText()?
                    .display()
                    .to_string();
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut drawn = Vec::new();
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_TextControlTypeId {
                        let text = element.CurrentName()?.display().to_string();
                        if let Some(number) = text.trim().strip_suffix('%') {
                            drawn.push(number.trim().to_owned());
                        }
                    }
                }
                Ok((value, help, drawn))
            }
        })
    }

    /// The knob, the words a screen reader says for the value and the drawn value are all `size`.
    fn waits_for(&self, size: u32, what: &str) {
        let spoken = TextRef::new(tessera_i18n::ids::UI_LAYOUTS_MAIN_PANE_SIZE_VALUE)
            .arg("value", TextArg::Count(size.into()))
            .resolve(&self.localizer);
        let shown = uia::wait_until(WAIT, || {
            let (value, help, drawn) = self.read()?;
            (value == knob(size) && help.contains(&spoken) && drawn.contains(&size.to_string()))
                .then_some(())
        });
        assert!(
            shown.is_some(),
            "{what}: want the knob at {}, the help {spoken:?} and {size} % drawn, UI Automation reads {:?}",
            knob(size),
            self.read()
        );
    }

    fn asked_sizes(&self) -> Vec<Option<u32>> {
        self.sent.borrow().iter().map(asked).collect()
    }

    /// The slider on the screen, scrolled into view.
    fn slider(&self) -> RECT {
        uia::scroll_until(self.window, WAIT, |automation, root| {
            let slider = uia::number_element(automation, root, &self.name)?;
            // SAFETY: plain reads of two live elements.
            unsafe {
                let (at, page) = (
                    slider.CurrentBoundingRectangle()?,
                    root.CurrentBoundingRectangle()?,
                );
                if slider.CurrentIsOffscreen()?.as_bool() || at.bottom > page.bottom {
                    return Err(windows::core::Error::empty());
                }
                Ok(at)
            }
        })
        .unwrap_or_else(|| {
            panic!(
                "the slider {:?} is not in view: {}",
                self.name,
                uia::tree_dump(self.window)
            )
        })
    }

    fn comes_to_front(&self) {
        assert!(
            uia::bring_to_foreground(self.window),
            "the window takes the foreground"
        );
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_arrow_keys_step_the_main_pane_slider() {
    let _live = uia::live_window();
    let cases = main_pane_arrow_cases();
    let page = Page::open(cases[0].initial);
    for case in cases {
        page.hold(case.initial);
        page.comes_to_front();
        uia::wait_until(WAIT, || {
            uia::named_number(page.window, &page.name, true)?;
            uia::with_uia(page.window, |automation, _| {
                // SAFETY: a plain read of the focused element.
                Ok(unsafe { automation.GetFocusedElement()?.CurrentName()? } == *page.name)
            })?
            .then_some(())
        })
        .expect("the slider takes the keyboard focus");
        let key = if case.increase { VK_RIGHT } else { VK_LEFT };
        // SAFETY: the test window is in front, with the slider focused.
        unsafe {
            keybd_event(key.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(key.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        page.waits_for(case.expected, &format!("{case:?}"));
        assert_eq!(page.asked_sizes(), [Some(case.expected)], "{case:?}");
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_press_on_the_track_and_a_drag_move_the_main_pane_slider() {
    let _live = uia::live_window();
    let cases = main_pane_pointer_cases();
    let page = Page::open(cases[0].initial);
    for case in cases {
        for drag in [false, true] {
            let what = format!("{case:?} drag={drag}");
            page.hold(case.initial);
            page.comes_to_front();
            let slider = page.slider();
            let y = (slider.top + slider.bottom) / 2;
            let width = f64::from(slider.right - slider.left);
            let to = slider.left + (width * case.at).round() as i32;
            let from = if drag {
                // The centre of the knob stays half of `SliderHorizontalThumbWidth` (18) inside.
                let inset = f64::from(uia::px(page.window, 9));
                let (low, high) = (knob(0), knob(u32::MAX));
                let part = (knob(case.initial) - low) / (high - low);
                slider.left + (inset + (width - 2.0 * inset) * part).round() as i32
            } else {
                to
            };
            mouse_at(from, y, MOUSE_EVENT_FLAGS(0));
            mouse_at(from, y, MOUSEEVENTF_LEFTDOWN);
            for step in 1..=20 {
                mouse_at(from + (to - from) * step / 20, y, MOUSE_EVENT_FLAGS(0));
            }
            mouse_at(to, y, MOUSEEVENTF_LEFTUP);
            page.waits_for(case.expected, &what);
            let asked = page.asked_sizes();
            assert_eq!(asked.last(), Some(&Some(case.expected)), "{what}");
            assert!(
                asked
                    .iter()
                    .all(|size| size.is_some_and(|size| MAIN_PANE_SIZES.contains(&size))),
                "{what}: the slider asks for its steps alone: {asked:?}"
            );
        }
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_size_between_or_outside_the_steps_is_shown_and_kept() {
    let _live = uia::live_window();
    let page = Page::open(MAIN_PANE_KEPT_SIZES[0]);
    for size in MAIN_PANE_KEPT_SIZES {
        page.hold(size);
        // Long enough for the page to read the session again by itself.
        uia::pump_for(tessera_ui::application::FOLLOW_REFRESH * 3);
        page.waits_for(size, "the size stays");
        let asked = page.asked_sizes();
        assert!(
            asked.is_empty(),
            "nobody moved the slider from {size}: {asked:?}"
        );
        assert_eq!(page.held.borrow().main_pane_ratio_percent, size);
    }
}

/// WinUI fills the track with the control accent of the system, which the core resolves for the
/// other marks of the window too. Blue is also the fallback of both, so it proves nothing.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_filled_part_of_the_track_is_the_accent_of_the_core() {
    const TEST: &str = "the_filled_part_of_the_track_is_the_accent_of_the_core";
    let _live = uia::live_window();
    let page = Page::open(MAIN_PANE_KEPT_SIZES[0]);
    let slider = page.slider();
    let (width, height) = (slider.right - slider.left, slider.bottom - slider.top);
    // The pointer gives the track another state.
    mouse_at(slider.left, slider.top - height, MOUSE_EVENT_FLAGS(0));
    uia::pump_for(Duration::from_secs(1));
    let shot = uia::Printed::of(page.window);
    let ground = shot.at(slider.left - 2, slider.top);
    let dark = ground.iter().sum::<i32>() < 3 * 128;
    let accent = tessera_ui_platform_windows::system_raw_accent(dark);
    if accent[2] > accent[0].max(accent[1]) {
        tessera_ui_test_support::test_support::test_env::exit_unrun(
            TEST,
            "a Windows accent that is not blue",
            &format!("the accent of Windows is {accent:?}"),
        );
    }
    let paints = |x: i32| {
        (slider.top..slider.bottom).any(|y| {
            let seen = shot.at(x, y);
            (0..3).all(|c| (seen[c] - i32::from(accent[c])).abs() <= 3)
        })
    };
    let columns = |from: i32, to: i32| {
        (from..to)
            .step_by(4)
            .filter(|&x| !paints(x))
            .collect::<Vec<_>>()
    };
    // The knob of 57 % is past the middle of the track and before its last fifth.
    let filled = columns(slider.left + width / 10, slider.left + width / 2);
    assert!(
        filled.is_empty(),
        "columns of the filled part without {accent:?}: {filled:?}"
    );
    let rest = (slider.left + width * 4 / 5, slider.right - width / 20);
    assert_eq!(
        columns(rest.0, rest.1).len(),
        (rest.0..rest.1).step_by(4).len(),
        "the part after the knob is not filled with {accent:?}"
    );
}
