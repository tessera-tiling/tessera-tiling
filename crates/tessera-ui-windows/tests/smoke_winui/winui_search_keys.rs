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
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationTextEditPattern, IUIAutomationValuePattern, TreeScope_Descendants,
    UIA_EditControlTypeId, UIA_ListItemControlTypeId, UIA_TextEditPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    VK_CONTROL, VK_DOWN, VK_IME_ON, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

use crate::common::uia;

const WAIT: Duration = Duration::from_secs(15);
const QUERY: &str = "gap";

struct Open {
    /// Kept: the window belongs to it.
    _adapter: Win32RuntimeAdapter,
    window: HWND,
    texts: Localizer,
    hits: Vec<SearchMatch>,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
}

fn open(page: SectionId) -> Open {
    open_with(page, true)
}

/// With the margins off the gap controls are disabled.
fn open_with(page: SectionId, margins: bool) -> Open {
    let adapter = Win32RuntimeAdapter::new();
    let texts = Localizer::with_locale("en");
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
        _adapter: adapter,
        window,
        texts,
        hits,
        sent,
    }
}

impl Open {
    /// Presses `keys` one after the other, each with Control held when `control` says so.
    fn press(&self, keys: &[VIRTUAL_KEY], control: bool) {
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
            if control {
                inputs.push(event(VK_CONTROL, false));
            }
            inputs.extend([event(*key, false), event(*key, true)]);
            if control {
                inputs.push(event(VK_CONTROL, true));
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
    let open = open(SectionId::Rules);
    open.press(&[VIRTUAL_KEY(u16::from(b'K'))], true);
    open.wait_for("Ctrl+K focuses search", || open.in_search());
    open.press(&[VK_IME_ON], false);
    open.press(&[VIRTUAL_KEY(u16::from(b'P'))], false);
    let composition = uia::wait_until(Duration::from_secs(3), || {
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
        .filter(|active| *active)
    });
    if composition.is_none() {
        unrun(
            TEST,
            "active Japanese IME composition",
            "the focused search did not expose a composition after a real P key press",
        );
    }
    let Some(query) = uia::with_uia(open.window, |automation, _| {
        // SAFETY: the focused search field exposes a read-only value pattern.
        unsafe {
            automation
                .GetFocusedElement()?
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?
                .CurrentValue()
        }
    }) else {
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
    if !uia::has_named_element(unsafe { GetDesktopWindow() }, &first) {
        unrun(
            TEST,
            "visible search hit",
            "no result remained visible during composition",
        );
    }
    open.press(&[VK_RETURN], false);
    uia::pump_for(Duration::from_secs(1));
    assert!(
        open.in_search(),
        "IME confirmation opened a search result: {:?}",
        open.focused()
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
    let open = open_with(SectionId::Rules, false);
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
