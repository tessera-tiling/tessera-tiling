// SPDX-License-Identifier: GPL-3.0-or-later
//! What the search of the Preferences window says beside its results, on the live window: a search
//! that finds nothing, and a list that leaves results out.

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index, preferences_page_action};
use tessera_ui::preferences::window_chrome::ShellText;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_test_support::assert_eq;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomationValuePattern, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
use windows::core::Interface as _;

use crate::common::keys::{elements, focus_when, press, press_with, tab_to, type_text};
use crate::common::spoken::Spoken;
use crate::common::uia::{click_at, live_window, named_condition, wait_until, with_uia};
use crate::common::uia::{process_window, pump_for};

const WAIT: Duration = Duration::from_secs(20);

struct Search {
    /// Kept: the window belongs to it.
    _adapter: Win32RuntimeAdapter,
    window: HWND,
    words: Localizer,
}

impl Search {
    /// The window on the Rules page.
    fn open(model: PreferencesModel) -> Self {
        let adapter = Win32RuntimeAdapter::new();
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Rules));
        let window = wait_until(WAIT, process_window).expect("the window appears");
        let search = Self {
            _adapter: adapter,
            window,
            words: Localizer::with_locale("en"),
        };
        search.wait_for_rules();
        search
    }

    fn wait_for_rules(&self) {
        let title = self.words.text(SectionId::Rules.heading_id().as_str());
        wait_until(WAIT, || {
            elements(self.window)
                .iter()
                .any(|read| read.heading == Some(1) && read.name == title)
                .then_some(())
        })
        .expect("the Rules page is shown");
    }

    /// Writes `query` in the place of what the field holds.
    fn write(&self, query: &str) {
        press_with(self.window, &[VK_CONTROL], VIRTUAL_KEY(u16::from(b'K')));
        self.in_field();
        press_with(self.window, &[VK_CONTROL], VIRTUAL_KEY(u16::from(b'A')));
        type_text(self.window, query);
    }

    fn in_field(&self) {
        let field = self.words.text("ui-nav-search-placeholder");
        focus_when(self.window, "the search field", |at| {
            at.kind == UIA_EditControlTypeId && at.name == field
        });
    }

    /// The text of the field, which has the keyboard.
    fn text(&self) -> Option<String> {
        with_uia(self.window, |automation, _| {
            // SAFETY: plain reads of the live focused element.
            unsafe {
                let value: IUIAutomationValuePattern = automation
                    .GetFocusedElement()?
                    .GetCurrentPattern(UIA_ValuePatternId)?
                    .cast()?;
                Ok(value.CurrentValue()?.display().to_string())
            }
        })
    }

    fn wait_for_text(&self, wanted: &str) {
        wait_until(WAIT, || {
            (self.text().as_deref() == Some(wanted)).then_some(())
        })
        .unwrap_or_else(|| panic!("the field holds {:?}, not {wanted:?}", self.text()));
    }
}

/// Where `name` is drawn under `root`. The region that speaks the same words has no size.
fn drawn(root: HWND, name: &str) -> Option<RECT> {
    with_uia(root, |automation, root| {
        // SAFETY: plain reads of the live tree; the indexes stay below the length of the list.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &named_condition(automation, name)?)?;
            Ok((0..all.Length()?).find_map(|index| {
                let bounds = all
                    .GetElement(index)
                    .ok()?
                    .CurrentBoundingRectangle()
                    .ok()?;
                (bounds.right > bounds.left && bounds.bottom > bounds.top).then_some(bounds)
            }))
        }
    })
    .flatten()
}

fn times(said: &[String], words: &str) -> usize {
    said.iter().filter(|text| text.contains(words)).count()
}

fn model(words: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(words);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_search_that_finds_nothing_says_so_once_and_can_be_cleared() {
    let _live = live_window();
    let words = Localizer::with_locale("en");
    let open = Search::open(model(&words));
    let message = words.text("ui-nav-search-nothing-found");
    let clear = words.text("ui-nav-search-clear");

    let spoken = Spoken::listen();
    open.write("zzzz");
    wait_until(WAIT, || drawn(open.window, &message)).expect("the message is drawn");
    let said = spoken.texts();
    assert_eq!(times(&said, &message), 1, "{said:?}");
    assert_eq!(
        open.text().as_deref(),
        Some("zzzz"),
        "the field keeps the keyboard"
    );

    tab_to(open.window, "the button that clears the search", |at| {
        at.kind == UIA_ButtonControlTypeId && at.name == clear
    });
    press(open.window, VK_SPACE);
    open.in_field();
    open.wait_for_text("");
    assert_eq!(drawn(open.window, &message), None, "the message is gone");
}

/// The line is an item of the native list, so the keyboard and the pointer reach it.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_cut_list_ends_with_a_line_that_is_said_once_and_opens_nothing() {
    const QUERY: &str = "window";
    let _live = live_window();
    let words = Localizer::with_locale("en");
    let model = model(&words);
    let (hits, total) = build_search_index(&words)
        .offered(&model)
        .search_with_total(QUERY);
    assert!(
        total > hits.len(),
        "{QUERY:?} has more results than the list shows"
    );
    let line = words.text_with(
        "ui-nav-search-showing-of",
        &tessera_i18n::FluentArgs::from_iter([
            ("shown", hits.len() as u128),
            ("total", total as u128),
        ]),
    );
    let open = Search::open(model);
    // SAFETY: the desktop window is always live. The list is a window of its own.
    let desktop = unsafe { GetDesktopWindow() };
    let shown = || wait_until(WAIT, || drawn(desktop, &line)).expect("the line ends the list");

    let spoken = Spoken::listen();
    open.write(QUERY);
    shown();
    let said = spoken.texts();
    assert_eq!(times(&said, &line), 1, "{said:?}");
    let count = ShellText::ResultCount.text(&words, hits.len());
    assert_eq!(
        times(&said, &count),
        0,
        "the line holds the count: {said:?}"
    );

    for _ in 0..=hits.len() {
        press(open.window, VK_DOWN);
    }
    open.wait_for_text(&line);
    press(open.window, VK_RETURN);
    open.wait_for_text(QUERY);
    open.wait_for_rules();

    open.write("zzzz");
    open.write(QUERY);
    let bounds = shown();
    assert!(click_at(
        (bounds.left + bounds.right) / 2,
        (bounds.top + bounds.bottom) / 2
    ));
    // The field reports the text of a pressed line a moment after the press.
    pump_for(Duration::from_secs(1));
    open.in_field();
    open.wait_for_text(QUERY);
    open.wait_for_rules();
}
