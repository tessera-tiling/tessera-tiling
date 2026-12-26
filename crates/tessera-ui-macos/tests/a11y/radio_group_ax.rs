// SPDX-License-Identifier: GPL-3.0-or-later
//! The radios of the Rules mode are one radio group in the accessibility tree the system
//! reads: each radio's parent is the labelled group and the
//! group's children are its radios.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session
//! with a window server; the window is transparent and click-through.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSAccessibilityRadioGroupRole, NSApplication,
        NSApplicationActivationPolicy, NSButton, NSCell, NSPopUpButton, NSStackView, NSTextField,
        NSView, NSWindow,
    };

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::pages::rows::{popup_help_id, popup_id, rows};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::profile::Profile;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::view_model::{ControlKind, PreferencesDraft};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, UnsupportedOpener};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_macos::profile::AppKitProfile;

    /// The preferences window on `section`, transparent and click-through before the run loop
    /// can draw it.
    fn open(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
        let app = NSApplication::sharedApplication(
            MainThreadMarker::new().expect("the test owns the main thread"),
        );
        adapter.activate_action(&preferences_page_action(section));
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        // Before the run loop turns, so the window is never drawn on the screen.
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        for _ in 0..6 {
            spin();
        }
        window
    }

    fn buttons(view: &NSView, found: &mut Vec<Retained<NSButton>>) {
        if view.isHidden() {
            return;
        }
        if let Some(button) = view.downcast_ref::<NSButton>() {
            found.push(button.retain());
        }
        for child in view.subviews() {
            buttons(&child, found);
        }
    }

    /// The radio titled `title` as the system reads it: its parent is a labelled radio group
    /// whose children are the radios.
    fn assert_grouped(content: &NSView, caption: &str, radio_titles: &[String]) {
        let mut found = Vec::new();
        buttons(content, &mut found);
        let mut group_ptr = None;
        for title in radio_titles {
            let radio = found
                .iter()
                .find(|button| button.title().to_string() == *title)
                .unwrap_or_else(|| panic!("a radio titled {title:?}"));
            let parent = radio
                .accessibilityParent()
                .unwrap_or_else(|| panic!("radio {title:?} has an accessibility parent"));
            let parent = parent
                .downcast_ref::<NSView>()
                .unwrap_or_else(|| panic!("the parent of {title:?} is a view"));
            assert_eq!(
                parent.accessibilityRole().as_deref(),
                // SAFETY: an immutable AppKit string constant.
                Some(unsafe { NSAccessibilityRadioGroupRole }),
                "radio {title:?} sits under a radio group, not loose",
            );
            assert_eq!(
                parent
                    .accessibilityLabel()
                    .map(|label| label.to_string())
                    .as_deref(),
                Some(caption),
                "the group is named by its caption",
            );
            let ptr = std::ptr::from_ref(parent);
            assert_eq!(
                *group_ptr.get_or_insert(ptr),
                ptr,
                "one group holds the radios"
            );
            let children = parent
                .accessibilityChildren()
                .expect("the group lists its children");
            // AppKit lists a control's cell as the accessible child of its container.
            let listed = children.iter().any(|child: Retained<AnyObject>| {
                child.downcast_ref::<NSCell>().is_some_and(|cell| {
                    // SAFETY: the cell's control, read on the main thread.
                    unsafe { cell.controlView() }.is_some_and(|control| {
                        std::ptr::eq(
                            Retained::as_ptr(&control),
                            std::ptr::from_ref::<NSView>(radio),
                        )
                    })
                })
            });
            assert!(listed, "the group's children include radio {title:?}");
        }
    }

    fn radios_are_grouped(adapter: &AppKitRuntimeAdapter, localizer: &Localizer) {
        let window = open(adapter, SectionId::Rules);
        let titles: Vec<String> = [
            "ui-rules-mode-tile-unlisted",
            "ui-rules-mode-float-unlisted",
        ]
        .iter()
        .map(|id| localizer.text(id))
        .collect();
        assert_grouped(
            &window.contentView().expect("the window has content"),
            &localizer.text("ui-label-floating-is-blacklist"),
            &titles,
        );
        window.close();
    }

    /// The generic rows of every titled page, realized by the AppKit factory: one peer per
    /// node, a radio of the rows is the radio button the system reads, a choice is a pop-up.
    fn the_rows_realize_their_single_choices_by_the_profile(mtm: MainThreadMarker) {
        let localizer = Localizer::with_locale("en");
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let (mut radios, mut popups) = (0, 0);
        for page in PreferencesDraft::for_locale("en").pages(&localizer) {
            let Ok(nodes) = rows::<AppKitProfile>(&content, &page) else {
                continue;
            };
            let page_node = TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes);
            let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(page_node);
            let tree = Tree::new(root).expect("the ids are unique and nested");
            let mut realizer = Realizer::new(AppKitFactory::new(
                mtm,
                Arc::new(UnsupportedOpener),
                Rc::new(|_| {}),
            ));
            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("containers need no frame");
            let peers = realizer.factory().peers();
            assert_eq!(
                peers.len(),
                tree.realized_nodes(false).count(),
                "{:?}",
                page.section
            );
            for record in peers {
                let object = record.object.as_ref().expect("a native control");
                match record.kind {
                    NodeKind::Radio => {
                        assert_eq!(record.ax_role.as_deref(), Some("AXRadioButton"));
                        assert!(object.downcast_ref::<NSButton>().is_some(), "{}", record.id);
                        radios += 1;
                    }
                    NodeKind::Choice => {
                        assert_eq!(record.ax_role.as_deref(), Some("AXPopUpButton"));
                        assert!(
                            object.downcast_ref::<NSPopUpButton>().is_some(),
                            "{}",
                            record.id
                        );
                        popups += 1;
                    }
                    _ => {}
                }
            }
        }
        assert!(radios > 0, "the rows have radios");
        println!("rows realized: {radios} radios, {popups} pop-ups");
    }

    /// A pop-up choice whose options explain themselves has a native label under
    /// the native pop-up, in the same column, that reads the help of the option the control
    /// shows; a new selection changes that one label in place and makes no peer.
    fn a_popup_choice_shows_the_help_of_its_selection_under_it(mtm: MainThreadMarker) {
        let localizer = Localizer::with_locale("en");
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        // A control whose options carry two different help lines, listed past the threshold so
        // the profile makes it a pop-up.
        let (mut page, at) = PreferencesDraft::for_locale("en")
            .pages(&localizer)
            .into_iter()
            .find_map(|page| {
                let at = page.controls.iter().position(|control| {
                    let helps: Vec<_> = control.options.iter().map(|o| o.description_id).collect();
                    matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
                        && helps.iter().any(|help| help.is_some() && *help != helps[0])
                })?;
                Some((page, at))
            })
            .expect("a choice has two options with their own help");
        let options = &mut page.controls[at].options;
        let first = options[0].clone();
        let second = options
            .iter()
            .find(|option| option.description_id != first.description_id)
            .cloned()
            .expect("a second help");
        while options.len() <= AppKitProfile::FEW_OPTIONS {
            options.push(first.clone());
        }
        let control = page.controls[at].clone();
        let helped = |option: &tessera_ui::view_model::ControlOption| {
            option
                .description_text()
                .expect("an explained option")
                .resolve(&localizer)
        };

        let tree = |value: &str| {
            let mut shown = page.clone();
            shown.controls[at].value = value.to_owned();
            let nodes = rows::<AppKitProfile>(&content, &shown).expect("the page has rows");
            let page_node = TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes);
            Tree::new(TreeNode::new(window.clone(), NodeKind::Window).with_child(page_node))
                .expect("the ids are unique and nested")
        };
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        let realize = |realizer: &mut Realizer<AppKitFactory>, value: &str| {
            realizer
                .realize(
                    &tree(value),
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("containers need no frame");
        };
        realize(&mut realizer, &first.label);
        let made = realizer.factory().peers();
        let object = |id: NodeId| {
            made.iter()
                .find(|record| record.id == id)
                .and_then(|record| record.object.clone())
                .unwrap_or_else(|| panic!("{id} has a native object"))
        };
        let popup = object(popup_id(&content, &control));
        let help = object(popup_help_id(&content, &control));
        let popup = popup.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        let help = help.downcast_ref::<NSTextField>().expect("a native label");

        // SAFETY: reading the superview of a view is always valid on the main thread.
        let (above_popup, above_help) = unsafe { (popup.superview(), help.superview()) };
        let column = above_popup.expect("the pop-up is in its column");
        // A note is a stack that arranges its label: the stack is the item of the column.
        let note = above_help.expect("the help line is in its note");
        // SAFETY: as above.
        let above_note = unsafe { note.superview() };
        assert!(
            above_note.is_some_and(|above| above == column),
            "the help line is in the column of the pop-up"
        );
        let column = column
            .downcast_ref::<NSStackView>()
            .expect("the column is a stack")
            .arrangedSubviews();
        let at_of = |view: &NSView| column.iter().position(|item| &*item == view);
        assert!(
            at_of(popup).is_some_and(|popup| at_of(&note) == Some(popup + 1)),
            "the help line is the view right under the pop-up"
        );
        assert_eq!(help.stringValue().to_string(), helped(&first));

        realize(&mut realizer, &second.label);
        assert_eq!(realizer.factory().peers().len(), made.len(), "no peer made");
        assert_eq!(
            help.stringValue().to_string(),
            helped(&second),
            "the same label follows the selection"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let model = || {
            let mut model = PreferencesModel::new(&Localizer::with_locale("pt-BR"));
            // Licensed, so every page is offered and unlocked.
            model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                .into_iter()
                .collect();
            model
        };
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        radios_are_grouped(&adapter, &Localizer::with_locale("pt-BR"));
        println!("test radios_are_grouped ... ok");
        the_rows_realize_their_single_choices_by_the_profile(mtm);
        println!("test the_rows_realize_their_single_choices_by_the_profile ... ok");
        a_popup_choice_shows_the_help_of_its_selection_under_it(mtm);
        println!("test a_popup_choice_shows_the_help_of_its_selection_under_it ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
