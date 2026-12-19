// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page: "Main area size" is the value as text above a slider that fills the row,
//! with no number box beside it (prototype `.knob-line`).

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::UI::Accessibility::TreeScope_Descendants;

use crate::common;

const SLIDER: i32 = 50015;
const TEXT: i32 = 50020;
const EDIT: i32 = 50004;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_main_area_size_slider_fills_its_row() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("layouts window appears");
    std::thread::sleep(Duration::from_secs(3));
    let (sliders, edits) = common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let (mut sliders, mut edits) = (Vec::new(), 0);
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let r = e.CurrentBoundingRectangle()?;
                if r.right <= r.left {
                    continue;
                }
                match e.CurrentControlType()?.0 {
                    SLIDER => sliders.push((e.CurrentName()?.display().to_string(), r)),
                    // Spin boxes and number boxes are edit controls.
                    50004 => edits += 1,
                    _ => {}
                }
            }
            Ok((sliders, edits))
        }
    })
    .expect("the page is read");
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    let dip = |pixels: i32| f64::from(pixels) * 96.0 / f64::from(dpi);
    eprintln!("SLIDERS {sliders:?} edits {edits}");
    let ratio = sliders
        .iter()
        .find(|(name, _)| name.to_lowercase().contains("main pane size"))
        .unwrap_or_else(|| panic!("the main area size slider is drawn: {sliders:?}"));
    assert!(
        dip(ratio.1.right - ratio.1.left) >= 300.0,
        "the slider {:?} does not fill its row",
        ratio.1
    );
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_main_area_size_reads_its_value_over_a_track_the_row_wide() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("layouts window appears");
    std::thread::sleep(Duration::from_secs(3));
    let (sliders, texts, edits) = common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let (mut sliders, mut texts, mut edits) = (Vec::new(), Vec::new(), Vec::new());
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let r = e.CurrentBoundingRectangle()?;
                if r.right <= r.left {
                    continue;
                }
                let name = e.CurrentName()?.display().to_string();
                match e.CurrentControlType()?.0 {
                    SLIDER => sliders.push((name, r)),
                    TEXT => texts.push((name, r)),
                    EDIT => edits.push(r),
                    _ => {}
                }
            }
            Ok((sliders, texts, edits))
        }
    })
    .expect("the page is read");
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    let dip = |pixels: i32| f64::from(pixels) * 96.0 / f64::from(dpi);
    let track = sliders
        .iter()
        .find(|(name, _)| name.to_lowercase().contains("main pane size"))
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("the main area size slider is drawn: {sliders:?}"));
    let label = texts
        .iter()
        .filter(|(name, r)| name == "Main pane size" && r.bottom <= track.top + 2)
        .max_by_key(|(_, r)| r.bottom)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("the row label stands above the track: {texts:?}"));
    let value = texts
        .iter()
        .find(|(name, r)| {
            name.trim_end().ends_with('%')
                && r.bottom <= track.top + 2
                && r.top < label.bottom
                && label.top < r.bottom
        })
        .map(|(name, r)| (name.clone(), *r))
        .unwrap_or_else(|| panic!("the value is text on the label's line: {texts:?}"));
    assert!(
        value.1.left >= label.right,
        "the value {value:?} stands right of the label {label:?}"
    );
    assert!(
        dip((track.left - label.left).abs()) <= 4.0,
        "the track {track:?} starts under the label {label:?}"
    );
    assert!(
        dip((track.right - value.1.right).abs()) <= 4.0,
        "the track {track:?} ends under the value {value:?}"
    );
    let boxed: Vec<_> = edits
        .iter()
        .filter(|r| r.top < track.bottom && label.top < r.bottom)
        .collect();
    assert!(boxed.is_empty(), "no number box sits in the row: {boxed:?}");
}
