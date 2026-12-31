// SPDX-License-Identifier: Elastic-2.0
//! The Context profiles page in the real WinUI window with the keyboard only: find the page, make
//! two profiles, change their order and delete one. Then the Window sessions page: Rename while a
//! shortcut is recorded. Real key events, and only to the window of this process.
#![cfg(windows)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    bring_to_foreground, click_at, has_named_element, process_window, pump_for, scroll_until,
    wait_until, with_uia,
};
use tessera_config::AppConfig;
use tessera_core::profiles::{ContextFacts, Fact, UnknownReason};
use tessera_i18n::Localizer;
use tessera_pro::preferences::profiles_pane::{ProfileChange, ProfileRow, ProfilesPaneModel};
use tessera_pro::preferences::window_sessions_pane::WindowSessionChange;
use tessera_pro::preferences::{profiles, window_sessions};
use tessera_ui::extension::{contributed_of, set_page_state};
use tessera_ui::preferences::navigation::{SectionId, build_search_index, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{TextArg, TextRef};
use tessera_ui::{ActionBus, ChangeFailure, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationValuePattern, TreeScope_Descendants,
    UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_EditControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_END,
    VK_RETURN, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, GetForegroundWindow, InternalGetWindowText,
};
use windows::core::Interface as _;

#[path = "../../../tessera-ui-windows/tests/common/mod.rs"]
mod common;

const WAIT: Duration = Duration::from_secs(20);
/// More steps than the window has controls.
const STEPS: usize = 140;

#[test]
fn the_profiles_page_works_with_the_keyboard_only() {
    if std::env::var_os("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Some(std::ffi::OsStr::new("1"))
    {
        eprintln!(
            "UNRUN: the_profiles_page_works_with_the_keyboard_only needs a disposable Windows desktop"
        );
        std::process::exit(3);
    }
    let _live = common::uia::live_window();
    let pages = tessera_pro_preview::for_capture_page("profiles").sections;
    let localizer = Localizer::with_locale("en");
    let search = localizer.text("ui-nav-search-placeholder");
    let new = localizer.text("ui-pe-new");
    let edit = localizer.text("ui-pe-edit");
    let down = localizer.text("ui-pe-down");
    let name = localizer.text("ui-pe-name");
    let save = localizer.text("ui-pe-save");
    let delete = localizer.text("ui-pe-delete");

    let config = Rc::new(RefCell::new(AppConfig::default()));
    let mut model = PreferencesModel::new(&localizer);
    tessera_pro_preview::reference(&mut model);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    set_page_state(&mut model, profiles::SECTION, &pane(&config.borrow()));
    let held = Rc::new(RefCell::new(model.clone()));
    let (read, write, saved) = (Rc::clone(&held), Rc::clone(&held), Rc::clone(&config));
    let adapter = Win32RuntimeAdapter::new();
    adapter.set_sections(pages);
    adapter.configure_preferences(
        model,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            if let Some(ProfileChange::Edit { edit, .. }) =
                contributed_of(&change, profiles::SECTION)
            {
                let mut config = saved.borrow_mut();
                config
                    .set_profiles(&edit)
                    .map_err(|error| ChangeFailure::Rejected(format!("{error:?}")))?;
                set_page_state(&mut write.borrow_mut(), profiles::SECTION, &pane(&config));
            }
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let window = wait_until(WAIT, process_window).expect("the window appears");
    let keys = Keys(window);
    let order = || names(&config.borrow());

    pump_for(Duration::from_secs(1));
    keys.tab_to(&search);
    let query = "context profiles";
    keys.type_text(query);
    wait_until(WAIT, || {
        (keys.typed().as_deref() == Some(query)).then_some(())
    })
    .unwrap_or_else(|| panic!("typed {query:?}, the search holds {:?}", keys.typed()));
    let first = build_search_index(&localizer)
        .offered(&held.borrow())
        .search(query)
        .into_iter()
        .next()
        .map(|hit| {
            let page = hit.entry.section.title(&localizer);
            format!("{} \u{b7} {page}", hit.entry.label)
        })
        .expect("the search knows the page");
    // The list is a window of its own, so the desktop root is the tree that holds it.
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    wait_until(WAIT, || has_named_element(desktop, &first).then_some(())).unwrap_or_else(|| {
        panic!(
            "the list has no {first:?}, the search holds {:?}",
            keys.typed()
        )
    });
    keys.press(VK_RETURN);
    wait_until(WAIT, || has_named_element(window, &new).then_some(())).unwrap_or_else(|| {
        panic!(
            "Return in the search opens the page, the focus is on {:?} and holds {:?}",
            keys.focused(),
            keys.typed()
        )
    });

    for (profile, expected) in [("desk", vec!["desk"]), ("sofa", vec!["sofa", "desk"])] {
        keys.tab_to(&new);
        keys.press(VK_SPACE);
        keys.shows(&save, "Space on New profile opens the sheet");
        keys.tab_to(&name);
        keys.type_text(profile);
        keys.tab_to(&save);
        keys.press(VK_SPACE);
        wait_until(WAIT, || (order() == expected).then_some(()))
            .unwrap_or_else(|| panic!("saved {profile:?}, the order is {:?}", order()));
        keys.hides(&save, "the sheet closes after the save");
    }

    // A button of a row says its profile too.
    keys.tab_to(&format!("{down}\nsofa"));
    keys.press(VK_SPACE);
    wait_until(WAIT, || (order() == ["desk", "sofa"]).then_some(()))
        .unwrap_or_else(|| panic!("after Move down the order is {:?}", order()));

    keys.tab_to(&format!("{edit}\nsofa"));
    keys.press(VK_SPACE);
    keys.shows(&delete, "Space on Edit profile opens the sheet");
    keys.tab_to(&delete);
    keys.press(VK_SPACE);
    pump_for(Duration::from_secs(1));
    assert_eq!(order().len(), 2, "Delete asks before it deletes");
    keys.tab_to(&delete);
    keys.press(VK_SPACE);
    wait_until(WAIT, || (order() == ["desk"]).then_some(()))
        .unwrap_or_else(|| panic!("after the answer the profiles are {:?}", order()));
}

/// A click on Rename ends the recording of a shortcut, and the letters typed next are the new name,
/// not a shortcut.
#[test]
fn rename_stops_a_recording_and_takes_the_typed_text() {
    const SESSION: &str = "work";
    const TYPED: &str = "evening";
    if std::env::var_os("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Some(std::ffi::OsStr::new("1"))
    {
        eprintln!(
            "UNRUN: rename_stops_a_recording_and_takes_the_typed_text needs a disposable Windows desktop"
        );
        std::process::exit(3);
    }
    let _live = common::uia::live_window();
    let pages = tessera_pro_preview::for_capture_page("window-sessions").sections;
    let localizer = Localizer::with_locale("en");
    let rename = localizer.text("ui-window-sessions-rename");
    let prompt = localizer.text("ui-shortcuts-recording-prompt");
    let recorder = TextRef::new(tessera_pro::i18n::ids::UI_WORKING_CHANGE_FOR)
        .arg("name", TextArg::Data(SESSION.to_owned()))
        .resolve(&localizer);

    let mut model = PreferencesModel::new(&localizer);
    tessera_pro_preview::reference(&mut model);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let sent: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
    let sink = Rc::clone(&sent);
    let adapter = Win32RuntimeAdapter::new();
    adapter.set_sections(pages);
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            sink.borrow_mut().push(change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(window_sessions::SECTION));
    let window = wait_until(WAIT, process_window).expect("the window appears");
    let keys = Keys(window);
    // The session is the first of the list, so its control is the first of that name.
    let click = |name: &str, kind: UIA_CONTROLTYPE_ID| {
        let at = scroll_until(window, WAIT, |automation, root| {
            first_on_screen(automation, root, name, kind)
        })
        .unwrap_or_else(|| panic!("{name:?} of type {} is on screen", kind.0));
        assert!(bring_to_foreground(window));
        assert!(
            click_at((at.left + at.right) / 2, (at.top + at.bottom) / 2),
            "{name:?} is clicked"
        );
    };
    click(&recorder, UIA_ButtonControlTypeId);
    keys.shows(&prompt, "the shortcut is recorded");
    click(&rename, UIA_ButtonControlTypeId);
    keys.hides(&prompt, "Rename ends the recording");
    click(&rename, UIA_EditControlTypeId);
    wait_until(WAIT, || {
        (keys.typed().as_deref() == Some(SESSION)).then_some(())
    })
    .unwrap_or_else(|| {
        panic!(
            "the field has the focus and the old name: {:?}",
            keys.typed()
        )
    });
    keys.press(VK_END);
    keys.type_text(TYPED);
    let expected = format!("{SESSION}{TYPED}");
    wait_until(WAIT, || {
        (keys.typed().as_deref() == Some(expected.as_str())).then_some(())
    })
    .unwrap_or_else(|| panic!("typed {TYPED:?}, the field holds {:?}", keys.typed()));
    assert!(
        !has_named_element(window, &prompt),
        "nothing is recorded again"
    );
    let changed = sent.borrow().iter().any(|change| {
        matches!(
            contributed_of(change, window_sessions::SECTION),
            Some(WindowSessionChange::Shortcut { .. })
        )
    });
    assert!(!changed, "no shortcut changes: {:?}", sent.borrow());
}

/// The place of the first element with this name and control type, in tree order, when it is on
/// screen.
fn first_on_screen(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
    kind: UIA_CONTROLTYPE_ID,
) -> windows::core::Result<RECT> {
    // SAFETY: plain reads over the live UI Automation tree.
    unsafe {
        let all = root.FindAll(
            TreeScope_Descendants,
            &common::uia::named_condition(automation, name)?,
        )?;
        for index in 0..all.Length()? {
            let element = all.GetElement(index)?;
            if element.CurrentControlType()? != kind {
                continue;
            }
            if element.CurrentIsOffscreen()?.as_bool() {
                break;
            }
            return element.CurrentBoundingRectangle();
        }
        Err(windows::core::Error::empty())
    }
}

/// What the page shows of `config`, as the session gives it with one monitor: a new profile then
/// has a condition and a change, and can be saved.
fn pane(config: &AppConfig) -> ProfilesPaneModel {
    let context = ContextFacts {
        outputs: Fact::Known(Vec::new()),
        local_time: Fact::Unknown(UnknownReason::Unsupported),
        focused_app: Fact::Known(None),
        network: Fact::Unknown(UnknownReason::Unsupported),
    };
    let facts = serde_json::json!({
        "revision": "", "context": context, "applications": [],
        "layouts": { "DP-1": "tall" }, "gap": 8, "padding": 0,
    });
    ProfilesPaneModel {
        rows: names(config)
            .into_iter()
            .map(|name| ProfileRow {
                name,
                ..ProfileRow::default()
            })
            .collect(),
        entries: config.profile_entries(),
        indices: config.profile_order(),
        facts: Some(serde_json::from_value(facts).expect("the facts of the page")),
        ..ProfilesPaneModel::default()
    }
}

/// The names of the profiles in the order of the page.
fn names(config: &AppConfig) -> Vec<String> {
    let entries = config.profile_entries();
    config
        .profile_order()
        .into_iter()
        .map(|index| {
            entries[index]["name"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// The keyboard, for the window of this process only.
struct Keys(HWND);

impl Keys {
    /// Another program can take the front at any time. The window gets one chance to come back, and
    /// no key goes to a window of another program.
    fn send(&self, keys: &[(VIRTUAL_KEY, bool)]) {
        // SAFETY: reads the foreground window.
        let front = || unsafe { GetForegroundWindow() };
        if front() != self.0 && !bring_to_foreground(self.0) {
            let mut title = [0u16; 128];
            // SAFETY: a plain query into a local buffer.
            let length = unsafe { InternalGetWindowText(front(), &mut title) }.max(0) as usize;
            panic!(
                "no key was sent: the window in front is {:?}",
                String::from_utf16_lossy(&title[..length])
            );
        }
        let events: Vec<INPUT> = keys
            .iter()
            .map(|(key, pressed)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: *key,
                        dwFlags: if *pressed {
                            Default::default()
                        } else {
                            KEYEVENTF_KEYUP
                        },
                        ..Default::default()
                    },
                },
            })
            .collect();
        // SAFETY: the events are initialized and live through the call.
        let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
        assert_eq!(sent as usize, events.len());
        pump_for(Duration::from_millis(150));
    }

    fn press(&self, key: VIRTUAL_KEY) {
        self.send(&[(key, true), (key, false)]);
    }

    /// Lowercase letters and spaces: their key codes are the uppercase characters.
    fn type_text(&self, text: &str) {
        for letter in text.bytes() {
            self.press(VIRTUAL_KEY(letter.to_ascii_uppercase().into()));
        }
    }

    /// The name of the button or field with the focus.
    fn focused(&self) -> Option<String> {
        with_uia(self.0, |automation, _| {
            // SAFETY: with_uia initializes COM for these reads of the focused element.
            unsafe {
                let element = automation.GetFocusedElement()?;
                let kind = element.CurrentControlType()?;
                if kind != UIA_ButtonControlTypeId && kind != UIA_EditControlTypeId {
                    return Err(windows::core::Error::empty());
                }
                Ok(element
                    .CurrentName()?
                    .display()
                    .to_string()
                    .replace('\r', ""))
            }
        })
    }

    /// The text of the field with the focus.
    fn typed(&self) -> Option<String> {
        with_uia(self.0, |automation, _| {
            // SAFETY: with_uia initializes COM for this read of the focused element.
            unsafe {
                let field = automation
                    .GetFocusedElement()?
                    .GetCurrentPattern(UIA_ValuePatternId)?
                    .cast::<IUIAutomationValuePattern>()?;
                Ok(field.CurrentValue()?.display().to_string())
            }
        })
    }

    /// Presses Tab until `name` has the focus.
    fn tab_to(&self, name: &str) {
        let mut passed = Vec::new();
        for _ in 0..STEPS {
            let at = self.focused();
            if at.as_deref() == Some(name) {
                return;
            }
            passed.push(at.unwrap_or_default());
            self.press(VK_TAB);
        }
        panic!("Tab does not reach {name:?}, it passed {passed:?}");
    }

    fn shows(&self, name: &str, what: &str) {
        wait_until(WAIT, || has_named_element(self.0, name).then_some(()))
            .unwrap_or_else(|| panic!("{what}, the focus is on {:?}", self.focused()));
    }

    fn hides(&self, name: &str, what: &str) {
        wait_until(WAIT, || (!has_named_element(self.0, name)).then_some(()))
            .unwrap_or_else(|| panic!("{what}, the focus is on {:?}", self.focused()));
    }
}
