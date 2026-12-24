// SPDX-License-Identifier: GPL-3.0-or-later
//! Each control of the layout card, used through UI Automation while the page shows monitor 7:
//! the change goes to the session for that monitor, and the control shows what the session holds.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::layouts::RATIO_PRESETS;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};

use crate::common::uia;

const SIZE: &str = "Main pane size";
const COUNT: &str = "Windows in main pane";
const SAMPLE: &str = "Sample windows";
const STEP: &str = "Resize step";

/// The session as the page reads it: `change` applied to what it holds.
fn apply(model: &mut PreferencesModel, change: PreferencesChange) {
    match change {
        PreferencesChange::OnOutput { output: 7, change } => match *change {
            PreferencesChange::SelectLayout(layout) => model.selected_layout = layout,
            PreferencesChange::SetMainPaneCount(count) => model.main_pane_count = count,
            PreferencesChange::SetMainPaneRatio(ratio) => model.main_pane_ratio_percent = ratio,
            other => panic!("not a change of a monitor: {other:?}"),
        },
        PreferencesChange::SetWindowResizeStep(step) => model.layouts.window_resize_step = step,
        PreferencesChange::SetLayoutCycle(cycle) => model.layouts.active_cycle = cycle,
        other => panic!("the card asked for {other:?}"),
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn every_control_of_the_card_sends_its_change_and_shows_the_answer() {
    let _live = uia::live_window();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column];
    model.selected_layout = LayoutId::Tall;
    model.layout_output = Some(7);
    model.main_pane_count = 1;
    model.main_pane_ratio_percent = 50;
    let held = Rc::new(RefCell::new(model.clone()));
    let (read, write) = (Rc::clone(&held), Rc::clone(&held));
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            apply(&mut write.borrow_mut(), change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let wait = Duration::from_secs(30);
    let window = uia::wait_until(wait, uia::process_window).expect("the window appears");

    let until = |what: &str, probe: &dyn Fn() -> bool| {
        assert!(
            uia::wait_until(wait, || probe().then_some(())).is_some(),
            "{what}: {}",
            uia::tree_dump(window)
        );
    };
    let shows = |name: &str, value: f64| uia::named_number(window, name, false) == Some(value);
    let set = |name: &str, value: f64| {
        until(name, &|| uia::set_named_number(window, name, value));
    };

    for percent in RATIO_PRESETS {
        let title = format!("{percent}%");
        until(&title, &|| uia::invoke_named(window, &title));
        until(&title, &|| {
            held.borrow().main_pane_ratio_percent == percent && shows(SIZE, f64::from(percent))
        });
    }
    set(SIZE, 40.0);
    until(SIZE, &|| {
        held.borrow().main_pane_ratio_percent == 40 && shows(SIZE, 40.0)
    });
    set(COUNT, 2.0);
    until(COUNT, &|| {
        held.borrow().main_pane_count == 2 && shows(COUNT, 2.0)
    });
    set(SAMPLE, 5.0);
    until(SAMPLE, &|| shows(SAMPLE, 5.0));
    set(STEP, 12.0);
    until(STEP, &|| {
        (held.borrow().layouts.window_resize_step - 12.0).abs() < 1e-9 && shows(STEP, 12.0)
    });

    let tall = localizer.text("ui-layout-tall");
    let named = |key: &str| localizer.text_with_pairs(key, &[("name", tall.clone())]);
    let (menu, remove) = (
        named("ui-label-move-layout"),
        named("ui-label-remove-layout"),
    );
    until(&menu, &|| uia::invoke_named(window, &menu));
    let later = localizer.text("ui-layouts-move-later");
    until(&later, &|| uia::desktop_invoke(&later));
    until("moved", &|| {
        held.borrow().layouts.active_cycle == [LayoutId::Wide, LayoutId::Tall, LayoutId::Column]
    });
    until(&remove, &|| uia::invoke_named(window, &remove));
    until("removed", &|| {
        held.borrow().layouts.active_cycle == [LayoutId::Wide, LayoutId::Column]
    });

    // The next card is not in use: its main pane is not offered until it is.
    assert!(
        !uia::set_named_number(window, SIZE, 60.0),
        "the size is offered"
    );
    assert_eq!(held.borrow().main_pane_ratio_percent, 40);
    let place = localizer.text("ui-layouts-all-areas");
    let used = localizer.text_with_pairs("ui-layouts-use-in", &[("place", place)]);
    until(&used, &|| uia::invoke_named(window, &used));
    until("in use", &|| {
        held.borrow().selected_layout != LayoutId::Tall
    });
}

#[test]
#[ignore = "requires an isolated Windows VM desktop"]
fn enter_and_space_show_the_focused_layout() {
    use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_ListItemControlTypeId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_RETURN, VK_SPACE, keybd_event,
    };

    let _live = uia::live_window();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide];
    model.selected_layout = LayoutId::Tall;
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model.clone(),
        Rc::new(move || model.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let wait = Duration::from_secs(30);
    let window = uia::wait_until(wait, uia::process_window).unwrap();
    assert!(uia::bring_to_foreground(window));
    for (key, layout) in [(VK_RETURN, "ui-layout-wide"), (VK_SPACE, "ui-layout-tall")] {
        let name = localizer.text(layout);
        uia::wait_until(wait, || {
            uia::with_uia(window, |automation, root| {
                // SAFETY: only query descendants of this test window on the automation thread.
                unsafe {
                    let all =
                        root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                    for i in 0..all.Length()? {
                        let row = all.GetElement(i)?;
                        if row.CurrentControlType()? == UIA_ListItemControlTypeId
                            && String::from_utf16_lossy(&row.CurrentName()?).ends_with(&name)
                        {
                            return row.SetFocus();
                        }
                    }
                }
                Err(windows::core::Error::empty())
            })
        })
        .expect("focus the requested cycle row");
        // SAFETY: the isolated desktop has the test window in front, with its row focused.
        unsafe {
            keybd_event(key.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(key.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        let remove = localizer.text_with_pairs("ui-label-remove-layout", &[("name", name)]);
        uia::wait_until(wait, || {
            uia::has_named_element(window, &remove).then_some(())
        })
        .unwrap_or_else(|| panic!("expected the detail action {remove}"));
    }
}
