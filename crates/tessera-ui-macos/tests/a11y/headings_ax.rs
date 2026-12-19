// SPDX-License-Identifier: GPL-3.0-or-later
//! The headings of the Preferences window are accessibility headings, with the levels the GTK
//! window gives them: the page title 1 and a group title 2. The shortcut-conflict count is the
//! title of a row in the card of the Warnings group, not a heading. VoiceOver lists the headings
//! in its Headings rotor (WCAG 1.3.1, 2.4.6).
//!
//! `harness = false`: the views only exist on the process main thread, which libtest never
//! gives a test. The window is opened on About through the application's own action, made
//! transparent and click-through before the run loop can draw it, and closed at the end.
//! Needs a macOS session with a window server.
//!
//! Read in process: the role through the `accessibilityRole` getter (the attribute API still
//! answers `AXStaticText` in process) and the level from the label's cell, the element that
//! answers `AXHeadingLevel`. What VoiceOver speaks needs a Mac with VoiceOver on.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, Message, msg_send};
    use objc2_app_kit::{
        NSAccessibility, NSAccessibilityHeadingLevelAttribute, NSAccessibilityHeadingRole,
        NSAccessibilityRadioGroupRole, NSApplication, NSApplicationActivationPolicy, NSButton,
        NSFont, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::NSNumber;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::sections::section_header_title;
    use tessera_ui::preferences::{
        DiagnosticsState, OpenWindows, PreferencesChange, PreferencesModel, ShortcutCollisionRow,
    };
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::layout::Weight;
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, ShortcutAction};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::{AppKitTable, font_weight_scale};

    fn heading_indent() -> f64 {
        f64::from(AppKitTable.spacing(Spacing::HeadingIndent))
    }

    /// One shortcut conflict, so About draws the conflict count.
    fn model() -> PreferencesModel {
        let mut model = crate::common::mac_model(&Localizer::with_locale("pt-BR"));
        model.shortcuts.collisions = vec![ShortcutCollisionRow {
            command: ShortcutAction::ALL[0].action_id().into(),
            accelerator: "<Alt>space".into(),
            owner: "Spotlight".into(),
        }];
        model
    }

    /// The level the label's cell reports, `None` when it reports none.
    fn level(field: &NSTextField) -> Option<isize> {
        let cell = field.cell()?;
        // SAFETY: every AppKit cell answers `accessibilityAttributeValue:` on the main thread.
        let value: Option<Retained<AnyObject>> = unsafe {
            msg_send![&*cell, accessibilityAttributeValue: NSAccessibilityHeadingLevelAttribute]
        };
        value?.downcast::<NSNumber>().ok().map(|n| n.integerValue())
    }

    /// Every heading under `view`, as `(level, text)`.
    fn headings(view: &NSView, found: &mut Vec<(Option<isize>, String)>) {
        if let Some(field) = view.downcast_ref::<NSTextField>()
            // SAFETY: an immutable AppKit string constant.
            && field.accessibilityRole().as_deref() == Some(unsafe { NSAccessibilityHeadingRole })
        {
            found.push((level(field), field.stringValue().to_string()));
        }
        for child in view.subviews() {
            headings(&child, found);
        }
    }

    /// A level-2 heading on screen, with what `.group > h3` fixes: the system
    /// font at 13 pt semibold, and where its text starts relative to the card beside it (same
    /// parent).
    #[derive(Debug)]
    struct GroupTitle {
        text: String,
        font_ok: bool,
        indent: Option<f64>,
        card: Option<Retained<NSView>>,
    }

    fn group_titles(view: &NSView, out: &mut Vec<GroupTitle>) {
        // The window holds every page: only the one on screen counts.
        if view.isHidden() {
            return;
        }
        if let Some(field) = view.downcast_ref::<NSTextField>()
            // SAFETY: an immutable AppKit string constant.
            && field.accessibilityRole().as_deref() == Some(unsafe { NSAccessibilityHeadingRole })
            && level(field) == Some(2)
        {
            let semibold = NSFont::systemFontOfSize_weight(
                tessera_ui_tables::macos::font_size(tessera_ui::toolkit::names::Text::Heading),
                font_weight_scale(u32::from(Weight::Semibold.css())),
            );
            // The card stands beside the title, or beside the row that holds it.
            // SAFETY: a plain getter of a view of the window, on the main thread.
            let mut parent = unsafe { field.superview() };
            let mut card = None;
            while card.is_none() {
                let Some(p) = parent else { break };
                card = p.subviews().into_iter().find(|v| {
                    v.class().name().to_string_lossy() == "TesseraPrefsCardView" && !v.isHidden()
                });
                // SAFETY: as above.
                parent = unsafe { p.superview() };
            }
            let x_in_window = |v: &NSView| v.convertRect_toView(v.bounds(), None).origin.x;
            out.push(GroupTitle {
                text: field.stringValue().to_string(),
                font_ok: field.font().as_deref() == Some(&*semibold),
                // The label draws its text 2 pt inside its frame. Flush cards have no margin.
                indent: card
                    .as_ref()
                    .map(|card| x_in_window(field) + AppKitTable.label_inset() - x_in_window(card)),
                card,
            });
        }
        for child in view.subviews() {
            group_titles(&child, out);
        }
    }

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

    /// The group titles of a page the shared page builder places stand 2 pt in
    /// from their card, in the 13 pt semibold system font.
    fn group_titles_are_13_pt_semibold_and_indented(adapter: &AppKitRuntimeAdapter) {
        let window = open(adapter, SectionId::Spacing);
        let mut titles = Vec::new();
        group_titles(
            &window.contentView().expect("the window has content"),
            &mut titles,
        );
        window.close();
        assert!(!titles.is_empty(), "Appearance has no group title");
        for title in &titles {
            assert!(title.font_ok, "not 13 pt semibold: {title:?}");
        }
        let indented: Vec<_> = titles.iter().filter(|t| t.indent.is_some()).collect();
        assert!(
            !indented.is_empty(),
            "no group title has a card: {titles:?}"
        );
        for title in indented {
            assert_eq!(title.indent, Some(heading_indent()), "{title:?}");
        }
    }

    fn about_headings_have_gtk_levels(adapter: &AppKitRuntimeAdapter, localizer: &Localizer) {
        let window = open(adapter, SectionId::About);
        let mut found = Vec::new();
        headings(
            &window.contentView().expect("the window has content"),
            &mut found,
        );
        let mut titles = Vec::new();
        group_titles(
            &window.contentView().expect("the window has content"),
            &mut titles,
        );
        let conflicts = DiagnosticsState::new(model(), Rc::new(Localizer::with_locale("pt-BR")))
            .conflicts_title()
            .expect("one conflict is counted");
        let problems = localizer.text("ui-section-debug-problems");
        let in_warnings_card = titles
            .iter()
            .find(|t| t.text == problems)
            .and_then(|t| t.card.as_ref())
            .is_some_and(|card| has_caption(card, &conflicts));
        window.close();
        // The Help group title is the same 13 pt semibold as the other pages'.
        let text = localizer.text("ui-section-about-help");
        let title = titles.iter().find(|t| t.text == text);
        assert!(
            title.is_some_and(|t| t.font_ok),
            "{text:?} is not a 13 pt semibold group title: {titles:?}"
        );
        assert_eq!(
            title.and_then(|t| t.indent),
            Some(heading_indent()),
            "{text:?}"
        );

        for expected in [
            (Some(1), section_header_title(SectionId::About, localizer)),
            (Some(2), problems),
            (Some(2), localizer.text("ui-section-about-help")),
        ] {
            assert!(
                found.contains(&expected),
                "{expected:?} is not a heading of About: {found:?}"
            );
        }
        assert!(
            found.iter().all(|(level, _)| matches!(level, Some(1..=3))),
            "a heading without a level 1-3: {found:?}"
        );
        assert!(
            found.iter().all(|(_, text)| *text != conflicts),
            "{conflicts:?} is a heading of About: {found:?}"
        );
        assert!(
            in_warnings_card,
            "{conflicts:?} is not a row of the Warnings card: {titles:?}"
        );
    }

    /// The level-1 headings on screen under `view`, as text; a hidden view hides its subtree.
    fn shown_page_titles(view: &NSView, found: &mut Vec<String>) {
        if view.isHidden() {
            return;
        }
        if let Some(field) = view.downcast_ref::<NSTextField>()
            // SAFETY: an immutable AppKit string constant.
            && field.accessibilityRole().as_deref() == Some(unsafe { NSAccessibilityHeadingRole })
            && level(field) == Some(1)
        {
            found.push(field.stringValue().to_string());
        }
        for child in view.subviews() {
            shown_page_titles(&child, found);
        }
    }

    /// Each page names itself once: the window title shows the name and one level-1 heading
    /// carries it for VoiceOver, as the prototype's hidden `.page-head h2` on macOS. The tree's
    /// page title is not drawn again above the first group (Appearance starts with its own
    /// group title).
    fn every_page_has_one_page_title(adapter: &AppKitRuntimeAdapter, localizer: &Localizer) {
        let model = model();
        for &section in SectionId::all().iter().filter(|s| s.offered(&model)) {
            let window = open(adapter, section);
            let mut found = Vec::new();
            shown_page_titles(
                &window.contentView().expect("the window has content"),
                &mut found,
            );
            window.close();
            assert_eq!(
                found,
                [section_header_title(section, localizer)],
                "{section:?} does not name itself once"
            );
        }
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

    fn has_caption(view: &NSView, caption: &str) -> bool {
        !view.isHidden()
            && (view
                .downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == caption)
                || view
                    .subviews()
                    .iter()
                    .any(|child| has_caption(&child, caption)))
    }

    fn assert_radio_group(
        content: &NSView,
        caption_id: &str,
        radio_ids: &[&str],
        localizer: &Localizer,
    ) {
        let mut found = Vec::new();
        buttons(content, &mut found);
        let caption = localizer.text(caption_id);
        assert!(!caption.is_empty(), "the group caption is not empty");
        assert!(
            has_caption(content, &caption),
            "the group caption is visible: {caption:?}"
        );
        for id in radio_ids {
            let title = localizer.text(id);
            let matches: Vec<_> = found
                .iter()
                .filter(|button| button.title().to_string() == title)
                .collect();
            assert_eq!(matches.len(), 1, "one radio for {title:?}");
            // The radio group is the accessibility parent the system reads for the radio: the
            // radios of a question can sit in stacks of their own under it.
            let group = matches[0]
                .accessibilityParent()
                .expect("a radio has an accessibility parent");
            let group = group.downcast_ref::<NSView>().unwrap_or_else(|| {
                panic!(
                    "the parent of radio {title:?} is a view, not a {:?}",
                    group.class().name()
                )
            });
            assert_eq!(
                group.accessibilityRole().as_deref(),
                // SAFETY: an immutable AppKit string constant.
                Some(unsafe { NSAccessibilityRadioGroupRole }),
                "radio {title:?} has a radio group parent",
            );
            assert!(group.isAccessibilityElement(), "the radio group is exposed");
            assert_eq!(
                group.accessibilityLabel().map(|label| label.to_string()),
                Some(caption.clone()),
                "the radio group is named by its visible caption",
            );
        }
    }

    fn radios_have_labelled_groups(adapter: &AppKitRuntimeAdapter, localizer: &Localizer) {
        let window = open(adapter, SectionId::Rules);
        assert_radio_group(
            &window.contentView().expect("the window has content"),
            "ui-label-floating-is-blacklist",
            &[
                "ui-rules-mode-tile-unlisted",
                "ui-rules-mode-float-unlisted",
            ],
            localizer,
        );
        window.close();

        let window = open(adapter, SectionId::Rules);
        let mut found = Vec::new();
        buttons(
            &window.contentView().expect("the window has content"),
            &mut found,
        );
        let new_rule = found
            .iter()
            .find(|button| button.title().to_string() == localizer.text("ui-rules-new"))
            .expect("Rules offers New rule");
        // SAFETY: the page's own button and action, on the main thread.
        unsafe { new_rule.performClick(None) };
        let sheet = window
            .attachedSheet()
            .expect("New rule opens its editor sheet");
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        spin();
        assert_radio_group(
            &sheet.contentView().expect("the editor has content"),
            "ui-rule-editor-match-label",
            &[
                "ui-rule-editor-match-app",
                "ui-rule-editor-match-contains",
                "ui-rule-editor-match-exact",
            ],
            localizer,
        );
        window.endSheet(&sheet);
        sheet.close();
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
        about_headings_have_gtk_levels(&adapter, &Localizer::with_locale("pt-BR"));
        println!("test about_headings_have_gtk_levels ... ok");
        group_titles_are_13_pt_semibold_and_indented(&adapter);
        println!("test group_titles_are_13_pt_semibold_and_indented ... ok");
        radios_have_labelled_groups(&adapter, &Localizer::with_locale("pt-BR"));
        println!("test radios_have_labelled_groups ... ok");
        every_page_has_one_page_title(&adapter, &Localizer::with_locale("pt-BR"));
        println!("test every_page_has_one_page_title ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
