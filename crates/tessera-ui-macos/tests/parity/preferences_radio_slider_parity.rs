// SPDX-License-Identifier: GPL-3.0-or-later
//! A row of options that explain themselves is
//! drawn as radio buttons, each with its line of secondary text under its own title (never as a
//! pop-up that loses the lines); the "Display duration" slider is on screen, beside the value box
//! and the unit.
//!
//! `harness = false`: the views only exist on the process main thread, which libtest never
//! gives a test. The window is made transparent and click-through before the run loop can
//! draw it, and closed at the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSPopUpButton,
        NSSlider, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSRect, NSSize};
    use tessera_i18n::Localizer;
    use tessera_settings::NotificationStyle;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The overlay for the notices: the radios of the page have a chosen option.
    fn model() -> PreferencesModel {
        let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
        // The app fills the terms from the session; the window names the notice owner by them.
        model.general.terms = tessera_ui::preferences::SessionTerms {
            length_unit: tessera_ui::preferences::LengthUnit::Points,
            status_icon: tessera_ui::preferences::StatusIconPlace::MenuBar,
            system_notices: tessera_ui::preferences::SystemNotices::NotificationCenter,
            reserved_area: tessera_ui::preferences::ReservedArea::MenuBarAndDock,
            modifier_names: tessera_ui::preferences::ModifierNames::Glyphs,
        };
        model.general.notification_style = NotificationStyle::Hud;
        model
    }

    /// Every visible view under `view` that satisfies `matches`.
    fn find_all(
        view: &NSView,
        matches: &dyn Fn(&NSView) -> bool,
        found: &mut Vec<Retained<NSView>>,
    ) {
        if view.isHidden() {
            return;
        }
        if matches(view) {
            found.push(view.retain());
        }
        for child in view.subviews() {
            find_all(&child, matches, found);
        }
    }

    /// The frame of `view` in window coordinates, which grow upward.
    fn in_window(view: &NSView) -> NSRect {
        view.convertRect_toView(view.bounds(), None)
    }

    /// The preferences window on `section`, transparent and click-through before the run loop
    /// can draw it, and tall enough for the page.
    fn open(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let window = crate::common::present_invisibly(adapter, mtm, section);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 1000.0_f64.max(minimum.height)));
        for _ in 0..12 {
            if let Some(content) = window.contentView() {
                content.layoutSubtreeIfNeeded();
            }
            spin();
        }
        window
    }

    /// The buttons of the page titled `titles` (the options of its radios), top to bottom; the
    /// accessibility role of a window that is not on screen reads unknown, so the title it is.
    fn radios(content: &NSView, titles: &[String]) -> Vec<Retained<NSButton>> {
        let mut found = Vec::new();
        find_all(
            content,
            &|view| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| titles.contains(&button.title().to_string()))
            },
            &mut found,
        );
        let mut buttons: Vec<Retained<NSButton>> = found
            .into_iter()
            .filter_map(|view| view.downcast::<NSButton>().ok())
            .collect();
        buttons.sort_by(|a, b| in_window(b).origin.y.total_cmp(&in_window(a).origin.y));
        buttons
    }

    /// The visible text lines of the page that stand in a text box of their own.
    fn lines(content: &NSView) -> Vec<(String, NSRect)> {
        let mut found = Vec::new();
        find_all(
            content,
            &|view| view.downcast_ref::<NSTextField>().is_some(),
            &mut found,
        );
        found
            .iter()
            .filter_map(|view| {
                let text = view
                    .downcast_ref::<NSTextField>()?
                    .stringValue()
                    .to_string();
                (!text.is_empty()).then(|| (text, in_window(view)))
            })
            .collect()
    }

    /// Every radio of the page is a radio button, not a pop-up, with a line of text under its
    /// own title that starts past the round control and ends before the next option.
    fn each_radio_explains_itself(content: &NSView, titles: &[String], what: &str) {
        let mut popups = Vec::new();
        find_all(
            content,
            &|view| view.downcast_ref::<NSPopUpButton>().is_some(),
            &mut popups,
        );
        assert!(
            !popups
                .iter()
                .any(|popup| popup
                    .downcast_ref::<NSPopUpButton>()
                    .is_some_and(|popup| titles.contains(
                        &popup
                            .titleOfSelectedItem()
                            .map(|t| t.to_string())
                            .unwrap_or_default()
                    ))),
            "{what}: the options are not a pop-up"
        );
        let radios = radios(content, titles);
        assert_eq!(
            radios.len(),
            titles.len(),
            "{what}: one radio button per option"
        );
        let texts = lines(content);
        for (index, radio) in radios.iter().enumerate() {
            let at = in_window(radio);
            let next_top = radios
                .get(index + 1)
                .map(|next| in_window(next).origin.y + in_window(next).size.height);
            let under = texts.iter().find(|(_, rect)| {
                rect.origin.x > at.origin.x
                    && rect.origin.y + rect.size.height <= at.origin.y + 3.0
                    && at.origin.y - rect.origin.y < 40.0
                    && next_top.is_none_or(|top| rect.origin.y >= top - 1.0)
            });
            assert!(
                under.is_some(),
                "{what}: option {index} (\"{}\") has no line of text under its title",
                radio.title()
            );
        }
    }

    /// "Show notices in" is two radio buttons, each with the line that says what
    /// the reader gets; the first, the chosen one, is on.
    fn the_notices_are_radios_with_a_line_each(adapter: &AppKitRuntimeAdapter) {
        let localizer = Localizer::with_locale("en");
        let window = open(adapter, SectionId::Application);
        let content = window.contentView().expect("the window has content");
        let titles = [
            "ui-notification-style-hud",
            "ui-notification-style-system-macos",
        ]
        .map(|id| localizer.text(id));
        each_radio_explains_itself(&content, &titles, "Show notices in");
        let radios = radios(&content, &titles);
        assert_eq!(
            radios[0].state(),
            1,
            "the overlay, the chosen option, is on"
        );
        assert_eq!(radios[1].state(), 0, "the system notifications are off");
        let texts = lines(&content);
        for id in [
            "ui-notification-style-overlay-help",
            "ui-notification-style-system-help",
        ] {
            let line = localizer.text(id);
            assert!(
                texts.iter().any(|(text, _)| *text == line),
                "the page shows \"{line}\" ({id})"
            );
        }
        // The title of the group stands once, over the first option.
        let title = localizer.text("ui-label-notification-style");
        let titles: Vec<_> = texts.iter().filter(|(text, _)| *text == title).collect();
        assert_eq!(titles.len(), 1, "\"{title}\" is drawn once");
        assert!(
            titles[0].1.origin.y > in_window(&radios[0]).origin.y,
            "the title is over its first option"
        );
        // The radio group the system reads around the options is named by the title for a
        // screen reader.
        // SAFETY: the views are alive in the open window, on the main thread.
        let mut above = unsafe { radios[0].superview() };
        let group = loop {
            let view = above.expect("the options sit in a radio group");
            if view
                .accessibilityRole()
                .is_some_and(|role| role.to_string() == "AXRadioGroup")
            {
                break view;
            }
            // SAFETY: as above.
            above = unsafe { view.superview() };
        };
        assert_eq!(
            group.accessibilityLabel().map(|label| label.to_string()),
            Some(title.clone()),
            "the radio group of the options is named \"{title}\""
        );
        window.close();
    }

    /// The slider of "Display duration" is drawn: it has size, is enabled and stands
    /// at the left of its value box on the same line, the unit after the box.
    fn the_duration_slider_is_visible_beside_its_box(adapter: &AppKitRuntimeAdapter) {
        let localizer = Localizer::with_locale("en");
        let window = open(adapter, SectionId::Application);
        let content = window.contentView().expect("the window has content");
        let name = format!(
            "{} ({})",
            localizer.text("ui-label-hud-duration"),
            localizer.text("ui-unit-milliseconds")
        );
        let mut named = Vec::new();
        find_all(
            &content,
            &|view| {
                view.accessibilityLabel()
                    .is_some_and(|label| label.to_string() == name)
            },
            &mut named,
        );
        let slider = named
            .iter()
            .find(|view| view.downcast_ref::<NSSlider>().is_some())
            .expect("the row has its slider on screen");
        let value = named
            .iter()
            .find(|view| view.downcast_ref::<NSTextField>().is_some())
            .expect("the row has its value box on screen");
        assert!(
            !slider.isHiddenOrHasHiddenAncestor()
                && slider
                    .downcast_ref::<NSSlider>()
                    .is_some_and(|s| s.isEnabled()),
            "the slider is shown and enabled"
        );
        let (slider_at, value_at) = (in_window(slider), in_window(value));
        assert!(
            slider_at.size.width > 0.0 && slider_at.size.height > 0.0,
            "the slider has a size: {slider_at:?}"
        );
        assert!(
            slider_at.origin.x + slider_at.size.width <= value_at.origin.x + 1.0,
            "the slider ends where the box begins: {slider_at:?} / {value_at:?}"
        );
        let middle = |rect: NSRect| rect.origin.y + rect.size.height / 2.0;
        assert!(
            (middle(slider_at) - middle(value_at)).abs() < 8.0,
            "the slider and the box share a line: {slider_at:?} / {value_at:?}"
        );
        let unit = localizer.text("ui-unit-milliseconds");
        let texts = lines(&content);
        let (_, unit_at) = texts
            .iter()
            .find(|(text, rect)| *text == unit && (middle(*rect) - middle(value_at)).abs() < 8.0)
            .expect("the unit stands on the line of the box");
        assert!(
            unit_at.origin.x >= value_at.origin.x + value_at.size.width - 1.0,
            "the unit is after the box"
        );
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        type Case = (&'static str, fn(&AppKitRuntimeAdapter));
        let tests: [Case; 2] = [
            (
                "the_notices_are_radios_with_a_line_each",
                the_notices_are_radios_with_a_line_each,
            ),
            (
                "the_duration_slider_is_visible_beside_its_box",
                the_duration_slider_is_visible_beside_its_box,
            ),
        ];
        for (name, run) in tests {
            run(&adapter);
            println!("test {name} ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
