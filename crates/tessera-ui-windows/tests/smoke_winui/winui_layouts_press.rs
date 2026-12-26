// SPDX-License-Identifier: GPL-3.0-or-later
//! Each control of the layout card, used through UI Automation while the page shows monitor A:
//! the change goes to the session for that monitor, and the control shows what the session holds.

use std::rc::Rc;
use std::time::Duration;
use tessera_app_test_support::control_walk::layout_card::LayoutCard;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};

use crate::common::uia;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn every_control_of_the_card_sends_its_change_and_shows_the_answer() {
    let _live = uia::live_window();
    let localizer = Localizer::with_locale("en");
    let held = LayoutCard::open(tessera_ui::Platform::Windows);
    let names = held.names();
    let model = |card: &LayoutCard| {
        let mut model = card.model();
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        model
    };
    let read = held.clone();
    let write = held.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model(&held),
        Rc::new(move || model(&read)),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            write.apply(&change);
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
    let stepper_shows = |name: &str, value: f64| uia::stepper_number(window, name) == Some(value);
    let set_stepper = |name: &str, value: u32| {
        until(name, &|| uia::set_stepper(window, name, value));
    };
    let set = |name: &str, value: f64| {
        until(name, &|| uia::set_named_number(window, name, value));
    };

    // An arrow key adds one to the slider or takes one from it: it goes to the next step that way.
    for (value, size) in MAIN_PANE_SIZES
        .map(|size| (f64::from(size), size))
        .into_iter()
        .chain([(69.0, 60), (59.0, 50), (51.0, 60), (40.0, 40)])
    {
        set(&names.size, value);
        until(&names.size, &|| {
            held.model().main_pane_ratio_percent == size && shows(&names.size, f64::from(size))
        });
    }
    set_stepper(&names.count, 2);
    until(&names.count, &|| {
        held.model().main_pane_count == 2 && stepper_shows(&names.count, 2.0)
    });
    let before = held.saved();
    set_stepper(&names.sample, 5);
    until(&names.sample, &|| stepper_shows(&names.sample, 5.0));
    assert_eq!(held.saved(), before);
    set(&names.step, 12.0);
    until(&names.step, &|| {
        (held.model().layouts.window_resize_step - 12.0).abs() < 1e-9 && shows(&names.step, 12.0)
    });

    let tall = localizer.text("ui-layout-tall");
    let menu = names.move_layout;
    let remove = names.remove;
    let wide = localizer.text("ui-layout-wide");
    let row_top = |name: &str| {
        uia::with_uia(window, |automation, root| {
            let row = uia::named_element(automation, root, name)?;
            // SAFETY: read the rectangle of the element in the test window.
            unsafe { Ok(row.CurrentBoundingRectangle()?.top) }
        })
    };
    until(
        "initial order",
        &|| matches!((row_top(&wide), row_top(&tall)), (Some(a), Some(b)) if a < b),
    );
    until(&menu, &|| uia::invoke_named(window, &menu));
    let start = localizer.text("ui-layouts-move-start");
    until(&start, &|| uia::desktop_invoke(&start));
    until("moved", &|| {
        held.model().layouts.active_cycle == [LayoutId::Tall, LayoutId::Wide, LayoutId::Column]
            && matches!((row_top(&tall), row_top(&wide)), (Some(a), Some(b)) if a < b)
    });
    let used = names.use_layout;
    until(&remove, &|| uia::invoke_named(window, &remove));
    until("removed", &|| {
        held.model().layouts.active_cycle == [LayoutId::Wide, LayoutId::Column]
            && !uia::has_named_element(window, &remove)
            && uia::has_named_element(window, &used)
    });

    // The next card is not in use: its main pane is not offered until it is.
    assert!(
        !uia::set_named_number(window, &names.size, 60.0),
        "the size is offered"
    );
    assert_eq!(held.model().main_pane_ratio_percent, 40);
    until(&used, &|| uia::invoke_named(window, &used));
    until("in use", &|| {
        held.model().selected_layout == LayoutId::Wide && !uia::has_named_element(window, &used)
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
