// SPDX-License-Identifier: GPL-3.0-or-later
//! The Spacing page: the spacing picture above the groups, the margin-size help and the four sides of the padding.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread, which
//! libtest never gives a test. The window is opened through the application's own preferences
//! action, then made fully transparent and click-through before the run loop can draw it, so
//! it never shows in the logged-in session; it is closed at the end. Needs a macOS session with
//! a window server. Each case builds its own session; a name on the command line runs only the
//! cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::common::settle;

    use crate::new_pages::*;

    use objc2::AnyThread;
    use objc2_app_kit::{
        NSAccessibility, NSBitmapImageRep, NSImageView, NSSwitch, NSTextField, NSView,
    };
    use objc2_foundation::NSString;

    use std::rc::Rc;

    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::previews::SPACING_PREVIEW_MAX_WIDTH;
    use tessera_ui::preferences::pages::settings_state::SettingsState;
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui_macos::profile::AppKitProfile;

    use tessera_ui::PreferencesHost;

    /// The name the core gives the picture of the spacing on the Spacing page of `adapter`'s
    /// model, in its language.
    fn declared_picture_name(adapter: &Session) -> String {
        let localizer = Rc::new(adapter.localizer());
        let model = model(&adapter.state);
        let state = SettingsState::<AppKitProfile>::new(
            NodeId::root(Surface::Preferences)
                .child("window")
                .child("content"),
            SectionId::Spacing,
            Rc::clone(&localizer),
            Box::new(move || {
                let mut ui = UiModel::for_locale(model.locale);
                ui.preferences = model.clone();
                PreferencesDraft::from_model(ui)
            }),
        )
        .expect("the Spacing page builds");
        state
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::Preview)
            .and_then(|node| node.accessible_name.as_ref())
            .expect("the core names the picture")
            .resolve(&localizer)
    }

    /// The picture of the spacing is one screen above the groups of the
    /// Spacing page, not under the "Between windows" title, and at most 420 points wide.
    fn the_picture_stands_above_the_groups(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Spacing);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let name = declared_picture_name(adapter);
        let mut pictures = Vec::new();
        find_all(
            &content,
            &|view: &NSView| text_of(view.accessibilityLabel()) == name,
            &mut pictures,
        );
        assert_eq!(pictures.len(), 1, "the page draws the picture once");
        let title = localizer.text("ui-section-spacing-between-windows");
        let heading = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == title)
        })
        .expect("the page has the Between windows group title");
        let in_window = |view: &NSView| view.convertRect_toView(view.bounds(), None);
        let (picture, heading) = (in_window(&pictures[0]), in_window(&heading));
        // The window's own coordinates grow upward: above means a larger y.
        assert!(
            picture.origin.y >= heading.origin.y + heading.size.height,
            "the picture {picture:?} stands above the title {heading:?}"
        );
        assert!(
            picture.size.width <= f64::from(SPACING_PREVIEW_MAX_WIDTH),
            "the screen is at most {} wide",
            SPACING_PREVIEW_MAX_WIDTH
        );
        window.close();
    }

    /// While the margins are off, the margin size says what it keeps,
    /// in points, and "Remove margins with a single window" is off with it; turning the margins
    /// on takes the line away and enables the switch, in the window that is open.
    fn the_margin_size_help_follows_the_margins_switch(adapter: &Session) {
        adapter.switch_to("en");
        // The app fills the terms from the session; the page words the margin size by them.
        let terms = tessera_ui::preferences::SessionTerms {
            length_unit: tessera_ui::preferences::LengthUnit::Points,
            status_icon: tessera_ui::preferences::StatusIconPlace::MenuBar,
            system_notices: tessera_ui::preferences::SystemNotices::NotificationCenter,
            reserved_area: tessera_ui::preferences::ReservedArea::MenuBarAndDock,
            modifier_names: tessera_ui::preferences::ModifierNames::Glyphs,
        };
        let with_terms = move |state: &State| {
            let mut model = model(state);
            model.general.terms = terms;
            model
        };
        let state = std::rc::Rc::clone(&adapter.state);
        adapter.configure_preferences(
            with_terms(&state),
            std::rc::Rc::new(move || with_terms(&state)),
            std::rc::Rc::new(|| tessera_ui::preferences::OpenWindows::Unsupported),
            None,
            std::rc::Rc::new(|_: tessera_ui::preferences::PreferencesChange| Ok(())),
        );
        let window = present(adapter, SectionId::Spacing);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let kept = tessera_ui::preferences::edit::margin_stored_text(
            &localizer,
            model(&adapter.state).general.window_margin_size,
            terms,
        );
        assert!(
            kept.contains(" pt.") && !kept.contains("px"),
            "the unit is the platform's: {kept}"
        );
        let switch_named = |id: &str| {
            let name = localizer.text(id);
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSSwitch>().is_some()
                    && text_of(view.accessibilityLabel()) == name
            })
            .unwrap_or_else(|| panic!("the Spacing page has no \"{name}\" switch"))
        };
        let margins = switch_named("ui-label-window-margins");
        let margins = margins.downcast_ref::<NSSwitch>().expect("a switch");
        let smart = switch_named("ui-label-smart-window-margins");
        let smart = smart.downcast_ref::<NSSwitch>().expect("a switch");
        for _ in 0..3 {
            let on = margins.state() == 1;
            assert_eq!(
                (shows_text(&content, &kept), smart.isEnabled()),
                (!on, on),
                "margins on: {on}"
            );
            margins.setState(1 - margins.state());
            let action = margins.action().expect("the switch has an action");
            // SAFETY: the action and target are the ones the page wired to its switch.
            assert!(unsafe { margins.sendAction_to(Some(action), margins.target().as_deref()) });
            settle(&window);
        }
        assert!(
            window.contentView().is_some_and(|now| *now == *content),
            "the edit did not rebuild the window"
        );
        window.close();
    }

    /// "Adjust each side" is a switch in the card of the screen edges; on, the
    /// one distance gives way to four fields in a row, each saving its side; off, the one
    /// distance shows the top again and the four sides take it.
    fn adjust_each_side_swaps_the_distance_for_four_fields(adapter: &Session) {
        use tessera_ui::preferences::Margins;

        adapter.switch_to("en");
        let equal = |distance| Margins {
            top: distance,
            right: distance,
            bottom: distance,
            left: distance,
        };
        adapter.state.padding.set(Some(equal(4)));
        let window = present(adapter, SectionId::Spacing);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let fields = || {
            let mut found = Vec::new();
            let editable = |view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.isEditable())
            };
            find_all(&content, &editable, &mut found);
            found
        };
        let field_named = |id: &str| {
            let name = localizer.text(id);
            fields()
                .into_iter()
                .find(|field| text_of(field.accessibilityLabel()).starts_with(&name))
        };
        let flip = |switch: &NSSwitch| {
            switch.setState(1 - switch.state());
            let action = switch.action().expect("the switch has an action");
            // SAFETY: the action and target are the ones the page wired to its switch.
            assert!(unsafe { switch.sendAction_to(Some(action), switch.target().as_deref()) });
            settle(&window);
        };
        let commit = |field: &NSView, text: &str| {
            let field = field.downcast_ref::<NSTextField>().expect("a text box");
            field.setStringValue(&objc2_foundation::NSString::from_str(text));
            let action = field.action().expect("the box has an action");
            // SAFETY: the action and target are the ones the page wired to its box; AppKit
            // sends the action on Return or focus loss.
            assert!(unsafe { field.sendAction_to(Some(action), field.target().as_deref()) });
            settle(&window);
        };
        let name = localizer.text("ui-label-padding-sides");
        let switch = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSSwitch>().is_some() && text_of(view.accessibilityLabel()) == name
        })
        .expect("the Spacing page has the switch 'Adjust each side'");
        let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
        assert_eq!(switch.state(), 0, "equal sides start off");
        let before = fields().len();
        assert!(field_named("ui-label-padding").is_some_and(|field| {
            field
                .downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == "4")
        }));
        assert!(field_named("ui-label-padding-top").is_none());

        flip(switch);
        assert_eq!(
            fields().len(),
            before + 3,
            "four sides replace the one distance"
        );
        let top = field_named("ui-label-padding-top").expect("the top side has a box");
        commit(&top, "9");
        assert_eq!(
            adapter.state.padding.get(),
            Some(Margins { top: 9, ..equal(4) }),
            "a side saves with the other three"
        );

        flip(switch);
        assert_eq!(fields().len(), before, "the one distance is back");
        assert_eq!(
            adapter.state.padding.get(),
            Some(equal(9)),
            "the sides take the top distance"
        );
        let distance = field_named("ui-label-padding").expect("the distance box is shown");
        let distance = distance.downcast_ref::<NSTextField>().expect("a text box");
        assert_eq!(distance.stringValue().to_string(), "9");
        window.close();
    }

    /// The Spacing page realized from its tree: "Adjust each side" is a switch of the
    /// distance row; on, the one distance gives way to four fields and a side saves with the
    /// other three; the fields are the peers of the tree nodes, not hand-built rows.
    fn the_appearance_page_realized_from_the_tree_swaps_the_distance_for_four_sides(
        adapter: &Session,
    ) {
        use std::rc::Rc;

        use tessera_ui::preferences::Margins;

        adapter.switch_to("en");
        let equal = |distance| Margins {
            top: distance,
            right: distance,
            bottom: distance,
            left: distance,
        };
        let state = Rc::clone(&adapter.state);
        state.padding.set(Some(equal(4)));
        let window = present(adapter, SectionId::Spacing);
        settle(&window);
        let page = window.contentView().expect("the window has content");
        let preview = || {
            let preview_name = declared_picture_name(adapter);
            let view = find(&page, &|view| {
                view.downcast_ref::<NSImageView>().is_some()
                    && text_of(view.accessibilityLabel()) == preview_name
            })
            .and_then(|view| view.downcast::<NSImageView>().ok())
            .expect("the realized page has a preview");
            crate::common::wait_until("the realized preview was not painted", || {
                crate::common::painted(&view)
            });
            let image = view.image().expect("the realized preview has an image");
            // SAFETY: null leaves the image's natural size and supplies no external context.
            let pixels = unsafe {
                image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None)
            }
            .expect("the preview draws at its natural size");
            NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &pixels)
                .TIFFRepresentation()
                .expect("the drawn preview has image data")
        };
        let localizer = adapter.localizer();
        let fields = || {
            let mut found = Vec::new();
            let editable = |view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.isEditable())
            };
            find_all(&page, &editable, &mut found);
            found
        };
        let field_named = |id: &str| {
            let name = localizer.text(id);
            fields()
                .into_iter()
                .find(|field| text_of(field.accessibilityLabel()).starts_with(&name))
        };
        // The sides switch is named by the node's text: "Adjust each side".
        let sides = localizer.text("ui-label-padding-sides");
        let switch = find(&page, &|view: &NSView| {
            view.downcast_ref::<NSSwitch>().is_some() && text_of(view.accessibilityLabel()) == sides
        })
        .expect("the Spacing page has the switch 'Adjust each side'");
        let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
        assert_eq!(switch.state(), 0, "equal sides start off");
        let before = fields().len();
        assert!(field_named("ui-label-padding-top").is_none());
        switch.setState(1);
        let action = switch.action().expect("the switch has an action");
        // SAFETY: the action and target are the ones the page wired to its switch.
        assert!(unsafe { switch.sendAction_to(Some(action), switch.target().as_deref()) });
        assert_eq!(
            fields().len(),
            before + 3,
            "four sides replace the one distance"
        );
        let top = field_named("ui-label-padding-top").expect("the top side has a box");
        let before = preview();
        let top = top.downcast_ref::<NSTextField>().expect("a text box");
        top.setStringValue(&NSString::from_str("9"));
        let action = top.action().expect("the box has an action");
        // SAFETY: the action and target are the ones the page wired to its box.
        assert!(unsafe { top.sendAction_to(Some(action), top.target().as_deref()) });
        assert_eq!(
            state.padding.get(),
            Some(Margins { top: 9, ..equal(4) }),
            "a side saves with the other three"
        );
        crate::common::wait_until(
            "editing the top padding redraws the preview of the same Spacing page",
            || !before.isEqualToData(&preview()),
        );
        window.close();
    }

    pub fn main() {
        let cases: [Case; 4] = [
            (
                "the_picture_stands_above_the_groups",
                the_picture_stands_above_the_groups,
            ),
            (
                "the_margin_size_help_follows_the_margins_switch",
                the_margin_size_help_follows_the_margins_switch,
            ),
            (
                "the_appearance_page_realized_from_the_tree_swaps_the_distance_for_four_sides",
                the_appearance_page_realized_from_the_tree_swaps_the_distance_for_four_sides,
            ),
            (
                "adjust_each_side_swaps_the_distance_for_four_fields",
                adjust_each_side_swaps_the_distance_for_four_fields,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
