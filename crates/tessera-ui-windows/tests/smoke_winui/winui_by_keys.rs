// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window with the keyboard only, as a screen reader tells it: what the window says
//! when it opens, the way to every page, a search, a move of windows with its undo, and the
//! question before the layouts are reset.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::{LayoutId, WindowId};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{
    SearchPresentation, SectionId, build_search_index, preferences_page_action,
};
use tessera_ui::preferences::pages::shell::nav_item_id;
use tessera_ui::preferences::window_chrome::ShellText;
use tessera_ui::preferences::{
    ChangeFailure, OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel,
    WorkspaceLayoutRow,
};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::assert_only_selected;
use tessera_ui_windows::preferences::pages::navigation_entries;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    ToggleState_On, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId,
    UIA_EditControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

use crate::common::keys::{
    Read, elements, focus_when, focused, press, press_with, tab_to, type_text,
};
use crate::common::spoken::Spoken;
use crate::common::uia::{
    close, has_named_element, live_window, named_toggle, process_window, wait_until, with_uia,
};

const WAIT: Duration = Duration::from_secs(20);

fn model(words: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(words);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model
}

/// The window on `page`. The adapter stays with the caller: the window belongs to it.
fn open(
    model: PreferencesModel,
    page: SectionId,
    windows: Rc<RefCell<Vec<OpenWindowRow>>>,
    sink: impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static,
) -> (Win32RuntimeAdapter, HWND) {
    let adapter = Win32RuntimeAdapter::new();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || OpenWindows::Listed(windows.borrow().clone())),
        None,
        Rc::new(sink),
    );
    adapter.activate_action(&preferences_page_action(page));
    let window = wait_until(WAIT, process_window).expect("the window appears");
    (adapter, window)
}

/// Whether the window shows `page` and nothing else: the one heading of the first level, and the
/// rows of the sidebar with whether each is selected.
fn shown(window: HWND, words: &Localizer) -> (Vec<String>, Vec<(SectionId, bool)>) {
    let all = elements(window);
    let headings = all
        .iter()
        .filter(|read| read.heading == Some(1))
        .map(|read| read.name.clone())
        .collect();
    let rows = navigation_entries(words, &model(words))
        .into_iter()
        .filter_map(|entry| {
            let id = nav_item_id(entry.section).to_string();
            let row = all.iter().find(|read| read.id == id)?;
            Some((entry.section, row.selected == Some(true)))
        })
        .collect();
    (headings, rows)
}

fn assert_shows(window: HWND, page: SectionId, words: &Localizer) {
    let title = words.text(page.heading_id().as_str());
    wait_until(WAIT, || {
        (shown(window, words).0 == [title.as_str()]).then_some(())
    });
    let (headings, rows) = shown(window, words);
    assert_eq!(headings, [title], "the heading of {page:?}");
    assert_eq!(
        rows.len(),
        navigation_entries(words, &model(words)).len(),
        "every page has a row: {rows:?}"
    );
    assert_only_selected(page, rows);
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn an_opened_window_says_its_name_its_page_and_the_selected_row() {
    let _live = live_window();
    let words = Localizer::with_locale("en");
    for page in [SectionId::Layouts, SectionId::Rules] {
        let (_adapter, window) = open(model(&words), page, Rc::default(), |_| Ok(()));
        assert_shows(window, page, &words);
        let name = with_uia(window, |_, root| {
            // SAFETY: a plain read of the live window.
            Ok(unsafe { root.CurrentName()? }.display().to_string())
        });
        assert_eq!(name, Some(ShellText::Title.text(&words, 0)));
        let row = nav_item_id(page).to_string();
        let at = focus_when(window, "the row of the page", |at| at.id == row);
        assert!(at.name.starts_with(&page.title(&words)), "{at:?}");
        close(window);
    }
}

/// The arrows go through the rows; Tab goes on where they stop, at the end of a group of rows.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn every_page_opens_with_the_keyboard_and_the_row_keeps_it() {
    let _live = live_window();
    let words = Localizer::with_locale("en");
    let entries = navigation_entries(&words, &model(&words));
    let first = entries.first().expect("the sidebar has pages").section;
    let (_adapter, window) = open(model(&words), first, Rc::default(), |_| Ok(()));
    assert_shows(window, first, &words);
    for entry in &entries {
        let row = nav_item_id(entry.section).to_string();
        let mut passed = Vec::new();
        while let Some(at) = focused(window).filter(|at| at.id != row) {
            assert!(passed.len() < 60, "no key reaches {row}: {passed:?}");
            press(window, VK_DOWN);
            if focused(window).is_some_and(|now| now.id == at.id && now.name == at.name) {
                press(window, VK_TAB);
            }
            passed.push(at.name);
        }
        press(window, VK_RETURN);
        assert_shows(window, entry.section, &words);
        let at = focus_when(window, "the row of the opened page", |at| at.id == row);
        assert!(at.name.starts_with(&entry.label), "{at:?}");
    }
}

fn checked(window: HWND, name: &str) -> Option<bool> {
    with_uia(window, |automation, root| {
        // SAFETY: a plain read of a live pattern.
        Ok(
            unsafe { named_toggle(automation, root, name)?.CurrentToggleState()? }
                == ToggleState_On,
        )
    })
}

/// Two windows go to the other area together and the session refuses one of them: that one stays
/// selected, and the undo brings the other back.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn windows_move_and_come_back_with_the_keyboard() {
    const REFUSED: u64 = 11;
    let _live = live_window();
    let words = Localizer::with_locale("en");
    let mut model = model(&words);
    model.monitor_move_targets = vec![(1, "Left".to_owned())];
    model.monitor_sizes.insert(1, (1920, 1080));
    model.focused_output = Some(1);
    model.workspace_layout_rows = (1..=2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Area {workspace}"),
            layout: LayoutId::Floating,
        })
        .collect();
    // The page stays with the area, so that the refused window is still in its list.
    model.general.follow_space_thrown_windows = false;
    let rows = Rc::new(RefCell::new(vec![
        crate::common::window(10, "Firefox", 1),
        crate::common::window(REFUSED, "Terminal", 1),
    ]));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let (listed, asked) = (Rc::clone(&rows), Rc::clone(&sent));
    let (_adapter, window) = open(model, SectionId::Session, rows, move |change| {
        if let PreferencesChange::MoveWindowToArea { window, area } = change {
            asked.borrow_mut().push((window, area));
            if window == WindowId::new(REFUSED) {
                return Err(ChangeFailure::Rejected("refused".into()));
            }
            listed.borrow_mut()[0] = crate::common::window(10, "Firefox", area);
        }
        Ok(())
    });
    assert_shows(window, SectionId::Session, &words);

    let select = |app: &str| {
        let row = tab_to(window, app, |at| {
            at.kind == UIA_CheckBoxControlTypeId && at.name.contains(app)
        });
        press(window, VK_SPACE);
        wait_until(WAIT, || {
            checked(window, &row.name).filter(|on| *on).map(|_| ())
        })
        .unwrap_or_else(|| panic!("Space does not select {:?}", row.name));
        row.name
    };
    select("Firefox");
    let refused = select("Terminal");
    let move_to = words.text("ui-areas-move-selected-to");
    tab_to(window, &move_to, |at| {
        at.kind == UIA_ComboBoxControlTypeId && at.name == move_to
    });
    press(window, VK_DOWN);
    let both = [(WindowId::new(10), 2), (WindowId::new(REFUSED), 2)];
    wait_until(WAIT, || (sent.borrow().len() >= both.len()).then_some(()));
    assert_eq!(*sent.borrow(), both, "the first choice is the other area");

    let undo = words.text("ui-areas-undo");
    tab_to(window, &undo, |at| {
        at.kind == UIA_ButtonControlTypeId && at.name == undo
    });
    assert_eq!(
        checked(window, &refused),
        Some(true),
        "the refused window stays selected"
    );
    press(window, VK_SPACE);
    wait_until(WAIT, || (sent.borrow().len() > both.len()).then_some(()));
    assert_eq!(sent.borrow()[both.len()..], [(WindowId::new(10), 1)]);
}

/// Escape answers no, and the reader is back where the question was asked.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn escape_leaves_the_reset_question_and_goes_back_to_its_button() {
    let _live = live_window();
    let words = Localizer::with_locale("en");
    let sent = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&sent);
    let (_adapter, window) = open(
        model(&words),
        SectionId::About,
        Rc::default(),
        move |change| {
            kept.borrow_mut().push(change);
            Ok(())
        },
    );
    assert_shows(window, SectionId::About, &words);
    let fold = words.text(tessera_i18n::ids::UI_SECTION_DEBUG_RECOVERY.as_str());
    tab_to(window, &fold, |at| at.name.starts_with(&fold));
    press(window, VK_SPACE);
    let reset = words.text(tessera_i18n::ids::UI_BUTTON_RESET_LAYOUTS.as_str());
    let button = |at: &Read| at.kind == UIA_ButtonControlTypeId && at.name == reset;
    tab_to(window, &reset, button);
    let before = sent.borrow().len();
    press(window, VK_SPACE);

    let answers = [
        ("PrimaryButton", words.text("ui-reset-layouts-confirm")),
        ("CloseButton", words.text("ui-reset-layouts-cancel")),
    ];
    let at = focus_when(window, "the question", |at| {
        answers.iter().any(|(id, _)| at.id == *id)
    });
    let all = elements(window);
    let title = words.text("ui-reset-layouts-confirm-title");
    assert!(all.iter().any(|read| read.name == title), "no {title:?}");
    for (id, name) in &answers {
        assert!(
            all.iter().any(|read| read.id == *id && read.name == *name),
            "no {name:?}; the focus is on {at:?}"
        );
    }
    press(window, VK_ESCAPE);
    focus_when(window, "the button that asked", button);
    assert!(
        !elements(window).iter().any(|read| read.name == title),
        "the question is closed"
    );
    assert!(
        sent.borrow()[before..].is_empty(),
        "Escape changes nothing: {:?}",
        sent.borrow()
    );
}

/// The list of the results is a window of its own, so only the count tells a reader who stays in
/// the field that there is something to open.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_search_says_how_many_results_it_has_and_return_opens_the_first() {
    const QUERY: &str = "margin";
    let _live = live_window();
    let words = Localizer::with_locale("en");
    let mut model = model(&words);
    // With the margins off their controls take no focus.
    model.general.window_margins = true;
    let hits = build_search_index(&words).offered(&model).search(QUERY);
    assert!(hits.len() > 1, "{QUERY:?} has two results or more");
    let first = &hits[0].entry;
    let (_adapter, window) = open(model, SectionId::Rules, Rc::default(), |_| Ok(()));
    assert_shows(window, SectionId::Rules, &words);

    let spoken = Spoken::listen();
    press_with(window, &[VK_CONTROL], VIRTUAL_KEY(u16::from(b'K')));
    let field = words.text("ui-nav-search-placeholder");
    focus_when(window, "the search field", |at| {
        at.kind == UIA_EditControlTypeId && at.name == field
    });
    spoken.texts();
    type_text(window, QUERY);
    let line = SearchPresentation::suggestion(&first.label, &first.section.title(&words));
    wait_until(WAIT, || {
        // SAFETY: the desktop window is always live.
        has_named_element(unsafe { GetDesktopWindow() }, &line).then_some(())
    })
    .unwrap_or_else(|| panic!("the list has no {line:?}"));
    let said = spoken.texts();
    press(window, VK_RETURN);
    focus_when(window, "the control of the first result", |at| {
        at.name.starts_with(&first.label)
    });

    let count = ShellText::ResultCount.text(&words, hits.len());
    assert_eq!(
        said.iter().filter(|text| **text == count).count(),
        1,
        "{count:?} is not said once: {said:?}"
    );
}
