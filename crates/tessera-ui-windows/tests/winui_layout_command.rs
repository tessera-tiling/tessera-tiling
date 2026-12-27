// SPDX-License-Identifier: GPL-3.0-or-later
//! The custom-layout command sits below its tabs and its Copy command stays inside the window.
#![cfg(windows)]

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::extension::Feature;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::UI::Accessibility::TreeScope_Descendants;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, PostMessageW, WM_CLOSE};

mod common;

use common::uia::{largest_live_named, process_window, wait_until, with_uia};

#[test]
fn command_starts_below_the_tabs_and_copy_stays_inside_the_window() {
    let _live = common::uia::live_window();
    for compact in [false, true] {
        check_command(compact);
    }
}

fn check_command(compact: bool) {
    let _area = compact.then(common::work_area::narrow_work_area);
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.features = [Feature::CUSTOM_LAYOUTS].into_iter().collect();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let window =
        wait_until(Duration::from_secs(30), process_window).expect("Layouts window appears");
    let command_name = "tessera layout new my-layout";
    let copy_name = localizer.text(tessera_i18n::ids::UI_LAYOUTS_CLI_COPY);
    let (command, copy, tabs_bottom) = wait_until(Duration::from_secs(30), || {
        with_uia(window, |automation, root| {
            // SAFETY: these calls read the live UIA tree and its element bounds.
            unsafe {
                let command = largest_live_named(automation, root, command_name)?
                    .CurrentBoundingRectangle()?;
                let copy =
                    largest_live_named(automation, root, &copy_name)?.CurrentBoundingRectangle()?;
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut bottom = 0;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    let name = String::from_utf16_lossy(&element.CurrentName()?);
                    if matches!(name.as_str(), "New" | "Check" | "Watch") {
                        bottom = bottom.max(element.CurrentBoundingRectangle()?.bottom);
                    }
                }
                Ok((bottom > 0).then_some((command, copy, bottom)))
            }
        })
        .flatten()
    })
    .expect("the tabs, command and Copy action appear");
    let mut frame = RECT::default();
    // SAFETY: `window` is live and `frame` is a valid output pointer.
    unsafe { GetWindowRect(window, &raw mut frame) }.expect("window bounds");
    assert!(
        command.top >= tabs_bottom,
        "command is beside its tabs: {command:?}"
    );
    assert!(
        copy.right <= frame.right && copy.left >= frame.left,
        "Copy action is outside the window: {copy:?} and {frame:?}"
    );
    // SAFETY: only close the Preferences window opened by this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    wait_until(Duration::from_secs(30), || {
        (process_window() != Some(window)).then_some(())
    })
    .expect("window closes");
}
