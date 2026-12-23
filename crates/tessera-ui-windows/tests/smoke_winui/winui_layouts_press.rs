// SPDX-License-Identifier: GPL-3.0-or-later
//! Each control of the layout card, used through UI Automation while the page shows monitor A:
//! the change goes to the session for that monitor, and the control shows what the session holds.

use std::rc::Rc;
use std::time::Duration;
use tessera_app_test_support::control_walk::layout_card::LayoutCard;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::layouts::RATIO_PRESETS;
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
    let set = |name: &str, value: f64| {
        until(name, &|| uia::set_named_number(window, name, value));
    };

    for percent in RATIO_PRESETS {
        let title = format!("{percent}%");
        until(&title, &|| uia::invoke_named(window, &title));
        until(&title, &|| {
            held.model().main_pane_ratio_percent == percent
                && shows(&names.size, f64::from(percent))
        });
    }
    set(&names.size, 40.0);
    until(&names.size, &|| {
        held.model().main_pane_ratio_percent == 40 && shows(&names.size, 40.0)
    });
    set(&names.count, 2.0);
    until(&names.count, &|| {
        held.model().main_pane_count == 2 && shows(&names.count, 2.0)
    });
    let before = held.saved();
    set(&names.sample, 5.0);
    until(&names.sample, &|| shows(&names.sample, 5.0));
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
