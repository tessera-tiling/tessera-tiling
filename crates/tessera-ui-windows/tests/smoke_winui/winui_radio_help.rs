// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page: the help line under a notification radio starts past the round
//! control, in line with the radio's label (the core's `RadioTitleInset`, 20 px in the WinUI
//! table), not at the radio's own left edge.
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::TreeScope_Descendants;

use crate::common;

const RADIO: i32 = 50013;
const TEXT: i32 = 50020;
const INSET_DIP: f64 = 20.0;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_radio_help_line_starts_in_line_with_the_radio_label() {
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
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("the application page appears");
    std::thread::sleep(Duration::from_secs(3));
    // The notification radios close the page, below the fold of the opening size.
    common::uia::with_uia(window, |automation, root| {
        common::uia::scroll_to_end(automation, root)
    })
    .expect("the page scrolls");
    std::thread::sleep(Duration::from_secs(1));
    let (radios, texts) = common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let (mut radios, mut texts) = (Vec::new(), Vec::new());
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let r = e.CurrentBoundingRectangle()?;
                if r.right <= r.left {
                    continue;
                }
                match e.CurrentControlType()?.0 {
                    RADIO => radios.push(r),
                    TEXT => texts.push((e.CurrentName()?.display().to_string(), r)),
                    _ => {}
                }
            }
            Ok((radios, texts))
        }
    })
    .expect("the page is read");
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    let dip = |pixels: i32| f64::from(pixels) * 96.0 / f64::from(dpi);
    let helps: Vec<&(String, RECT)> = texts
        .iter()
        .filter(|(name, _)| {
            name.contains("notification center") || name.contains("brief card in the middle")
        })
        .collect();
    assert!(
        !helps.is_empty(),
        "the notification radios carry their help: {texts:?}"
    );
    for (name, help) in helps {
        // The radio the line explains: the nearest one above it that it overlaps across.
        let radio = radios
            .iter()
            .filter(|r| r.bottom <= help.top + 2 && r.left < help.right && help.left < r.right)
            .max_by_key(|r| r.bottom)
            .unwrap_or_else(|| panic!("a radio stands above {name:?}: {radios:?}"));
        let inset = dip(help.left - radio.left);
        assert!(
            inset >= INSET_DIP - 1.0,
            "{name:?} starts {inset:.1} DIP past its radio ({help:?} under {radio:?}), not {INSET_DIP}"
        );
    }
}
