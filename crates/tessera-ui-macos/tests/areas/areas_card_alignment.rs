// SPDX-License-Identifier: GPL-3.0-or-later
//! Every card of the Areas board holds its picture in one band, so the name, the caption and the
//! pop-up of a portrait monitor sit at the same height as those of a landscape one, though one card
//! has the mark "You are here" and the other a name longer than its line, and a caption is one
//! line.
//!
//! The page is a view that only exists on the process main thread, so the test has
//! `harness = false`; it needs a macOS session.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSPopUpButton, NSTextField, NSView,
    };
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost, SESSION_CHANGED_ACTION};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The name of the portrait monitor, longer than its line.
    const LONG: &str = "A portrait monitor with a name longer than the line of its card";

    /// What the page holds that a card is made of, each with its top edge in the page's own
    /// coordinates.
    #[derive(Default)]
    struct Parts {
        names: Vec<f64>,
        captions: Vec<(f64, isize)>,
        popups: Vec<f64>,
    }

    fn collect(page: &NSView) -> Parts {
        let mut parts = Parts::default();
        let mut stack = vec![page.retain()];
        while let Some(view) = stack.pop() {
            if view.class().name().to_bytes() == b"TesseraChipButton" {
                continue;
            }
            let frame = page.convertRect_fromView(view.bounds(), Some(&view));
            let top = if page.isFlipped() {
                frame.origin.y
            } else {
                -(frame.origin.y + frame.size.height)
            };
            if let Some(field) = view.downcast_ref::<NSTextField>() {
                let text = field.stringValue().to_string();
                if text == "Left" || text == LONG {
                    parts.names.push(top);
                } else if text.contains(" × ") && text.contains("window") {
                    parts.captions.push((top, field.maximumNumberOfLines()));
                }
            } else if view.downcast_ref::<NSPopUpButton>().is_some() {
                parts.popups.push(top);
            }
            stack.extend(view.subviews().iter());
        }
        parts
    }

    fn assert_one_height(what: &str, tops: &[f64]) {
        assert_eq!(tops.len(), 2, "one {what} per card: {tops:?}");
        assert!(
            (tops[0] - tops[1]).abs() <= 1.0,
            "the {what} of both cards sit at one height: {tops:?}"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.monitors = vec![(1, "Left".to_owned()), (2, LONG.to_owned())];
        model.monitor_move_targets = model.monitors.clone();
        model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
        model.focused_output = Some(1);
        model
            .general
            .unavailable
            .insert("workspaces.assignments".to_owned(), "monitors".to_owned());
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let snapshot = Rc::new(move || model.clone());
        adapter.configure_preferences(
            snapshot(),
            snapshot,
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Session);
        adapter.activate_action(SESSION_CHANGED_ACTION);
        let page = window.contentView().expect("the window has content");
        page.layoutSubtreeIfNeeded();

        let parts = collect(&page);
        assert_one_height("name", &parts.names);
        let captions: Vec<f64> = parts.captions.iter().map(|(top, _)| *top).collect();
        assert_one_height("caption", &captions);
        assert!(
            parts.captions.iter().all(|(_, lines)| *lines == 1),
            "every caption is one line: {:?}",
            parts.captions
        );
        assert_one_height("pop-up", &parts.popups);
        println!("test areas_card_alignment ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
