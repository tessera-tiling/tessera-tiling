// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar gives way to a section picker, the title bar keeps only the switch, and a choice and a slider take the row.
//!
//! The preferences window on a work area at or under `COMPACT_WIDTH`, measured on the live
//! AppKit views. No Mac offers such a
//! screen, so the adapter is told a narrower work area (`set_work_area_width_for_test`).
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it. Needs a macOS
//! session with a window server. Each case builds its own adapter; a name on the command line
//! runs only the cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::settle;

    use crate::narrow_form::*;

    use objc2_app_kit::{
        NSAccessibility, NSPopUpButton, NSSlider, NSStackView, NSSwitch, NSTextField,
        NSUserInterfaceLayoutOrientation, NSView,
    };
    use objc2_foundation::NSRect;

    use tessera_i18n::Localizer;
    use tessera_ui::ActionBus;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::toolkit::layout::{LayoutSpec, TranslationTable, WindowSpec};
    use tessera_ui::toolkit::names::{Measure, Spacing, Text};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;

    /// A narrow window width, well under `COMPACT_WIDTH`.
    const NARROW: u32 = 430;

    /// No sidebar; a "Sections" strip with a pop-up of every page leads the content, and
    /// choosing an item shows that page.
    fn the_sidebar_gives_way_to_a_section_picker(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Session);
        let width = window.contentView().expect("content").frame().size.width;
        if width > f64::from(WindowSpec::PREFERENCES.compact_width()) {
            broken.push(format!("the window is {width} pt wide, not compact"));
        }
        if !sidebar_collapsed(&window) {
            broken.push("the sidebar is not collapsed".to_owned());
        }
        let name = Localizer::with_locale("en").text("ui-nav-section");
        let picker = found(&window, "NSPopUpButton")
            .into_iter()
            .filter_map(|view| view.downcast::<NSPopUpButton>().ok())
            .find(|popup| {
                popup
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == name)
            });
        let Some(picker) = picker else {
            broken.push("no section pop-up over the page".to_owned());
            close(&window);
            return broken;
        };
        let placeholder = Localizer::with_locale("en").text("ui-nav-search-placeholder");
        let search = found(&window, "NSSearchField")
            .into_iter()
            .filter_map(|view| view.downcast::<NSTextField>().ok())
            .find(|field| {
                field
                    .placeholderString()
                    .is_some_and(|text| text.to_string() == placeholder)
            });
        if search.is_some_and(|field| !field.isHiddenOrHasHiddenAncestor()) {
            broken.push("the compact window shows the search field".to_owned());
        }
        if picker.titleOfSelectedItem().map(|title| title.to_string())
            != Some(window.title().to_string())
        {
            broken.push("the pop-up does not show the page of the window".to_owned());
        }
        // Choose the third page (Rules): the window follows.
        picker.selectItemAtIndex(2);
        // SAFETY: sends the action of a control of the window, on the main thread.
        unsafe { picker.sendAction_to(picker.action(), picker.target().as_deref()) };
        settle(&window);
        let chosen = picker.itemTitleAtIndex(2).to_string();
        if window.title().to_string() != chosen {
            broken.push(format!(
                "choosing {chosen:?} shows {:?}",
                window.title().to_string()
            ));
        }
        // And a page chosen elsewhere moves the pop-up.
        adapter.activate_action(&preferences_page_action(SectionId::Spacing));
        settle(&window);
        if picker.titleOfSelectedItem().map(|title| title.to_string())
            != Some(window.title().to_string())
        {
            broken.push("the pop-up does not follow a page opened from outside".to_owned());
        }
        close(&window);
        broken
    }

    /// The pop-up has a visible "Section" label (`ui-nav-section`) over it, in the same column.
    fn the_section_picker_has_a_visible_label(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Session);
        let name = Localizer::with_locale("en").text("ui-nav-section");
        let picker = found(&window, "NSPopUpButton").into_iter().find(|view| {
            view.accessibilityLabel()
                .is_some_and(|label| label.to_string() == name)
        });
        let Some(picker) = picker else {
            broken.push("no section pop-up over the page".to_owned());
            close(&window);
            return broken;
        };
        let line = superview(&picker).expect("the pop-up sits in a column");
        let under = rect(&picker);
        match found(&window, "NSTextField")
            .into_iter()
            .filter_map(|view| view.downcast::<NSTextField>().ok())
            .find(|field| field.stringValue().to_string() == name)
        {
            None => broken.push(format!("no visible label {name:?}")),
            Some(field) => {
                if field.isHiddenOrHasHiddenAncestor() || field.alphaValue() < 1.0 {
                    broken.push("the sections label is hidden".to_owned());
                }
                if superview(&field).as_deref() != Some(&*line) {
                    broken.push("the label is not in the pop-up's column".to_owned());
                }
                let frame = rect(&field);
                if frame.size.width < 1.0
                    || frame.origin.y + 0.5 < under.origin.y + under.size.height
                {
                    broken.push("the label is not over the pop-up".to_owned());
                }
            }
        }
        close(&window);
        broken
    }

    /// The organization switch alone in the title bar: its state text is hidden.
    fn the_title_bar_keeps_only_the_switch(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Session);
        let accessories = window.titlebarAccessoryViewControllers();
        let Some(strip) = accessories.iter().next().map(|accessory| accessory.view()) else {
            broken.push("no title bar strip".to_owned());
            close(&window);
            return broken;
        };
        let mut texts = Vec::new();
        all_of_class(&strip, "NSTextField", &mut texts);
        let mut switches = Vec::new();
        all_of_class(&strip, "NSSwitch", &mut switches);
        if switches.len() != 1 {
            broken.push(format!("{} switches in the strip", switches.len()));
        }
        if texts.is_empty() || texts.iter().any(|text| !text.isHidden()) {
            broken.push("the state text of the switch is shown".to_owned());
        }
        if switches
            .first()
            .and_then(|switch| switch.downcast_ref::<NSSwitch>())
            .and_then(|switch| switch.accessibilityLabel())
            .is_none()
        {
            broken.push("the switch lost its accessible name".to_owned());
        }
        close(&window);
        broken
    }

    /// A pop-up row has its control under the text, as wide as the row; a slider row keeps
    /// the knob at the core's narrow width, the value box right after it (`.ctl {
    /// justify-content: flex-start }`).
    fn a_choice_and_a_slider_take_the_row(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Application);
        let (mut stacked, mut described) = (0, 0);
        let section_name = Localizer::with_locale("en").text("ui-nav-section");
        for view in found(&window, "NSPopUpButton") {
            if view
                .accessibilityLabel()
                .is_some_and(|label| label.to_string() == section_name)
            {
                continue;
            }
            let Some(row) = superview(&view) else {
                continue;
            };
            // A compact row is a vertical stack with its control under the text.
            let stacked_row = row.downcast_ref::<NSStackView>().is_some_and(|stack| {
                stack.orientation() == NSUserInterfaceLayoutOrientation::Vertical
            });
            if !stacked_row || view.isHiddenOrHasHiddenAncestor() {
                continue;
            }
            let (popup, row) = (rect(&view), rect(&row));
            // The row pads itself (the card holds its rows edge to edge): the control takes
            // the row less the same padding on both sides.
            let before = popup.origin.x - row.origin.x;
            let after = (row.origin.x + row.size.width) - (popup.origin.x + popup.size.width);
            if (before - after).abs() > 2.0 || before < -0.5 || before > 40.0 {
                broken.push(format!(
                    "a pop-up row: {before:.0} pt before the control and {after:.0} pt after it, in a row of {:.0} pt",
                    row.size.width
                ));
            } else {
                stacked += 1;
            }
            // `.copy>p`: a description stands the help gap under the title of its row.
            fn texts_in(view: &NSView, into: &mut Vec<NSRect>) {
                for part in view.subviews().iter() {
                    if part.isHidden() {
                        continue;
                    }
                    match part.downcast_ref::<NSTextField>() {
                        Some(text) if !text.stringValue().is_empty() => into.push(rect(&part)),
                        Some(_) => {}
                        None => texts_in(&part, into),
                    }
                }
            }
            let row_view = superview(&view).expect("the row");
            let mut texts = Vec::new();
            texts_in(&row_view, &mut texts);
            texts.sort_by(|a, b| b.max_y().total_cmp(&a.max_y()));
            if let [title, description, ..] = texts.as_slice() {
                described += 1;
                let gap = title.origin.y - description.max_y();
                let help = f64::from(AppKitTable.spacing(Spacing::RowDescription));
                if (gap - help).abs() > 1.5 {
                    broken.push(format!(
                        "a stacked description stands {gap:.1} pt under its title, not {help}"
                    ));
                }
            }
        }
        if stacked == 0 {
            broken.push("no pop-up row of the Application page is stacked".to_owned());
        }
        if described == 0 {
            broken
                .push("no stacked pop-up row of the Application page has a description".to_owned());
        }
        close(&window);

        let window = open(adapter, NARROW, SectionId::Spacing);
        let sliders: Vec<_> = found(&window, "NSSlider")
            .into_iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .collect();
        if sliders.is_empty() {
            broken.push("no slider on the Spacing page".to_owned());
        }
        let narrow = f64::from(AppKitTable.metric(Measure::SliderNarrowWidth));
        for slider in &sliders {
            let width = rect(slider).size.width;
            // The parts beside the knob start right after it, the gap of the line away.
            let line_view = superview(slider);
            let packed = line_view
                .as_ref()
                .and_then(|view| view.downcast_ref::<NSStackView>())
                .is_some_and(|stack| {
                    let next = stack
                        .arrangedSubviews()
                        .iter()
                        .filter(|part| !part.isHidden() && **part != **slider)
                        .map(|part| rect(&part).origin.x)
                        .fold(f64::INFINITY, f64::min);
                    let end = rect(slider).origin.x + width;
                    (next - end - stack.spacing()).abs() <= 2.0
                });
            if (width - narrow).abs() > 1.0
                || !packed
                || slider.downcast_ref::<NSSlider>().is_none()
            {
                let mut chain = String::new();
                let mut at = superview(slider);
                while let Some(up) = at {
                    chain.push_str(&format!(
                        " {}:{:.0}@{:.0}",
                        up.class().name().to_string_lossy(),
                        rect(&up).size.width,
                        rect(&up).origin.x
                    ));
                    at = superview(&up);
                }
                broken.push(format!(
                    "a slider is {width:.0} pt wide:{chain} win {:?} min {:?}",
                    window.frame(),
                    window.contentMinSize()
                ));
            }
        }
        close(&window);
        broken
    }

    /// The page introduction takes one line in the wide window, two in a 430 pt narrow
    /// window, and never fewer room than its lines need.
    fn the_mouse_introduction_wraps(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let text = Localizer::with_locale("en").text("ui-header-desc-mouse");
        let role = LayoutSpec::description().text.unwrap_or(Text::Body);
        let line = AppKitTable.text(role);
        for (width, lines) in [(WindowSpec::PREFERENCES.width(), 1.0), (NARROW, 2.0)] {
            let window = open(adapter, width, SectionId::Mouse);
            let field = found(&window, "NSTextField")
                .into_iter()
                .filter_map(|view| view.downcast::<NSTextField>().ok())
                .find(|field| field.stringValue().to_string() == text);
            match field {
                None => broken.push(format!("the mouse introduction is missing at {width} pt")),
                Some(field) => {
                    let height = field.frame().size.height;
                    if (height / line).round() != lines {
                        broken.push(format!(
                            "the mouse introduction is {height:.1} pt tall at {width} pt: \
                             {lines} line(s) of {line} pt expected"
                        ));
                    }
                }
            }
            close(&window);
        }
        broken
    }

    pub fn main() {
        let cases: [Case; 5] = [
            (
                "the_sidebar_gives_way_to_a_section_picker",
                the_sidebar_gives_way_to_a_section_picker,
            ),
            (
                "the_section_picker_has_a_visible_label",
                the_section_picker_has_a_visible_label,
            ),
            (
                "the_title_bar_keeps_only_the_switch",
                the_title_bar_keeps_only_the_switch,
            ),
            (
                "a_choice_and_a_slider_take_the_row",
                a_choice_and_a_slider_take_the_row,
            ),
            ("the_mouse_introduction_wraps", the_mouse_introduction_wraps),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
