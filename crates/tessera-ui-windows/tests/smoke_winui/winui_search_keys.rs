// SPDX-License-Identifier: GPL-3.0-or-later
//! The search of the Preferences window by the keyboard only: Ctrl+K puts the focus into the
//! field and Return opens a result, with real keys on the live window.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{
    SearchMatch, SectionId, build_search_index, preferences_page_action,
};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost, RESET_LAYOUTS_ACTION};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationTextEditPattern, IUIAutomationValuePattern, TreeScope_Descendants,
    UIA_EditControlTypeId, UIA_ListItemControlTypeId, UIA_TextEditPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_F7, VK_LWIN, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetDesktopWindow, GetWindowThreadProcessId};

use crate::common::uia;

const WAIT: Duration = Duration::from_secs(15);
const QUERY: &str = "gap";

struct Open {
    /// Kept: the window belongs to it.
    adapter: Win32RuntimeAdapter,
    window: HWND,
    texts: Localizer,
    hits: Vec<SearchMatch>,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
}

fn open(page: SectionId) -> Open {
    open_with(page, true, "en")
}

/// With the margins off the gap controls are disabled.
fn open_with(page: SectionId, margins: bool, locale: &str) -> Open {
    let adapter = Win32RuntimeAdapter::new();
    let texts = Localizer::with_locale(locale);
    let mut model = PreferencesModel::new(&texts);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.general.window_margins = margins;
    let hits = build_search_index(&texts).offered(&model).search(QUERY);
    let snapshot = model.clone();
    let sent: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
    let kept = Rc::clone(&sent);
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            kept.borrow_mut().push(change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(page));
    let window = uia::wait_until(WAIT, uia::process_window).expect("the window appears");
    Open {
        adapter,
        window,
        texts,
        hits,
        sent,
    }
}

impl Open {
    /// Presses `keys` one after the other, each with Control held when `control` says so.
    fn press(&self, keys: &[VIRTUAL_KEY], control: bool) {
        self.press_with(keys, control.then_some(VK_CONTROL));
    }

    fn press_with(&self, keys: &[VIRTUAL_KEY], modifier: Option<VIRTUAL_KEY>) {
        let event = |key: VIRTUAL_KEY, up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    ..Default::default()
                },
            },
        };
        let mut inputs = Vec::new();
        for key in keys {
            if let Some(modifier) = modifier {
                inputs.push(event(modifier, false));
            }
            inputs.extend([event(*key, false), event(*key, true)]);
            if let Some(modifier) = modifier {
                inputs.push(event(modifier, true));
            }
        }
        assert!(
            uia::bring_to_foreground(self.window),
            "the window never came to the front for the key input"
        );
        // SAFETY: the events live through the call, and the window in front takes them.
        let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
        assert_eq!(sent as usize, inputs.len(), "the desktop takes the keys");
    }

    /// The name of the element with the keyboard focus, and whether it is a text field.
    fn focused(&self) -> (String, bool) {
        uia::with_uia(self.window, |automation, _| {
            // SAFETY: `with_uia` keeps COM initialized for these reads.
            unsafe {
                let element = automation.GetFocusedElement()?;
                Ok((
                    element.CurrentName()?.display().to_string(),
                    element.CurrentControlType()? == UIA_EditControlTypeId,
                ))
            }
        })
        .unwrap_or_default()
    }

    fn in_search(&self) -> bool {
        self.focused() == (self.texts.text("ui-nav-search-placeholder"), true)
    }

    fn wait_for(&self, what: &str, probe: impl Fn() -> bool) {
        assert!(
            uia::wait_until(WAIT, || probe().then_some(())).is_some(),
            "{what}; the focus is on {:?}",
            self.focused()
        );
    }

    /// Ctrl+K, then the word: the results are listed.
    fn search(&self) {
        self.press(&[VIRTUAL_KEY(u16::from(b'K'))], true);
        self.wait_for("Ctrl+K puts the focus into the search field", || {
            self.in_search()
        });
        self.press(&[VIRTUAL_KEY(u16::from(b'A'))], true);
        let word: Vec<_> = QUERY
            .to_uppercase()
            .bytes()
            .map(|letter| VIRTUAL_KEY(u16::from(letter)))
            .collect();
        self.press(&word, false);
        let first = self.shown(0);
        self.wait_for("the results are listed", || {
            // The list is a window of its own, so the desktop root is the tree that holds it.
            // SAFETY: the desktop window is always live.
            uia::has_named_element(unsafe { GetDesktopWindow() }, &first)
        });
    }

    /// The line the list shows for the result `index`.
    fn shown(&self, index: usize) -> String {
        let entry = &self.hits[index].entry;
        format!(
            "{} \u{b7} {}",
            entry.label,
            entry.section.title(&self.texts)
        )
    }

    fn on_result(&self, index: usize) -> bool {
        self.focused().0.starts_with(&self.hits[index].entry.label)
    }
}

/// The whole way by the keyboard, in the form the window has now.
fn a_result_opens_by_the_keyboard() {
    let open = open(SectionId::Rules);
    assert!(open.hits.len() > 1, "{QUERY} has two results or more");
    open.wait_for("the page is shown", || {
        uia::has_named_element(open.window, &open.texts.text("ui-rules-new"))
    });

    open.search();
    open.press(&[VK_RETURN], false);
    open.wait_for("Return opens the first result", || open.on_result(0));

    // An arrow marks a result and opens nothing; Return opens the marked one, once.
    open.search();
    open.press(&[VK_DOWN, VK_DOWN], false);
    uia::pump_for(Duration::from_secs(1));
    assert!(
        open.in_search(),
        "an arrow opens nothing; the focus is on {:?}",
        open.focused()
    );
    open.press(&[VK_RETURN], false);
    open.wait_for("Return opens the marked result", || open.on_result(1));
    uia::pump_for(Duration::from_secs(1));
    assert!(open.on_result(1), "the focus is on {:?}", open.focused());
    assert!(
        open.sent.borrow().is_empty(),
        "Return changes no setting: {:?}",
        open.sent.borrow()
    );
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_result_opens_by_the_keyboard_in_the_wide_window() {
    let _live = uia::live_window();
    a_result_opens_by_the_keyboard();
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_result_opens_by_the_keyboard_in_the_narrow_window() {
    let _live = uia::live_window();
    let _restore = crate::common::work_area::narrow_work_area();
    a_result_opens_by_the_keyboard();
}

#[test]
#[ignore = "Tier 4: requires a live Windows desktop with a Japanese IME active"]
fn ime_confirmation_does_not_open_a_search_result() {
    use tessera_app_test_support::test_env::unrun;
    const TEST: &str = "ime_confirmation_does_not_open_a_search_result";
    let _live = uia::live_window();
    let open = open_with(SectionId::Rules, true, "ja");
    let placeholder = open.texts.text("ui-nav-search-placeholder");
    open.wait_for("the search field gets focus", || {
        open.in_search()
            || uia::with_uia(open.window, |automation, root| {
                let name = uia::named_condition(automation, &placeholder)?;
                // SAFETY: the root and condition are live on the UI Automation apartment.
                unsafe { root.FindFirst(TreeScope_Descendants, &name)?.SetFocus() }
            })
            .is_some_and(|()| open.in_search())
    });
    let japanese_is_active = || {
        // SAFETY: this queries the input locale of the thread that owns the live window.
        unsafe {
            GetKeyboardLayout(GetWindowThreadProcessId(open.window, None)).0 as usize & 0xffff
                == 0x0411
        }
    };
    if !japanese_is_active() {
        open.press_with(&[VK_SPACE], Some(VK_LWIN));
        if uia::wait_until(Duration::from_secs(3), || {
            japanese_is_active().then_some(())
        })
        .is_none()
        {
            unrun(
                TEST,
                "Japanese input method",
                "Win+Space did not activate Japanese input for Preferences",
            );
        }
    }
    let field_value = || {
        uia::with_uia(open.window, |automation, _| {
            // SAFETY: UI Automation owns the focused element and returns its text by value.
            unsafe {
                automation
                    .GetFocusedElement()?
                    .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?
                    .CurrentValue()
            }
        })
    };
    open.press(&[VK_CAPITAL], true);
    uia::pump_for(Duration::from_millis(250));
    let keys = b"MAUSU".map(|letter| VIRTUAL_KEY(u16::from(letter)));
    open.press(&keys, false);
    uia::pump_for(Duration::from_millis(250));
    let before_conversion = field_value();
    open.press(&[VK_F7], false);
    let composing = || {
        uia::with_uia(open.window, |automation, _| {
            // SAFETY: the focused element and pattern are read on the UIA apartment.
            unsafe {
                Ok(automation
                    .GetFocusedElement()?
                    .GetCurrentPatternAs::<IUIAutomationTextEditPattern>(UIA_TextEditPatternId)?
                    .GetActiveComposition()
                    .is_ok())
            }
        })
    };
    if uia::wait_until(Duration::from_secs(3), || {
        composing().filter(|active| *active)
    })
    .is_none()
    {
        let after_conversion = field_value();
        unrun(
            TEST,
            "active Japanese IME composition",
            &format!(
                "UIA did not expose composition; search text before F7: {before_conversion:?}; after F7: {after_conversion:?}"
            ),
        );
    }
    let Some(query) = field_value() else {
        unrun(
            TEST,
            "search value",
            "UIA could not read the composing field",
        );
        return;
    };
    let query = query.display().to_string();
    let model = PreferencesModel::new(&open.texts);
    let Some(first) = build_search_index(&open.texts)
        .offered(&model)
        .search(&query)
        .first()
        .map(|hit| {
            format!(
                "{} \u{b7} {}",
                hit.entry.label,
                hit.entry.section.title(&open.texts)
            )
        })
    else {
        unrun(
            TEST,
            "visible search hit",
            "IME composition left no matching result",
        );
        return;
    };
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    if uia::wait_until(Duration::from_secs(3), || {
        uia::has_named_element(desktop, &first).then_some(())
    })
    .is_none()
    {
        unrun(
            TEST,
            "visible search hit",
            &format!("no result {first:?} was visible during composition of {query:?}"),
        );
    }
    open.press(&[VK_RETURN], false);
    uia::pump_for(Duration::from_secs(1));
    assert!(
        open.in_search(),
        "IME confirmation moved focus to {:?}",
        open.focused()
    );
    assert_eq!(composing(), Some(false), "Return ends the composition");
    assert_eq!(
        field_value()
            .map(|value| value.display().to_string())
            .as_deref(),
        Some(query.as_str()),
        "the confirmed word remains in search"
    );
    assert!(
        open.sent.borrow().is_empty(),
        "IME confirmation changed a setting"
    );
}

/// A result can name a disabled control: its page opens, and the focus stays in the search field
/// instead of moving to a neighbour.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_disabled_result_opens_its_page_and_keeps_the_focus_in_the_field() {
    let _live = uia::live_window();
    let open = open_with(SectionId::Rules, false, "en");
    open.wait_for("the page is shown", || {
        uia::has_named_element(open.window, &open.texts.text("ui-rules-new"))
    });
    open.search();
    open.press(&[VK_RETURN], false);
    let group = open.texts.text("ui-section-spacing-between-windows");
    open.wait_for("Return opens the page of the result", || {
        uia::has_named_element(open.window, &group)
    });
    uia::pump_for(Duration::from_secs(1));
    assert!(
        open.in_search(),
        "a disabled control takes no focus; the focus is on {:?}",
        open.focused()
    );
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_suggestion_opens_on_mouse_click() {
    let _live = uia::live_window();
    let open = open(SectionId::Rules);
    open.wait_for("the page is shown", || {
        uia::has_named_element(open.window, &open.texts.text("ui-rules-new"))
    });
    open.search();
    let target = open.shown(0);
    let (x, y) = uia::wait_until(WAIT, || {
        // SAFETY: the desktop window is always live.
        let desktop = unsafe { GetDesktopWindow() };
        uia::with_uia(desktop, |automation, root| {
            // SAFETY: plain reads of the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_ListItemControlTypeId
                        && !element.CurrentIsOffscreen()?.as_bool()
                        && element.CurrentName()?.display().to_string() == target
                    {
                        let rect = element.CurrentBoundingRectangle()?;
                        return Ok(((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2));
                    }
                }
            }
            Err(windows::core::Error::empty())
        })
    })
    .unwrap_or_else(|| panic!("suggestion {target:?} never appeared on screen"));
    assert!(
        uia::bring_to_foreground(open.window) && uia::click_at(x, y),
        "click suggestion {target:?}"
    );
    open.wait_for("clicking a suggestion opens the first result", || {
        open.on_result(0)
    });
    assert!(
        open.sent.borrow().is_empty(),
        "opening a suggestion changes no setting: {:?}",
        open.sent.borrow()
    );
}

/// A recorder that listens takes Ctrl+K as the shortcut it records.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn ctrl_k_stays_with_a_recorder_that_listens() {
    let _live = uia::live_window();
    let open = open(SectionId::Shortcuts);
    let recorder = uia::wait_until(WAIT, || {
        uia::tree_dump(open.window)
            .split(" | ")
            .filter_map(|line| Some(line.split_once(':')?.1.to_owned()))
            .find(|name| {
                name.starts_with("Change the shortcut for ") && !name.ends_with("(offscreen)")
            })
    })
    .expect("a shortcut exposes its recorder");
    assert!(
        uia::invoke_button(open.window, &recorder),
        "start recording"
    );
    let prompt = open.texts.text("ui-shortcuts-recording-prompt");
    open.wait_for("the recorder listens", || {
        uia::has_named_element(open.window, &prompt)
    });
    open.press(&[VIRTUAL_KEY(u16::from(b'K'))], true);
    open.wait_for("the recorder records the keys", || {
        matches!(
            open.sent.borrow().as_slice(),
            [PreferencesChange::SetShortcut { accelerator, .. }]
                if accelerator.to_lowercase().ends_with("<control>k")
        )
    });
    assert!(!open.in_search(), "the focus stays out of the search field");
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn ctrl_k_does_nothing_while_a_question_is_open() {
    let _live = uia::live_window();
    let open = open(SectionId::Rules);
    let new_rule = open.texts.text("ui-rules-new");
    open.wait_for("the page is shown", || {
        uia::has_named_element(open.window, &new_rule)
    });
    assert!(uia::invoke_named(open.window, &new_rule));
    let field = (open.texts.text("ui-label-assignment-id"), true);
    open.wait_for("the question has the focus", || open.focused() == field);
    open.press(&[VIRTUAL_KEY(u16::from(b'K'))], true);
    uia::pump_for(Duration::from_secs(1));
    assert_eq!(open.focused(), field, "the question keeps the focus");
}

/// "Restore layouts…" in the tray asks each time, and the search has its key again afterwards.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_question_of_the_tray_comes_again_and_leaves_the_search_its_key() {
    let _live = uia::live_window();
    let open = open(SectionId::Rules);
    for (button, changes) in [
        ("ui-reset-layouts-cancel", 0),
        ("ui-reset-layouts-confirm", 1),
    ] {
        let button = open.texts.text(button);
        // The action returns with the answer, so another thread presses the button.
        let reader = std::thread::spawn(move || {
            let mut pressed = false;
            uia::wait_until(WAIT, || {
                let window = uia::process_window()?;
                let there = uia::has_named_element(window, &button);
                pressed |= there && uia::invoke_named(window, &button);
                (pressed && !there).then_some(())
            })
            .is_some()
        });
        open.adapter.activate_action(RESET_LAYOUTS_ACTION);
        assert!(
            reader.join().expect("the reader thread ends"),
            "the question of the tray comes and goes"
        );
        assert_eq!(
            open.sent.borrow().len(),
            changes,
            "{:?}",
            open.sent.borrow()
        );
    }
    open.press(&[VIRTUAL_KEY(u16::from(b'K'))], true);
    open.wait_for("Ctrl+K puts the focus into the search field", || {
        open.in_search()
    });
}
