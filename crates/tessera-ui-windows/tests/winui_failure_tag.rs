// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(windows)]
//! The tag of a custom layout that fails, as WinUI paints it in each scheme.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    Printed, bring_to_foreground, pixel_index, process_window, scroll_until, wait_until,
};
use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus, OpenWindows, PreferencesModel};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ActionBus, Design, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, TreeScope_Descendants, UIA_TextControlTypeId,
};

const APPEAR: Duration = Duration::from_secs(30);

/// The empty rectangle of a row out of view put the samples above and left of the window.
#[test]
fn a_sample_outside_the_window_has_no_pixel() {
    let window = RECT {
        left: 26,
        top: 26,
        right: 1126,
        bottom: 837,
    };
    for (x, y) in [(-24, 0), (25, 26), (26, 25), (1126, 26), (26, 837)] {
        assert_eq!(pixel_index(&window, x, y), None, "({x}, {y})");
    }
    assert_eq!(pixel_index(&window, 26, 26), Some(0));
    assert_eq!(pixel_index(&window, 1125, 836), Some(1100 * 811 - 1));
}

#[test]
fn the_failure_tag_reads_on_its_tint_in_the_light_scheme() {
    failure_tag_reads(SchemeChoice::Light);
}

#[test]
fn the_failure_tag_reads_on_its_tint_in_the_dark_scheme() {
    failure_tag_reads(SchemeChoice::Dark);
}

fn failure_tag_reads(choice: SchemeChoice) {
    let _live = common::uia::live_window();
    let _scheme = platform::notice_test_scheme(choice);
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.layouts.custom_layouts = vec![CustomLayoutRow {
        id: "broken".to_owned(),
        name: "broken.js".to_owned(),
        status: CustomLayoutStatus::Fails("line 1".to_owned()),
    }];
    let held = Rc::new(RefCell::new(model.clone()));
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(PREFERENCES_ACTION);
    let window = wait_until(APPEAR, process_window).expect("the preferences window");
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    bring_to_foreground(window);
    let word = localizer.text("ui-layouts-custom-status-error");
    // The row is below the fold of a short window, and an element out of view has an empty
    // rectangle: the page is scrolled until the tag is on screen and at rest.
    let rect: RECT = scroll_until(window, APPEAR, |automation, root| {
        // SAFETY: COM reads on elements of this live window while `with_uia` holds COM.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element: IUIAutomationElement = all.GetElement(index)?;
                if element.CurrentControlType()? == UIA_TextControlTypeId
                    && !element.CurrentIsOffscreen()?.as_bool()
                    && String::from_utf16_lossy(&element.CurrentName()?) == word
                {
                    let rect = element.CurrentBoundingRectangle()?;
                    if rect.right > rect.left && rect.bottom > rect.top {
                        return Ok(rect);
                    }
                }
            }
            Err(windows::core::Error::empty())
        }
    })
    .expect("the tag is on screen on the Layouts page");
    let padding = DrawnValues::for_design(Design::Windows)
        .areas
        .tag
        .padding_inline;
    let shot = Printed::of(window);
    let pad = (f64::from(padding) * f64::from(shot.dpi) / 96.0).round() as i32;
    let mid = (rect.top + rect.bottom) / 2;
    let fill = shot.at(rect.left - pad / 2 - 1, mid);
    let ground = shot.at(rect.left - 3 * pad, mid);
    assert_ne!(fill, ground, "{choice:?}: the tint is not drawn");
    let ratio = |pixel: [i32; 3]| {
        tessera_ui::wcag::contrast_ratio(pixel.map(f64::from), fill.map(f64::from))
    };
    let best = (rect.top..rect.bottom)
        .flat_map(|y| (rect.left..rect.right).map(move |x| (x, y)))
        .map(|(x, y)| ratio(shot.at(x, y)))
        .fold(1.0, f64::max);
    assert!(
        best >= 4.5,
        "{choice:?}: the ink on {fill:?} is {best:.2}:1"
    );
}
