// SPDX-License-Identifier: GPL-3.0-or-later
//! On the tree, the About page is the one the core declares
//! (`tessera_ui::preferences::pages::about`). The identity card names the app, its version and
//! license in one line, and the four facts of the session as rows; the Session card has the
//! button that reads the snapshot again; what the system does not offer is a card of its own;
//! the Help group holds the report to share, the recovery actions side by side, the switch of
//! the advanced log and the license. A press of Relaunch and of Quit reaches the session as the
//! change that names it.
//!
//! `harness = false`: the views only exist on the process main thread, which libtest never
//! gives a test. The window is made transparent and click-through before the run loop can
//! draw it, and closed at the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::cell::RefCell;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSImageView,
        NSSwitch, NSTextField, NSView, NSWindow,
    };

    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::about;
    use tessera_ui::preferences::{AboutState, OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The accessibility labels of fact labels and chips under `view`, in view order.
    fn chips(view: &NSView, found: &mut Vec<String>) {
        if view.class().name().to_str() == Ok("TesseraChipButton")
            || view.downcast_ref::<NSTextField>().is_some()
        {
            found.extend(view.accessibilityLabel().map(|label| label.to_string()));
        }
        for child in view.subviews().iter() {
            chips(&child, found);
        }
    }

    /// The first text under `node`, parents before children.
    fn first_text(node: &TreeNode) -> Option<&TextRef> {
        node.text
            .as_ref()
            .or_else(|| node.children.iter().find_map(first_text))
    }

    /// Whether a stack that holds `view`, at most three levels up, also holds an image that is
    /// shown.
    fn led_by_glyph(view: &NSView) -> bool {
        // SAFETY: plain getters of views of the window, on the main thread.
        let mut above = unsafe { view.superview() };
        for _ in 0..3 {
            let Some(holder) = above else {
                return false;
            };
            let shown = holder.subviews().iter().any(|child| {
                child
                    .downcast_ref::<NSImageView>()
                    .is_some_and(|image| image.image().is_some() && !image.isHidden())
            });
            if shown {
                return true;
            }
            // SAFETY: as above.
            above = unsafe { holder.superview() };
        }
        false
    }

    fn model() -> PreferencesModel {
        let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
        model.about.ui_provider = "appkit".to_owned();
        model.about.language = "English".to_owned();
        model.about.session = tessera_ui::preferences::SessionKind::MacosAqua { major: 1 };
        model
    }

    /// The preferences window on About, transparent and click-through before the run loop can
    /// draw it.
    fn open(adapter: &AppKitRuntimeAdapter) -> Retained<NSWindow> {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        adapter.set_work_area_width_for_test(Some(
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width(),
        ));
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::About);
        for _ in 0..6 {
            spin();
        }
        crate::common::unfold(&window);
        window
    }

    fn the_about_page_is_the_tree_the_core_declares(
        adapter: &AppKitRuntimeAdapter,
        sent: &Rc<RefCell<Vec<PreferencesChange>>>,
    ) {
        let localizer = Localizer::with_locale("en");
        let window = open(adapter);
        let content = window.contentView().expect("the window has content");
        let text = |text: String| {
            crate::common::find_view(&content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == text)
            })
        };
        let button = |title: String| {
            crate::common::find_view(&content, &|view: &NSView| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == title)
            })
        };

        // The name, and the version with the license in one line.
        assert!(
            text("Tessera".to_owned()).is_some(),
            "the identity card names the app"
        );
        let version = crate::common::find_view(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                let value = field.stringValue().to_string();
                value.starts_with(&localizer.text("ui-label-about-version"))
                    && value.contains(&localizer.text("ui-label-about-license"))
            })
        });
        assert!(version.is_some(), "the version line names the license");

        // The facts of the session are the tags the core declares under the version, in its
        // order; each one is named by the text the node resolves to.
        let state = AboutState::new(model(), Rc::new(Localizer::with_locale("en")));
        let page = about::page(
            &NodeId::root(Surface::Preferences)
                .child("window")
                .child("content"),
            &state,
            &model(),
        );
        let tree = Tree::new(page).expect("the page is a tree");
        let declared: Vec<String> = tree
            .nodes()
            .filter(|node| node.kind == NodeKind::Info && matches!(node.look, Look::Tag(_)))
            .filter_map(|node| {
                // A fact the session did not report is named by what it states.
                node.accessible_name
                    .as_ref()
                    .or(node.text.as_ref())
                    .map(|text| text.resolve(&localizer))
            })
            .collect();
        assert!(
            !declared.is_empty(),
            "the core declares the environment tags"
        );
        let mut shown = Vec::new();
        chips(&content, &mut shown);
        // The window also holds the chips of the other pages; the page's own stand together.
        assert!(
            shown.windows(declared.len()).any(|run| run == declared),
            "the chips are the core's, in its order: {shown:?} vs {declared:?}"
        );

        // Each status card leads with the glyph of its level: an image beside the stack that
        // holds its title, in the room the stack keeps at its start.
        let titles: Vec<String> = tree
            .nodes()
            .filter(|node| {
                node.kind == NodeKind::Card
                    && node.look == Look::StatusBanner
                    && node.symbol.is_some()
            })
            .filter_map(|card| first_text(card).map(|text| text.resolve(&localizer)))
            .collect();
        assert!(!titles.is_empty(), "the core declares status cards");
        for title in titles {
            let label =
                text(title.clone()).unwrap_or_else(|| panic!("no status card titled \"{title}\""));
            assert!(
                led_by_glyph(&label),
                "the status card \"{title}\" draws no glyph of its level"
            );
        }

        // The button that copies the identity of the app and of its environment.
        assert!(
            button(localizer.text("ui-button-about-copy")).is_some(),
            "no Copy button"
        );

        // The Session card has the button that reads the snapshot again.
        assert!(
            button(localizer.text("ui-debug-refresh")).is_some(),
            "no Refresh button"
        );

        // What the system does not offer is a card of its own.
        assert!(
            text(localizer.text("ui-about-hidden-title")).is_some(),
            "no card of what the system does not offer"
        );
        assert!(
            text(localizer.text("ui-about-hidden-none")).is_some(),
            "the card says that nothing is missing"
        );

        // The Help group and the four groups it holds.
        for title in [
            "ui-section-about-help",
            "ui-section-debug-details",
            "ui-section-debug-recovery",
            "ui-section-debug-advanced",
            "ui-label-about-license",
        ] {
            assert!(
                text(localizer.text(title)).is_some(),
                "no group \"{title}\""
            );
        }
        assert!(
            button(localizer.text("ui-button-copy-debug-info")).is_some(),
            "no button that copies the report"
        );
        assert!(
            button(localizer.text("ui-button-about-view-license")).is_some(),
            "no button that opens the license"
        );
        // The switch of the advanced log is drawn as a switch. Its caption is the text of the
        // node, which the AppKit factory does not draw beside a switch (gap: the peers that
        // draw a control with its caption).
        assert!(
            crate::common::find_view(&content, &|view: &NSView| {
                view.downcast_ref::<NSSwitch>().is_some()
            })
            .is_some(),
            "no switch of the advanced log"
        );

        // A session with no warning shows none.
        assert!(
            text(localizer.text("ui-section-debug-problems")).is_none(),
            "the page warns about nothing"
        );

        // The restore button asks, and the three recovery actions share a
        // row, left to right.
        let restore = localizer.text("ui-button-reset-layouts");
        assert!(
            restore.ends_with('…'),
            "the restore button announces its question"
        );
        let reset = button(restore).expect("no restore button");
        let relaunch = button(localizer.text("ui-tray-relaunch")).expect("no Relaunch button");
        let quit = button(localizer.text("ui-tray-quit")).expect("no Quit button");
        // SAFETY: plain getters of views of the window, on the main thread.
        let rows = unsafe { [reset.superview(), relaunch.superview(), quit.superview()] };
        assert!(
            rows.iter()
                .all(|row| row.as_ref().map(Retained::as_ptr)
                    == rows[0].as_ref().map(Retained::as_ptr)),
            "the recovery actions share a row"
        );
        assert!(reset.frame().origin.x < relaunch.frame().origin.x);
        assert!(relaunch.frame().origin.x < quit.frame().origin.x);
        assert!(
            relaunch
                .downcast_ref::<NSButton>()
                .expect("a button")
                .isEnabled(),
            "the relaunch button is enabled"
        );

        // A press reaches the session as the change that names it.
        sent.borrow_mut().clear();
        // SAFETY: a click on a button of the window, on the main thread.
        unsafe {
            relaunch
                .downcast_ref::<NSButton>()
                .expect("a button")
                .performClick(None);
            quit.downcast_ref::<NSButton>()
                .expect("a button")
                .performClick(None);
        }
        for _ in 0..3 {
            spin();
        }
        assert_eq!(
            *sent.borrow(),
            [PreferencesChange::Relaunch, PreferencesChange::Quit],
            "the buttons send their change"
        );
        window.close();
    }

    fn about_copy_uses_the_injected_pasteboard(
        adapter: &AppKitRuntimeAdapter,
        private: &crate::common::TestPasteboard,
    ) {
        let localizer = Localizer::with_locale("en");
        let expected = AboutState::new(model(), Rc::new(Localizer::with_locale("en"))).copy_text();
        let window = open(adapter);
        let content = window.contentView().expect("the window has content");
        let title = localizer.text("ui-button-about-copy");
        let button = crate::common::find_view(&content, &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        })
        .expect("the Copy button exists");
        // SAFETY: the button belongs to the window on the main thread.
        unsafe {
            button
                .downcast_ref::<NSButton>()
                .expect("a button")
                .performClick(None)
        };
        // SAFETY: the type is an AppKit constant.
        let kind = unsafe { objc2_app_kit::NSPasteboardTypeString };
        assert_eq!(
            private
                .pasteboard
                .stringForType(kind)
                .map(|s| s.to_string()),
            Some(expected)
        );
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let sent = Rc::new(RefCell::new(Vec::new()));
        let private = crate::common::TestPasteboard::new();
        let adapter = AppKitRuntimeAdapter::with_pasteboard(private.target.clone());
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new({
                let sent = Rc::clone(&sent);
                move |change: PreferencesChange| {
                    sent.borrow_mut().push(change);
                    Ok(())
                }
            }),
        );
        the_about_page_is_the_tree_the_core_declares(&adapter, &sent);
        println!("test the_about_page_is_the_tree_the_core_declares ... ok");
        about_copy_uses_the_injected_pasteboard(&adapter, &private);
        println!("test about_copy_uses_the_injected_pasteboard ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
