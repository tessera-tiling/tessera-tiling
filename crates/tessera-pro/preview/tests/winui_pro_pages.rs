// SPDX-License-Identifier: Elastic-2.0
//! The preferences with the Pro pages in the real WinUI window, on a disposable desktop: the pages
//! and the sidebar at three widths in English and German, and the focus on AI Agents while an agent
//! acts.
#![cfg(windows)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::keys::{Read, elements, focused, press, tab_to};
use common::uia::{Printed, dip, process_window, pump_for, px, scroll_to, wait_until, with_uia};
use tessera_core::layout::LayoutId;
use tessera_core::mcp::activity::{Action, ActionResult};
use tessera_i18n::{Localizer, fluent_args};
use tessera_pro::i18n::ids as pro_ids;
use tessera_pro::preferences::window_sessions_pane::{WindowSessionRow, WindowSessionsPaneModel};
use tessera_pro::preferences::{agents, sync, window_sessions};
use tessera_ui::extension::set_page_state;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::shell::nav_item_id;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState, WorkspaceAssignmentRow};
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_test_support::assert_eq;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId, UIA_ListItemControlTypeId, UIA_TextControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_SPACE, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::core::BSTR;

#[path = "../../../tessera-ui-windows/tests/common/mod.rs"]
mod common;
#[path = "winui_pro_pages/entries.rs"]
mod entries;

const WAIT: Duration = Duration::from_secs(20);
const SESSION: &str = "Quarterly planning with the finance team";
const SAVED_AT: &str = "12/12 09:14";
/// Taller than one line of any text of a rule, lower than two, in logical pixels.
const ONE_LINE: f64 = 30.0;

/// The desktop of this test alone. Without a disposable one the program ends as not run.
fn desktop() -> std::sync::MutexGuard<'static, ()> {
    if std::env::var_os("TESSERA_DISPOSABLE_DESKTOP").is_none_or(|value| value != "1") {
        eprintln!("UNRUN: the Pro pages in WinUI need a disposable Windows desktop");
        std::process::exit(3);
    }
    common::uia::live_window()
}

/// An open preferences window. It belongs to the adapter.
struct Open {
    adapter: Win32RuntimeAdapter,
    window: HWND,
    words: Localizer,
    /// What the session holds: the window reads it again each second.
    held: Rc<RefCell<PreferencesModel>>,
}

/// Opens `page` in the preview state of the page `slug`, with the changes of `set`.
fn open(
    page: SectionId,
    slug: &str,
    locale: &str,
    set: impl FnOnce(&mut PreferencesModel),
) -> Open {
    let extension = tessera_pro_preview::for_capture_page(slug);
    let words = Localizer::with_locale(locale);
    let mut model = PreferencesModel::new(&words);
    (extension.reference)(&mut model);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    set(&mut model);
    let held = Rc::new(RefCell::new(model.clone()));
    let read = Rc::clone(&held);
    let adapter = Win32RuntimeAdapter::new();
    adapter.set_sections(extension.sections);
    adapter.configure_preferences(
        model,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(page));
    let window = wait_until(WAIT, process_window).expect("the window appears");
    let open = Open {
        adapter,
        window,
        words,
        held,
    };
    open.arrived(page);
    open
}

impl Open {
    fn go(&self, page: SectionId) {
        self.adapter.activate_action(&preferences_page_action(page));
        self.arrived(page);
    }

    fn arrived(&self, page: SectionId) {
        let title = page.heading_id().text(&self.words);
        wait_until(WAIT, || {
            elements(self.window)
                .iter()
                // The compact window names the page in its list of pages, not in a heading.
                .any(|read| {
                    read.name == title
                        && (read.heading == Some(1) || read.kind == UIA_TextControlTypeId)
                })
                .then_some(())
        })
        .unwrap_or_else(|| panic!("the window does not show {title:?}"));
    }

    /// What is in view after a scroll to `percent` of the page.
    fn view(&self, percent: f64) -> Vec<Read> {
        // A page that fits its window has nothing to scroll.
        let _ = with_uia(self.window, |automation, root| {
            scroll_to(automation, root, percent)
        });
        pump_for(Duration::from_millis(300));
        let mut seen = elements(self.window);
        seen.retain(|read| {
            !read.offscreen
                && read.bounds.right > read.bounds.left
                && read.bounds.bottom > read.bounds.top
        });
        seen
    }

    /// The first answer of `look` for a part of the page in view.
    fn find<T>(&self, look: impl Fn(&[Read]) -> Option<T>) -> Option<T> {
        [0.0, 25.0, 50.0, 75.0, 100.0]
            .into_iter()
            .find_map(|percent| look(&self.view(percent)))
    }

    /// The entries of the sidebar with whether each is selected.
    fn sidebar(&self) -> Vec<(SectionId, Read)> {
        let all = elements(self.window);
        SectionId::all()
            .iter()
            .filter_map(|section| {
                let id = nav_item_id(*section).to_string();
                Some((*section, all.iter().find(|read| read.id == id)?.clone()))
            })
            .collect()
    }
}

fn overlap(a: &RECT, b: &RECT) -> (i32, i32) {
    (
        a.right.min(b.right) - a.left.max(b.left),
        a.bottom.min(b.bottom) - a.top.max(b.top),
    )
}

/// Every text in view says something, stays in the window and covers no other text.
fn text_faults(window: HWND, seen: &[Read]) -> Vec<String> {
    let mut area = RECT::default();
    // SAFETY: the window is live and `area` is writable.
    unsafe { GetWindowRect(window, &raw mut area) }.expect("the window has a place");
    let slack = px(window, 2);
    let texts: Vec<&Read> = seen
        .iter()
        .filter(|read| read.kind == UIA_TextControlTypeId)
        .collect();
    let mut faults = Vec::new();
    for (index, text) in texts.iter().enumerate() {
        if text.name.trim().is_empty() {
            faults.push(format!("an empty text at {:?}", text.bounds));
        }
        if text.bounds.left < area.left || text.bounds.right > area.right {
            faults.push(format!("{:?} leaves the window", text.name));
        }
        for other in &texts[index + 1..] {
            let (across, down) = overlap(&text.bounds, &other.bounds);
            // An element and the text in it can have one name and one place.
            if text.name != other.name && across > slack && down > slack {
                faults.push(format!("{:?} covers {:?}", text.name, other.name));
            }
        }
    }
    faults
}

/// The row of a session whose shortcut was refused keeps its name and its details, and says the
/// refusal on a line of its own under the controls of the shortcut.
fn refused_session_faults(open: &Open) -> Vec<String> {
    let named = |id: tessera_i18n::Message| {
        open.words
            .text_with(id.as_str(), &fluent_args!["name" => SESSION])
    };
    let controls = [
        named(pro_ids::UI_WORKING_CHANGE_FOR),
        named(pro_ids::UI_WORKING_REMOVE_FOR),
    ];
    let refusal = pro_ids::UI_WORKING_REFUSED.text(&open.words);
    let row = open.find(|seen| {
        let text = |wanted: &dyn Fn(&str) -> bool| {
            seen.iter()
                .find(|read| read.kind == UIA_TextControlTypeId && wanted(&read.name))
                .cloned()
        };
        let button = |name: &str| {
            seen.iter()
                .find(|read| read.kind == UIA_ButtonControlTypeId && read.name == name)
                .cloned()
        };
        Some((
            text(&|name| name == SESSION)?,
            text(&|name| name.contains(SAVED_AT))?,
            text(&|name| name == refusal)?,
            [button(&controls[0])?, button(&controls[1])?],
        ))
    });
    let Some((name, details, refused, controls)) = row else {
        return vec!["the row lacks its name, its details, its controls or the refusal".into()];
    };
    let mut faults = Vec::new();
    if details.bounds.top < name.bounds.bottom - 1 {
        faults.push("the details do not stand under the name".into());
    }
    for control in controls {
        if refused.bounds.top < control.bounds.bottom - 1 {
            faults.push(format!("the refusal stands beside {:?}", control.name));
        }
    }
    faults
}

/// The effect of a rule keeps the height of its line, in the middle beside a rule of two lines.
/// Also gives how many rules had two lines with the effect beside them.
fn rule_faults(open: &Open) -> (Vec<String>, usize) {
    let state = RulesState::new(
        open.held.borrow().clone(),
        Rc::new(Localizer::with_locale(open.words.locale())),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let (mut faults, mut beside) = (Vec::new(), 0);
    for row in state.rows() {
        let parts = state.row_parts(&row);
        let found = open.find(|seen| {
            let nearest = |name: &str, to: i32| {
                seen.iter()
                    .filter(|read| read.kind == UIA_TextControlTypeId && read.name == name)
                    .min_by_key(|read| (read.bounds.top - to).abs())
                    .map(|read| read.bounds)
            };
            let app = nearest(&parts.app, 0)?;
            Some((
                app,
                nearest(&parts.condition, app.top)?,
                nearest(&parts.effect, app.top)?,
            ))
        });
        let Some((app, condition, effect)) = found else {
            faults.push(format!("the rule of {:?} is not whole in view", parts.app));
            continue;
        };
        let height = dip(open.window, effect.bottom - effect.top);
        if height > ONE_LINE {
            faults.push(format!("the effect of {:?} is {height} high", parts.app));
        }
        let (top, bottom) = (app.top.min(condition.top), app.bottom.max(condition.bottom));
        if dip(open.window, bottom - top) > ONE_LINE && effect.top < bottom && effect.bottom > top {
            beside += 1;
            let off = dip(open.window, (effect.top + effect.bottom - top - bottom) / 2);
            if off.abs() > 2.0 {
                faults.push(format!(
                    "the effect of {:?} is {off} off the middle of its two lines",
                    parts.app
                ));
            }
        }
    }
    (faults, beside)
}

/// The caption of the layout card with the keyboard looks the same without it: the frame of the
/// focus stays off the words.
fn focused_card_faults(open: &Open) -> Vec<String> {
    // The entries of the sidebar are list items too.
    let pages: Vec<String> = SectionId::all()
        .iter()
        .map(|section| nav_item_id(*section).to_string())
        .collect();
    let row = tab_to(open.window, "a layout card", |at| {
        at.kind == UIA_ListItemControlTypeId && !pages.contains(&at.id)
    });
    pump_for(Duration::from_millis(400));
    let captions = || -> Vec<(String, Vec<[i32; 3]>)> {
        let seen = elements(open.window);
        let Some(row) = seen
            .iter()
            .find(|read| read.kind == UIA_ListItemControlTypeId && read.name == row.name)
        else {
            return Vec::new();
        };
        let shot = Printed::of(open.window);
        seen.iter()
            .filter(|read| {
                read.kind == UIA_TextControlTypeId
                    && !read.offscreen
                    && read.bounds.left >= row.bounds.left
                    && read.bounds.right <= row.bounds.right
                    && read.bounds.top >= row.bounds.top
                    && read.bounds.bottom <= row.bounds.bottom
            })
            .map(|read| {
                let at = read.bounds;
                let pixels = (at.top..at.bottom)
                    .flat_map(|y| (at.left..at.right).map(move |x| (x, y)))
                    .map(|(x, y)| shot.at(x, y))
                    .collect();
                (read.name.clone(), pixels)
            })
            .collect()
    };
    let with = captions();
    press(open.window, VK_TAB);
    pump_for(Duration::from_millis(400));
    let without = captions();
    if with.is_empty() {
        return vec![format!("the card {:?} has no caption", row.name)];
    }
    if with == without {
        Vec::new()
    } else {
        vec![format!(
            "the focus changes the caption of the card {:?}",
            row.name
        )]
    }
}

/// Every entry of the sidebar comes whole into view when it gets the keyboard, the last one too.
fn sidebar_faults(open: &Open) -> Vec<String> {
    let entries = open.sidebar();
    let whole = entries
        .iter()
        .map(|(_, read)| read.bounds.bottom - read.bounds.top)
        .max()
        .unwrap_or(0);
    if whole == 0 {
        return vec!["the sidebar has no entry in view".into()];
    }
    let mut faults = Vec::new();
    for (section, _) in entries {
        let id = nav_item_id(section).to_string();
        with_uia(open.window, |automation, root| {
            // SAFETY: a query and a focus change on a live element of this window.
            unsafe {
                root.FindFirst(
                    TreeScope_Descendants,
                    &automation.CreatePropertyCondition(
                        UIA_AutomationIdPropertyId,
                        &VARIANT::from(BSTR::from(id.as_str())),
                    )?,
                )?
                .SetFocus()
            }
        });
        pump_for(Duration::from_millis(200));
        let seen = open.sidebar();
        let read = seen.iter().find(|(shown, _)| *shown == section);
        if read.is_none_or(|(_, read)| {
            read.offscreen || read.bounds.bottom - read.bounds.top < whole - 1
        }) {
            faults.push(format!("{section:?} is not whole: {read:?}"));
        }
    }
    faults
}

fn pages_fit(locale: &str, width: i32) {
    let _live = desktop();
    let _area = common::work_area::work_area_of(width);
    let open = open(
        window_sessions::SECTION,
        "window-sessions",
        locale,
        |model| {
            set_page_state(
                model,
                window_sessions::SECTION,
                &WindowSessionsPaneModel {
                    sessions: vec![WindowSessionRow {
                        name: SESSION.to_owned(),
                        entries: 12,
                        saved_at: SAVED_AT.to_owned(),
                    }],
                    shortcuts: [(
                        SESSION.to_owned(),
                        "<Super><Control><Alt><Shift>F12".to_owned(),
                    )]
                    .into(),
                    refused: vec![SESSION.to_owned()],
                    ..WindowSessionsPaneModel::default()
                },
            );
            model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
            // Names of growing length: at each width one of them takes the line of the condition.
            model.workspace_assignment_rows = [8, 20, 28, 36, 44]
                .map(|length| WorkspaceAssignmentRow {
                    id: "org.example.accounting.planning.of.the.whole.team"[..length].to_owned(),
                    window_titles: vec!["Quarterly planning".to_owned()],
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(1),
                    ),
                    enabled: true,
                })
                .into();
        },
    );
    let compact = width <= i32::try_from(WindowSpec::PREFERENCES.compact_width()).expect("a width");
    let mut faults = Vec::new();
    for page in [
        window_sessions::SECTION,
        sync::SECTION,
        SectionId::Shortcuts,
        SectionId::Session,
        SectionId::Layouts,
        SectionId::Rules,
    ] {
        open.go(page);
        let mut found = Vec::new();
        for percent in [0.0, 50.0, 100.0] {
            found.extend(text_faults(open.window, &open.view(percent)));
        }
        found.sort();
        found.dedup();
        if page == window_sessions::SECTION {
            found.extend(refused_session_faults(&open));
        } else if page == SectionId::Layouts {
            open.view(0.0);
            found.extend(focused_card_faults(&open));
        } else if page == SectionId::Rules {
            let (broken, beside) = rule_faults(&open);
            found.extend(broken);
            if compact && beside == 0 {
                found.push("no rule has two lines beside its effect: nothing was measured".into());
            }
        }
        faults.extend(found.into_iter().map(|fault| format!("{page:?}: {fault}")));
    }
    // The compact window has a list of pages in the place of the sidebar.
    if !compact {
        faults.extend(sidebar_faults(&open));
    }
    assert!(
        faults.is_empty(),
        "{locale} at {width}:\n{}",
        faults.join("\n")
    );
}

#[test]
fn the_pages_fit_640_in_english() {
    pages_fit("en", 640);
}

#[test]
fn the_pages_fit_853_in_english() {
    pages_fit("en", 853);
}

#[test]
fn the_pages_fit_1120_in_english() {
    pages_fit("en", 1120);
}

#[test]
fn the_pages_fit_640_in_german() {
    pages_fit("de", 640);
}

#[test]
fn the_pages_fit_853_in_german() {
    pages_fit("de", 853);
}

#[test]
fn the_pages_fit_1120_in_german() {
    pages_fit("de", 1120);
}

#[test]
fn the_focus_stays_in_an_open_subject_when_an_agent_acts() {
    let _live = desktop();
    let open = open(agents::SECTION, "agents", "en", |_| {});
    let subject = open.words.text("ui-mcp-subject-windows");
    tab_to(open.window, &subject, |at| {
        at.kind == UIA_ButtonControlTypeId && at.name == subject
    });
    press(open.window, VK_SPACE);
    let held = tab_to(open.window, "a permission of the subject", |at| {
        at.kind == UIA_CheckBoxControlTypeId
    });
    open.held
        .borrow_mut()
        .general
        .agent_activity
        .actions
        .push(Action {
            number: 7,
            agent: "Client".to_owned(),
            permission: "list_windows",
            result: ActionResult::Refused,
            at: Instant::now(),
        });
    let total = open
        .words
        .text_with("ui-mcp-recent", &fluent_args!["count" => 1]);
    wait_until(WAIT, || {
        elements(open.window)
            .iter()
            .any(|read| read.name == total)
            .then_some(())
    })
    .unwrap_or_else(|| panic!("the page does not show {total:?}"));
    // A focus that is lost moves after the page is drawn.
    pump_for(Duration::from_millis(500));
    let now = focused(open.window).expect("a control has the keyboard");
    assert_eq!(
        (now.name, now.id, now.kind),
        (held.name, held.id, held.kind),
        "the refresh keeps the keyboard where it was"
    );
}
