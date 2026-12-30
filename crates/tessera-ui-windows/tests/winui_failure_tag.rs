// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(windows)]
//! The tag of a custom layout that fails, as WinUI paints it in each scheme.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{Printed, bring_to_foreground, process_window, pump_for, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus, OpenWindows, PreferencesModel};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ActionBus, Design, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationScrollItemPattern, TreeScope_Descendants,
    UIA_ScrollItemPatternId, UIA_TextControlTypeId,
};
use windows::core::Interface;

const APPEAR: Duration = Duration::from_secs(30);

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
    let text = || -> Option<RECT> {
        with_uia(window, |automation, root| {
            // SAFETY: COM reads on elements of this live window while `with_uia` holds COM.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element: IUIAutomationElement = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_TextControlTypeId
                        && String::from_utf16_lossy(&element.CurrentName()?) == word
                    {
                        if let Ok(pattern) = element.GetCurrentPattern(UIA_ScrollItemPatternId) {
                            if let Ok(item) = pattern.cast::<IUIAutomationScrollItemPattern>() {
                                item.ScrollIntoView()?;
                            }
                        }
                        return Ok(Some(element.CurrentBoundingRectangle()?));
                    }
                }
                Ok(None)
            }
        })
        .flatten()
    };
    wait_until(APPEAR, text).expect("the tag is a text element of the Layouts page");
    pump_for(Duration::from_millis(500));
    let rect = text().expect("the tag stays");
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
