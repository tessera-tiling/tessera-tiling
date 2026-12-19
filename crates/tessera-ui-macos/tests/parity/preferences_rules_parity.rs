// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page keeps structure where a list is empty and where a rule has an
//! icon: (1) an empty list stays on the page, under its own title and hint, with the title
//! and hint of its own empty state in a card and, for the exceptions only, the button that
//! starts the first rule; there is one empty card per empty
//! list, no more. (2) A rule's application name is plain text that wraps and is never cut.
//! (3) The legend of the radios is a title and the switch of the small windows is named.
//!
//! `harness = false`: the page is made of `NSView`s that only exist on the process main thread.
//! The window is transparent and click-through before the run loop draws it. Needs a macOS
//! session with a window server.
//!
//! What this does not prove: the look of the page next to capture (UNRUN the
//! capture is taken on a Mac by hand).
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use crate::common::{present_invisibly, run_case, settle, views};
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSLineBreakMode,
        NSSwitch, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_i18n::Localizer;
    use tessera_settings::FloatingBundle;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn without_rules() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    fn with_a_rule() -> PreferencesModel {
        let mut model = without_rules();
        model.floating.applications = vec![FloatingBundle {
            bundle_id: "com.apple.calculator".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }];
        model
    }

    fn open(
        adapter: &AppKitRuntimeAdapter,
        build: fn() -> PreferencesModel,
        width: u32,
    ) -> Retained<NSWindow> {
        adapter.configure_preferences(
            build(),
            Rc::new(build),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter.set_work_area_width_for_test(Some(width));
        let mtm = MainThreadMarker::new().expect("main");
        let window = present_invisibly(adapter, mtm, SectionId::Rules);
        window.setContentSize(NSSize::new(
            f64::from(width),
            f64::from(WindowSpec::PREFERENCES.height()),
        ));
        settle(&window);
        window
    }

    fn text_field(views: &[Retained<NSView>], text: &str) -> Option<Retained<NSView>> {
        views
            .iter()
            .find(|view| {
                !view.isHidden()
                    && view
                        .downcast_ref::<NSTextField>()
                        .is_some_and(|field| field.stringValue().to_string() == text)
            })
            .cloned()
    }

    /// How many empty cards the page draws: one title of an empty list each.
    fn empty_cards(window: &NSWindow) -> usize {
        let localizer = Localizer::with_locale("en");
        let titles = [
            localizer.text("ui-rules-area-empty-title"),
            localizer.text("ui-rules-exceptions-empty-title"),
        ];
        views(window)
            .iter()
            .filter(|view| {
                !view.isHidden()
                    && view
                        .downcast_ref::<NSTextField>()
                        .is_some_and(|field| titles.contains(&field.stringValue().to_string()))
            })
            .count()
    }

    fn empty_lists_stay(adapter: &AppKitRuntimeAdapter, problems: &mut Vec<String>) {
        let window = open(adapter, without_rules, 960);
        let views = views(&window);
        let localizer = Localizer::with_locale("en");
        let say = |id: &str| localizer.text(id);
        for id in [
            "ui-rules-area-title",
            "ui-rules-area-empty-title",
            "ui-rules-area-empty-hint",
            "ui-rules-exceptions-title",
            "ui-rules-exceptions-empty-title",
            "ui-rules-exceptions-empty-hint",
        ] {
            if text_field(&views, &say(id)).is_none() {
                problems.push(format!("the empty page shows no {id}"));
            }
        }
        // One card per empty list: both lists are empty here, so two titles, not one or three.
        let cards = empty_cards(&window);
        if cards != 2 {
            problems.push(format!(
                "the page has {cards} empty cards for 2 empty lists"
            ));
        }
        let title = text_field(&views, &say("ui-rules-exceptions-empty-title"));
        let choose = views.iter().find(|view| {
            !view.isHidden()
                && view.downcast_ref::<NSButton>().is_some_and(|button| {
                    button.title().to_string() == say("ui-rules-empty-action")
                })
        });
        match (title, choose) {
            // The title and the button are children of the same empty block.
            (Some(title), Some(choose)) => {
                // SAFETY: plain getters of views of the window, on the main thread.
                let card = |view: &NSView| unsafe { view.superview().and_then(|p| p.superview()) };
                let same_block = match (card(&title), card(choose)) {
                    (Some(a), Some(b)) => std::ptr::eq(&*a, &*b),
                    _ => false,
                };
                if !same_block {
                    problems.push("the first-rule button is away from the empty title".to_owned());
                }
            }
            _ => problems.push("the empty exceptions list has no first-rule button".to_owned()),
        }
        window.close();
        // A rule in the exceptions leaves only the area list empty.
        let window = open(adapter, with_a_rule, 960);
        let cards = empty_cards(&window);
        if cards != 1 {
            problems.push(format!("the page has {cards} empty cards for 1 empty list"));
        }
        window.close();
    }

    /// The rule card's application name is plain text that wraps
    /// `.rule-row .when` with no ellipsis: no line limit, no cut, and the label is as tall as
    /// its text needs at its width.
    fn a_row_label_wraps_and_is_not_cut(
        adapter: &AppKitRuntimeAdapter,
        problems: &mut Vec<String>,
    ) {
        let window = open(adapter, with_a_rule, 960);
        let views = views(&window);
        let name = views.iter().find_map(|view| {
            view.downcast_ref::<NSTextField>()
                .filter(|field| field.stringValue().to_string().contains("alculator"))
                .map(|field| field.retain())
        });
        match name {
            None => problems.push("the rule row shows no application name".to_owned()),
            Some(field) => {
                let mode = field.lineBreakMode();
                if mode != NSLineBreakMode::ByWordWrapping
                    && mode != NSLineBreakMode::ByCharWrapping
                {
                    problems.push(format!("the row label does not wrap: {mode:?}"));
                }
                if field.maximumNumberOfLines() != 0 {
                    problems.push(format!(
                        "the row label has {} lines at most, not every line it needs",
                        field.maximumNumberOfLines()
                    ));
                }
                let frame = field.frame();
                let needed = field.cell().map_or(0.0, |cell| {
                    cell.cellSizeForBounds(NSRect::new(
                        NSPoint::ZERO,
                        NSSize::new(frame.size.width, 100_000.0),
                    ))
                    .height
                });
                if needed > frame.size.height + 0.5 {
                    problems.push(format!(
                        "the row label is cut: {} pt tall, its text needs {needed} pt",
                        frame.size.height
                    ));
                }
            }
        }
        window.close();
    }

    /// The legend of the "windows with no rule" radios is a title of the page, and the "small
    /// windows" switch is named for a screen reader by the title of its node. The weight of a
    /// group title is the system heading's: the tree declares a group title, not a weight.
    fn the_mode_legend_and_the_switch_are_named(
        adapter: &AppKitRuntimeAdapter,
        problems: &mut Vec<String>,
    ) {
        let window = open(adapter, without_rules, 960);
        let localizer = Localizer::with_locale("en");
        let views = views(&window);
        let legend = localizer.text("ui-label-floating-is-blacklist");
        if text_field(&views, &legend).is_none() {
            problems.push(format!("the page has no \"{legend}\" title"));
        }
        let switch = localizer.text("ui-label-float-small-windows");
        let named = views.iter().any(|view| {
            view.downcast_ref::<NSSwitch>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == switch)
        });
        if !named {
            problems.push(format!("no switch is named \"{switch}\""));
        }
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        assert!(
            run_case(mtm, "preferences_rules_parity", || {
                let mut problems = Vec::new();
                let adapter = AppKitRuntimeAdapter::new();
                crate::common::grant(&adapter);
                empty_lists_stay(&adapter, &mut problems);
                the_mode_legend_and_the_switch_are_named(&adapter, &mut problems);
                a_row_label_wraps_and_is_not_cut(&adapter, &mut problems);
                for problem in &problems {
                    println!("{problem}");
                }
                assert!(
                    problems.is_empty(),
                    "{} Rules page problems",
                    problems.len()
                );
            }),
            "Rules page parity failed"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
