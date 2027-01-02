// SPDX-License-Identifier: GPL-3.0-or-later
//! The name of every page in every language: said by the header of the page, whole in the sidebar.

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::pages::shell::nav_item_id;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_platform_windows::render::text::text_width;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::preferences::pages::navigation_entries;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::UI::Accessibility::UIA_TextControlTypeId;

use crate::common::keys::elements;
use crate::common::uia::{close, dip, live_window, process_window, wait_until};

const WAIT: Duration = Duration::from_secs(20);

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn every_page_is_named_by_its_header_and_whole_in_the_sidebar_in_each_language() {
    let _live = live_window();
    let mut faults = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        let words = Localizer::with_locale(locale);
        let mut model = PreferencesModel::new(&words);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let entries = navigation_entries(&words, &model);
        let snapshot = model.clone();
        let adapter = Win32RuntimeAdapter::new();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        for entry in entries {
            adapter.activate_action(&preferences_page_action(entry.section));
            let window = wait_until(WAIT, process_window).expect("the window appears");
            let title = entry.section.heading_id().text(&words);
            let headings = || -> Vec<String> {
                elements(window)
                    .into_iter()
                    .filter(|read| read.heading == Some(1))
                    .map(|read| read.name)
                    .collect()
            };
            if wait_until(WAIT, || (headings() == [title.as_str()]).then_some(())).is_none() {
                faults.push(format!(
                    "{locale}: the header says {:?}, not {title:?}",
                    headings()
                ));
            }
            let all = elements(window);
            let id = nav_item_id(entry.section).to_string();
            let Some(row) = all
                .iter()
                .find(|read| read.id == id && read.name.starts_with(&entry.label))
            else {
                faults.push(format!("{locale}: no row says {:?}", entry.label));
                continue;
            };
            let shown = all
                .iter()
                .filter(|read| read.kind == UIA_TextControlTypeId && read.name == entry.label)
                .find(|read| {
                    read.bounds.top >= row.bounds.top && read.bounds.bottom <= row.bounds.bottom
                })
                .map_or(0.0, |read| {
                    dip(window, read.bounds.right - read.bounds.left)
                });
            let whole = f64::from(text_width(
                &entry.label,
                Win32Translation::FONT_PIXELS,
                Weight::Regular.css().into(),
            ));
            // WinUI and GDI round the width of a glyph differently.
            if shown < whole * 0.98 - 2.0 {
                faults.push(format!(
                    "{locale}: {:?} is {shown} wide and needs {whole}",
                    entry.label
                ));
            }
        }
        if let Some(window) = process_window() {
            close(window);
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
