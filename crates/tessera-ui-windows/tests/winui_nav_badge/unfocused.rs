// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge of the selected row while a window of another process has the focus: its paint
//! against the core's values, in both schemes.

use super::*;
use crate::witness::Witness;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
use tessera_ui::toolkit::names::{Color, ColorSpec};
use tessera_ui::wcag::{contrast_ratio, minimum_contrast};
use tessera_ui_windows::WinUiProviderFactory;

#[test]
#[ignore = "requires an isolated Windows VM desktop"]
fn the_selected_badge_keeps_the_core_paint_without_focus_light() {
    check(SchemeChoice::Light);
}

#[test]
#[ignore = "requires an isolated Windows VM desktop"]
fn the_selected_badge_keeps_the_core_paint_without_focus_dark() {
    check(SchemeChoice::Dark);
}

fn near(a: [i32; 3], b: [i32; 3], by: i32) -> bool {
    (0..3).all(|c| (a[c] - b[c]).abs() <= by)
}

fn check(choice: SchemeChoice) {
    let _live = crate::common::uia::live_window();
    let dark = choice == SchemeChoice::Dark;
    let _provider = WinUiProviderFactory::SYSTEM
        .open(&UiSessionFacts::new(Platform::Windows).with_scheme(choice))
        .expect("the WinUI provider opens");
    let localizer = Localizer::with_locale("en");
    let (model, count) = conflicted(&localizer);
    let level = section_badges(&model)[&SectionId::Shortcuts].level;
    let held = model.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || held.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    let shortcuts = SectionId::Shortcuts.title(&localizer);
    let row = format!("{shortcuts}, {count}");
    let badge = wait_until(APPEAR, || {
        let found = items(window)?;
        let item = found.iter().find(|f| f.name == row && !f.text)?.rect;
        found
            .iter()
            .find(|f| f.name == count && f.text && inside(&f.rect, &item))
            .map(|f| f.rect)
    })
    .expect("the Shortcuts row carries its badge");
    let selected = with_uia(window, |automation, root| {
        // SAFETY: a plain read of the live navigation item.
        unsafe {
            Ok(named_element(automation, root, &row)?
                .GetCurrentPattern(UIA_SelectionItemPatternId)?
                .cast::<IUIAutomationSelectionItemPattern>()?
                .CurrentIsSelected()?
                .as_bool())
        }
    });
    assert_eq!(selected, Some(true), "the Shortcuts row is selected");

    let witness = Witness::in_front();
    crate::common::uia::pump_for(Duration::from_secs(1));

    let values = DrawnValues::for_design(Design::Windows);
    let (fill, ink) = values.nav_badge.colors(level, dark);
    let (fill, ink) = (fill.map(i32::from), ink.map(i32::from));
    let role = values.badge_outline_ink(false);
    let line = platform::recorded_ink(ColorSpec::role(role), dark);
    let line = [line.r, line.g, line.b].map(i32::from);
    let shot = Printed::of(window);
    assert!(witness.is_in_front(), "the window stayed without focus");

    let scale = f64::from(shot.dpi) / 96.0;
    let dips = |value: u32| (f64::from(value) * scale).round() as i32;
    let pad = dips(values.nav_badge.pill.padding_inline);
    let middle = (badge.top + badge.bottom) / 2;
    let painted = shot.at(badge.left - pad / 2 - 1, middle);
    let left = (badge.left - 3 * pad..badge.left)
        .rev()
        .take_while(|&x| near(shot.at(x, middle), fill, 10))
        .last()
        .unwrap_or_else(|| panic!("the pill is {painted:?}, the core says {fill:?}"));
    let ground = shot.at(left - dips(6), middle);
    assert_eq!(
        ground.iter().sum::<i32>() < 3 * 128,
        dark,
        "the row shows the {choice:?} scheme: {ground:?}"
    );
    let beside: Vec<_> = (1..=dips(3)).map(|by| shot.at(left - by, middle)).collect();
    let ring: Vec<_> = beside.iter().filter(|p| near(**p, line, 40)).collect();
    let outline = ring.iter().find(|p| near(***p, line, 10)).map(|p| **p);
    let inked = (badge.left..badge.right)
        .flat_map(|x| (badge.top..badge.bottom).map(move |y| (x, y)))
        .map(|(x, y)| shot.at(x, y))
        .find(|p| near(*p, ink, 10));
    let bytes = |c: [i32; 3]| c.map(|c| c as u8);
    let heard = items(window)
        .into_iter()
        .flatten()
        .find_map(|f| {
            f.name
                .strip_prefix(&format!("{shortcuts}, "))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    assert!(
        outline.is_some(),
        "the outline is {line:?} over {ground:?}: {beside:?}"
    );
    assert_badge_is_core(
        &values,
        dark,
        &count,
        &BadgeDrawn {
            fill: bytes(painted),
            ink: bytes(if inked.is_some() { ink } else { painted }),
            outline: Some(((ring.len() as f64 / scale).round() as u32, role)),
            spoken: heard,
            emphasized: false,
        },
    );
    let ratio = |a: [i32; 3], b: [i32; 3]| contrast_ratio(a.map(f64::from), b.map(f64::from));
    for (what, over, under, role) in [
        (
            "count",
            inked.expect("the count is painted"),
            painted,
            Color::Text,
        ),
        ("outline", outline.expect("checked above"), ground, role),
    ] {
        let least = minimum_contrast(role, false).expect("the core asks for a contrast");
        assert!(
            ratio(over, under) >= least,
            "{what} {over:?} on {under:?}: {} < {least}",
            ratio(over, under)
        );
    }
}
