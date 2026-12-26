// SPDX-License-Identifier: GPL-3.0-or-later
//! The verdict of the Rules page (the tester's answer, after the reader picks an open window in
//! its pop-up) lays out without a conflict: its lines stay inside the column of the page and no view of it has an
//! ambiguous layout, in every shipped locale.
//!
//! `harness = false`: the page is made of `NSView`s that only exist on the process main thread.
//! The window is made transparent and click-through before the run loop draws it. Needs a macOS
//! session with a window server.
//!
//! What this does not prove: the look of the verdict under other fonts or text sizes than the host's.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::settle;
    use crate::common::{Language, placed};
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSButton, NSPopUpButton, NSStackView,
        NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::NSSize;
    use tessera_settings::FloatingBundle;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// A label draws its frame 2 pt wider than its alignment rect on each side.
    const LABEL_INSET: f64 = 2.0;

    /// The model of the session; with `rule`, a floating rule names Firefox, so its verdict has a
    /// winning rule to chain to.
    fn model(language: &Language, rule: bool) -> PreferencesModel {
        let mut model = language.model();
        if rule {
            model.floating.applications = vec![FloatingBundle {
                bundle_id: "firefox".to_owned(),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }];
        }
        model
    }

    fn adapter(language: &Language, rule: bool) -> AppKitRuntimeAdapter {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(language, rule),
            Rc::new({
                let language = language.clone();
                move || model(&language, rule)
            }),
            Rc::new(|| {
                // The rule reaches a window by its identity, as the observer names it.
                let mut firefox = placed("Firefox", 1, 0);
                firefox.identity.bundle_id = Some("firefox".to_owned());
                firefox.identity.wm_class = Some("firefox".to_owned());
                firefox.identity.reported_class = Some("firefox".to_owned());
                OpenWindows::Listed(vec![firefox, placed("Mail", 2, 0)])
            }),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter
    }

    fn present(adapter: &AppKitRuntimeAdapter) -> Retained<NSWindow> {
        adapter.activate_action(&preferences_page_action(SectionId::Rules));
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
        window
    }

    fn class_of(view: &NSView) -> String {
        view.class().name().to_string_lossy().into_owned()
    }

    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find_any(view, matches)
    }

    /// Every view under `view` (the box included) that AppKit finds ambiguous.
    fn ambiguous(view: &NSView, found: &mut Vec<String>) {
        if view.hasAmbiguousLayout() {
            found.push(class_of(view));
        }
        for child in view.subviews() {
            ambiguous(&child, found);
        }
    }

    /// Where a view starts and how wide it is, in the coordinates of `space`.
    fn span(view: &NSView, space: &NSView) -> (f64, f64) {
        let rect = view.convertRect_toView(view.bounds(), Some(space));
        (rect.origin.x, rect.size.width)
    }

    /// A window a rule wins is answered by the chain the core declares: its text and the Edit
    /// button, both shown inside the verdict box.
    fn chain_has_its_edit_button() {
        let language = Language::new("en");
        let adapter = adapter(&language, true);
        let window = present(&adapter);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let picker = find(&content, &|view| {
            view.downcast_ref::<NSPopUpButton>()
                .is_some_and(|popup| popup.numberOfItems() == 2 && !popup.isHidden())
        })
        .and_then(|view| view.downcast::<NSPopUpButton>().ok())
        .expect("the tester offers the two open windows");
        picker.selectItemAtIndex(0);
        // SAFETY: the pop-up reports its choice to the target the page wired.
        unsafe { picker.sendAction_to(picker.action(), picker.target().as_deref()) };
        settle(&window);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let edit = localizer.text("ui-rules-verdict-edit");
        let button = find(&content, &|view| {
            !view.isHiddenOrHasHiddenAncestor()
                && view
                    .downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == edit)
        })
        .expect("a winning rule gives the verdict its Edit button");
        let (_, width) = span(&button, &content);
        assert!(width > 1.0, "the Edit button has no width");
        let chain = find(&content, &|view| {
            !view.isHiddenOrHasHiddenAncestor()
                && view
                    .downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string().contains("Firefox"))
        });
        assert!(chain.is_some(), "the chain names the window it answers");
        let button = button.downcast_ref::<NSButton>().expect("Edit is a button");
        // SAFETY: this test owns the AppKit main thread and the button's page action.
        unsafe { button.performClick(None) };
        settle(&window);
        let sheet = window
            .attachedSheet()
            .expect("Edit opens the winning rule editor");
        sheet.close();
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let language = Language::new("en");
        let adapter = adapter(&language, false);
        let mut problems = Vec::new();
        for locale in tessera_i18n::shipped_locales() {
            language.switch_to(&adapter, locale);
            let window = present(&adapter);
            settle(&window);
            let content = window.contentView().expect("the window has content");
            // A note is a stack that arranges its label (and what it holds): the text it
            // shows is that label.
            let arranged = |view: &NSView| -> Vec<Retained<NSView>> {
                // A stack arranges its parts; a line that wraps is a board that holds them.
                let parts: Vec<Retained<NSView>> =
                    if let Some(stack) = view.downcast_ref::<NSStackView>() {
                        stack.arrangedSubviews().iter().collect()
                    } else if class_of(view) == "TesseraWrapBoard" {
                        view.subviews().iter().collect()
                    } else {
                        Vec::new()
                    };
                parts
                    .into_iter()
                    .filter(|part| !part.isHidden())
                    // A note is a stack that arranges its label (and what it holds): the text
                    // it shows is that label.
                    .map(|part| {
                        part.downcast_ref::<NSStackView>()
                            .and_then(|note| {
                                let shown: Vec<_> = note
                                    .arrangedSubviews()
                                    .iter()
                                    .filter(|view| !view.isHidden())
                                    .collect();
                                match shown.as_slice() {
                                    [label] if label.downcast_ref::<NSTextField>().is_some() => {
                                        Some(label.clone())
                                    }
                                    _ => None,
                                }
                            })
                            .unwrap_or(part)
                    })
                    .collect()
            };
            // The reader picks the second open window in the pop-up of the test, as the page
            // asks, and the verdict answers it.
            let picker = find(&content, &|view| {
                view.downcast_ref::<NSPopUpButton>()
                    .is_some_and(|popup| popup.numberOfItems() == 2 && !popup.isHidden())
            })
            .and_then(|view| view.downcast::<NSPopUpButton>().ok())
            .expect("the test of the rules offers the two open windows");
            picker.selectItemAtIndex(1);
            // SAFETY: the pop-up reports its choice to the target the page wired.
            unsafe { picker.sendAction_to(picker.action(), picker.target().as_deref()) };
            settle(&window);
            // The verdict is the group the tree declares under the pop-up: a line says what
            // happens to the window, in the text the core names for it. The line is a flow of
            // that text and its cause, the lines are one group, and the box holds them.
            let localizer = tessera_i18n::Localizer::with_locale(locale);
            let says = [
                localizer.text("ui-rules-verdict-float"),
                localizer.text("ui-rules-verdict-tile"),
            ];
            let Some(what) = find(&content, &|view| {
                !view.isHiddenOrHasHiddenAncestor()
                    && view
                        .downcast_ref::<NSTextField>()
                        .is_some_and(|field| says.contains(&field.stringValue().to_string()))
            }) else {
                problems.push(format!("{locale}: the Rules page says no verdict"));
                window.close();
                continue;
            };
            // SAFETY: plain getters of views of the window, on the main thread.
            let lines = unsafe {
                what.superview()
                    .and_then(|line| line.superview())
                    .expect("the text is in a line of the lines")
            };
            // SAFETY: a plain getter of a view of the window, on the main thread.
            let verdict = unsafe { lines.superview() }.expect("the lines are in the verdict box");
            let two_texts = |line: &NSView| {
                let parts = arranged(line);
                parts.len() == 2
                    && parts
                        .iter()
                        .all(|part| part.downcast_ref::<NSTextField>().is_some())
            };
            if !arranged(&lines).iter().all(|line| two_texts(line)) {
                problems.push(format!("{locale}: a line of the verdict is not two texts"));
            }
            // SAFETY: a plain getter of a view of the window, on the main thread.
            let column = unsafe { verdict.superview() }.expect("the verdict is in a column");
            let (box_x, box_width) = span(&verdict, &content);
            let (column_x, column_width) = span(&column, &content);
            if box_x < column_x - 0.5 || box_x + box_width > column_x + column_width + 0.5 {
                problems.push(format!(
                    "{locale}: the verdict ({box_x}, {box_width} pt) leaves its column \
                     ({column_x}, {column_width} pt)"
                ));
            }
            for line in arranged(&lines) {
                for text in arranged(&line) {
                    let (text_x, text_width) = span(&text, &content);
                    if text_width < 1.0
                        || text_x < box_x - LABEL_INSET - 0.5
                        || text_x + text_width > box_x + box_width + LABEL_INSET + 0.5
                    {
                        problems.push(format!(
                            "{locale}: a verdict text ({text_x}, {text_width} pt) leaves the \
                             verdict ({box_x}, {box_width} pt)"
                        ));
                    }
                }
            }
            let mut found = Vec::new();
            ambiguous(&verdict, &mut found);
            if !found.is_empty() {
                problems.push(format!("{locale}: ambiguous layout in {found:?}"));
            }
            window.close();
        }
        chain_has_its_edit_button();
        assert!(
            problems.is_empty(),
            "{} verdict box problems:\n{}",
            problems.len(),
            problems.join("\n")
        );
        println!("test rules_verdict_fits ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
