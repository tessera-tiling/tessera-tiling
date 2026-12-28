// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor opened to edit a rule: it hangs from the Preferences window as a sheet even while another window holds the keyboard, is no wider than a narrow window, follows its title and gaps, and is a narrow sheet with its close button.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! They are made transparent and click-through before the run loop can draw them and closed
//! at the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_rule_editor_sheet_support.rs");
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_tables::macos::AppKitTable;
    const GEOMETRY_TOLERANCE: f64 = 0.5;

    /// "Edit" on a rule opens the editor as a sheet of the Preferences window,
    /// not of the key window, and not as a window of its own.
    fn an_edited_rule_hangs_from_the_preferences_window(mtm: MainThreadMarker) {
        let model = || {
            let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
            model.floating.applications = vec![tessera_settings::FloatingBundle {
                bundle_id: "com.example.rule".to_owned(),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }];
            model
        };
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let other = other_key_window(mtm);
        assert!(
            !window.isKeyWindow(),
            "the Preferences window must not be key for this test"
        );
        let edit = localizer.text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let content = window.contentView().expect("the window has content");
        let button = labelled(&content, &edit)
            .unwrap_or_else(|| panic!("the rule row offers no \"{edit}\""));
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin_pooled();
        let title = localizer.text("ui-rules-edit");
        let sheet = shown(mtm)
            .into_iter()
            .find(|shown| shown.title().to_string() == title)
            .unwrap_or_else(|| panic!("the editor \"{title}\" is not on screen"));
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        let parent = sheet.sheetParent();
        assert!(
            parent
                .as_deref()
                .is_some_and(|parent| std::ptr::eq(parent, &*window)),
            "the editor is a sheet of the Preferences window, not of the key window nor a \
             window of its own (sheet parent: {:?})",
            parent.map(|parent| parent.title().to_string())
        );
        let cancel = localizer.text("ui-rule-editor-cancel");
        let content = sheet.contentView().expect("the editor has content");
        let button = titled(&content, &cancel)
            .unwrap_or_else(|| panic!("the editor offers no \"{cancel}\""));
        // SAFETY: a button of the editor, on the main thread; its action is the editor's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin_pooled();
        other.close();
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// On a narrow work area the editor takes the width declared by the core.
    fn the_rules_editor_is_no_wider_than_a_narrow_window(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            rules_model(),
            Rc::new(rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter.set_work_area_width_for_test(Some(430));
        let sheet = open_editor(&adapter, mtm);
        let owner = sheet.sheetParent().expect("the editor hangs from a window");
        let (sheet_width, owner_width) = (
            sheet.contentView().expect("content").frame().size.width,
            owner.frame().size.width,
        );
        let state = tessera_ui::preferences::RulesState::new(
            rules_model(),
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let node = tessera_ui::preferences::pages::rule_editor::dialog(
            &tessera_ui::preferences::pages::dialogs::window_id(),
            &tessera_ui::preferences::rule_form::RuleForm::default(),
            &state,
            &Default::default(),
        );
        let expected = tessera_ui::toolkit::layout::dialog_size_within(
            &node.layout,
            &tessera_ui_tables::macos::AppKitTable,
            Some(tessera_ui::toolkit::layout::Size {
                width: 430,
                height: u32::MAX,
            }),
        );
        assert_eq!(sheet_width, f64::from(expected.width));
        assert!(
            owner_width <= 430.0 + 1.0,
            "the window is {owner_width} pt wide on a 430 pt work area"
        );
        assert!(
            sheet_width <= owner_width + 1.0,
            "the sheet is {sheet_width} pt wide over a window {owner_width} pt wide"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// The editor lays its content out as the core declares it: the groups start where the
    /// title starts, the ways to match flow as a wrapping row, and the application line
    /// sits one gap above the help under it.
    fn the_rules_editor_content_follows_the_title_and_its_gaps(mtm: MainThreadMarker) {
        // The reach box is checked against a white sheet: the host may run in Dark mode.
        let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        // SAFETY: a constant of AppKit, read on the main thread.
        let aqua = unsafe { objc2_app_kit::NSAppearanceNameAqua };
        objc2_app_kit::NSAppearanceCustomization::setAppearance(
            &*app,
            objc2_app_kit::NSAppearance::appearanceNamed(aqua).as_deref(),
        );
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            rules_model(),
            Rc::new(rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let sheet = open_editor(&adapter, mtm);
        let content = sheet.contentView().expect("the editor has content");
        let text = |id: &str| localizer.text(id);
        let title = label_of(&content, &text("ui-rules-edit")).expect("the title is there");
        let when = label_of(&content, &text("ui-rule-editor-when")).expect("the group is there");
        let help = label_of(&content, &text("ui-rule-editor-app-help")).expect("the help is there");
        let entry = find(&content, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field.isEditable() && field.stringValue().to_string() == "com.example.rule"
            })
        })
        .expect("the field of the application is there");
        let radios: Vec<NSRect> = [
            "ui-rule-editor-match-app",
            "ui-rule-editor-match-contains",
            "ui-rule-editor-match-exact",
        ]
        .iter()
        .map(|id| in_window(&titled(&content, &text(id)).expect("a way to match")))
        .collect();
        let (t, w, h, e) = (
            in_window(&title),
            in_window(&when),
            in_window(&help),
            in_window(&entry),
        );
        eprintln!("MEASURE title={t:?} when={w:?} help={h:?} entry={e:?} radios={radios:?}");
        for (name, view) in [
            (
                "title",
                Retained::into_super(Retained::into_super(title.clone())),
            ),
            (
                "when",
                Retained::into_super(Retained::into_super(when.clone())),
            ),
            ("entry", entry.clone()),
            (
                "help",
                Retained::into_super(Retained::into_super(help.clone())),
            ),
        ] {
            let mut chain = Vec::new();
            let mut at = Some(view);
            while let Some(current) = at {
                let insets = current
                    .downcast_ref::<objc2_app_kit::NSStackView>()
                    .map(|stack| stack.edgeInsets().left);
                chain.push(format!(
                    "{}[x={} y={} w={} h={} inset={insets:?}]",
                    current.class().name().to_string_lossy(),
                    current.frame().origin.x,
                    current.frame().origin.y,
                    current.frame().size.width,
                    current.frame().size.height,
                ));
                // SAFETY: a plain getter, on the main thread.
                at = unsafe { current.superview() };
            }
            eprintln!("CHAIN {name}: {}", chain.join(" <- "));
            if name == "entry" {
                // SAFETY: a plain getter, on the main thread.
                let mut level = unsafe { entry.superview() };
                for depth in 0..4 {
                    let Some(current) = level else { break };
                    if let Some(stack) = current.downcast_ref::<objc2_app_kit::NSStackView>() {
                        let parts: Vec<String> = stack
                            .arrangedSubviews()
                            .iter()
                            .map(|part| {
                                format!(
                                    "{}[h={} intrinsic={} hug={} cons={}]",
                                    part.class().name().to_string_lossy(),
                                    part.frame().size.height,
                                    part.intrinsicContentSize().height,
                                    part.contentHuggingPriorityForOrientation(
                                        objc2_app_kit::NSLayoutConstraintOrientation::Vertical
                                    ),
                                    part.constraints().len(),
                                )
                            })
                            .collect();
                        eprintln!(
                            "ARRANGED depth={depth} h={}: {}",
                            stack.frame().size.height,
                            parts.join(" | ")
                        );
                    }
                    // SAFETY: a plain getter, on the main thread.
                    level = unsafe { current.superview() };
                }
            }
        }
        let mut problems = Vec::new();
        // The reached-windows box must be distinct from the sheet behind it.
        let mut boxes = Vec::new();
        collect_boxes(&content, &mut boxes);
        let count = TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_PREVIEW_COUNT)
            .arg("count", TextArg::Count(0))
            .resolve(&localizer);
        let reach = boxes.iter().find(|surface| {
            surface.cornerRadius() > 0.0
                && surface.boxType() == NSBoxType::Custom
                && label_of(surface, &count).is_some()
        });
        match reach {
            None => problems.push("the box of the reached windows is not there".to_owned()),
            Some(surface) => {
                let fill = surface
                    .fillColor()
                    .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
                    .expect("an sRGB fill");
                let background = sheet
                    .backgroundColor()
                    .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
                    .expect("an sRGB sheet");
                for (appearance, behind) in [
                    ("local Aqua", background.redComponent() * 255.0),
                    ("hosted Aqua", 240.74887990951538),
                ] {
                    let shade = behind * (1.0 - fill.alphaComponent())
                        + fill.redComponent() * 255.0 * fill.alphaComponent();
                    if (shade - behind).abs() < 5.0 {
                        problems.push(format!(
                            "in {appearance}, the reach box {shade} is indistinct from sheet {behind}"
                        ));
                    }
                }
            }
        }
        // The editor's group headings start at the edge of the fields under them: the core
        // declares no `title_inset` for them, so the group stands where the title stands.
        if (w.origin.x - t.origin.x).abs() > GEOMETRY_TOLERANCE {
            problems.push(format!(
                "the group starts at {}, the title at {}",
                w.origin.x, t.origin.x
            ));
        }
        // The options are one wrapping row (core: `Horizontal` + `wrap`): each next option
        // follows on the same line, or starts the next line at the edge of the first.
        let flows = radios.windows(2).all(|pair| {
            let same_line = (pair[0].origin.y - pair[1].origin.y).abs() <= 1.0;
            let to_the_right = pair[0].origin.x + pair[0].size.width <= pair[1].origin.x + 0.5;
            let next_line = (pair[1].origin.x - radios[0].origin.x).abs() <= 1.0
                && pair[1].origin.y.abs() != pair[0].origin.y.abs();
            (same_line && to_the_right) || next_line
        });
        if !flows || (radios[0].origin.y - radios[1].origin.y).abs() > 1.0 {
            problems.push(format!(
                "the ways to match do not flow as a row: {radios:?}"
            ));
        }
        // The help is no farther from the field than the label is, within tolerance.
        let label = label_of(&content, &text("ui-label-assignment-id")).expect("the label");
        let above = in_window(&label).origin.y - (e.origin.y + e.size.height);
        let below = e.origin.y - (h.origin.y + h.size.height);
        if below > above.abs() + GEOMETRY_TOLERANCE {
            problems.push(format!(
                "the help is {below} pt under the field, the label {above} pt over it"
            ));
        }
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
        objc2_app_kit::NSAppearanceCustomization::setAppearance(&*app, None);
        assert!(problems.is_empty(), "the editor's layout: {problems:?}");
    }

    /// The editor is a narrow sheet with a close button of its own; its choices of the match
    /// are there from the start, and the field of the application is there.
    fn the_rules_editor_is_a_narrow_sheet_with_its_close_button(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            rules_model(),
            Rc::new(rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let sheet = open_editor(&adapter, mtm);
        let content = sheet.contentView().expect("the editor has content");
        let width = content.frame().size.width;
        let form_width = f64::from(AppKitTable.metric(Measure::FormDialogWidth));
        assert!(
            (width - form_width).abs() < 1.0,
            "the sheet is {width} pt wide, not {form_width}"
        );
        let close = localizer.text("ui-button-close");
        labelled(&content, &close)
            .unwrap_or_else(|| panic!("the editor offers no \"{close}\" button"));
        for id in [
            "ui-rule-editor-match-app",
            "ui-rule-editor-match-contains",
            "ui-rule-editor-match-exact",
        ] {
            let name = localizer.text(id);
            let radio = labelled(&content, &name)
                .unwrap_or_else(|| panic!("the editor offers no \"{name}\""));
            assert!(radio.isEnabled(), "\"{name}\" is there from the start");
        }
        // The tree names the entry of the application "ui-label-assignment-id" and shows the
        // example "ui-rule-editor-app-placeholder" in it (pages/rule_editor.rs: the `app/entry`
        // node).
        let (entry, example) = (
            localizer.text("ui-label-assignment-id"),
            localizer.text("ui-rule-editor-app-placeholder"),
        );
        let field = find(&content, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field.isEditable()
                    && field
                        .placeholderString()
                        .is_some_and(|placeholder| placeholder.to_string() == example)
            })
        })
        .unwrap_or_else(|| panic!("the editor has no field that shows \"{example}\""));
        assert_eq!(
            field.accessibilityLabel().map(|name| name.to_string()),
            Some(entry.clone()),
            "the field of the application is named \"{entry}\""
        );
        let help = localizer.text("ui-rule-editor-app-help");
        find(&content, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == help)
        })
        .unwrap_or_else(|| panic!("the editor has no help \"{help}\""));
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn saved_rule_editor_reopens_with_controls(mtm: MainThreadMarker) {
        let adapter = adapter();
        let localizer = Localizer::with_locale("en");
        let sheet = open_editor(&adapter, mtm);
        let owner = sheet.sheetParent().expect("editor has an owner");
        let save = titled(
            &sheet.contentView().expect("content"),
            &localizer.text("ui-rule-editor-save"),
        )
        .expect("editor offers Save");
        // SAFETY: Save is a button of this sheet, invoked on the main thread.
        autoreleasepool(|_| unsafe { save.performClick(None) });
        spin_pooled();
        assert!(owner.attachedSheet().is_none(), "Save ends the sheet");
        let edit = localizer.text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let button =
            labelled(&owner.contentView().expect("content"), &edit).expect("rule offers Edit");
        // SAFETY: Edit is a button of the owner window, invoked on the main thread.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin_pooled();
        let sheet = owner.attachedSheet().expect("editor reopens");
        crate::common::make_invisible(&sheet);
        let content = sheet.contentView().expect("content");
        content.layoutSubtreeIfNeeded();
        for id in [
            "ui-rule-editor-match-app",
            "ui-rule-editor-match-contains",
            "ui-rule-editor-match-exact",
            "ui-rule-editor-cancel",
            "ui-rule-editor-save",
        ] {
            let name = localizer.text(id);
            let button = labelled(&content, &name)
                .or_else(|| titled(&content, &name))
                .unwrap_or_else(|| panic!("missing {name}"));
            assert!(
                !button.isHiddenOrHasHiddenAncestor()
                    && button.frame().size.width > 0.0
                    && button.frame().size.height > 0.0,
                "{name} is not laid out"
            );
        }
        let key = objc2_foundation::NSString::from_str("\u{1b}");
        let event = objc2_app_kit::NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            objc2_app_kit::NSEventType::KeyDown,
            objc2_core_foundation::CGPoint::ZERO,
            objc2_app_kit::NSEventModifierFlags::empty(),
            0.0,
            sheet.windowNumber(),
            None,
            &key,
            &key,
            false,
            crate::common::ESCAPE_KEY_CODE,
        ).expect("Escape event");
        autoreleasepool(|_| sheet.sendEvent(&event));
        spin_pooled();
        assert!(
            owner.attachedSheet().is_none(),
            "Escape ends the reopened sheet"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }
    fn rule_edit_pencil_uses_approved_size(mtm: MainThreadMarker) {
        let adapter = adapter();
        let window = present(&adapter, mtm, SectionId::Rules);
        let localizer = Localizer::with_locale("en");
        let edit = localizer.text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let button = labelled(&window.contentView().expect("content"), &edit).expect("Edit button");
        let image = button.image().expect("Edit image");
        assert_eq!(
            image.size().width,
            16.0,
            "the pencil has its approved width"
        );
        assert_eq!(
            image.size().height,
            16.0,
            "the pencil has its approved height"
        );
        assert!(image.isTemplate(), "the pencil follows the button ink");
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "rule_edit_pencil_uses_approved_size",
                Box::new(move || rule_edit_pencil_uses_approved_size(mtm)),
            ),
            (
                "saved_rule_editor_reopens_with_controls",
                Box::new(move || saved_rule_editor_reopens_with_controls(mtm)),
            ),
            (
                "an_edited_rule_hangs_from_the_preferences_window",
                Box::new(move || an_edited_rule_hangs_from_the_preferences_window(mtm)),
            ),
            (
                "the_rules_editor_is_a_narrow_sheet_with_its_close_button",
                Box::new(move || the_rules_editor_is_a_narrow_sheet_with_its_close_button(mtm)),
            ),
            (
                "the_rules_editor_is_no_wider_than_a_narrow_window",
                Box::new(move || the_rules_editor_is_no_wider_than_a_narrow_window(mtm)),
            ),
            (
                "the_rules_editor_content_follows_the_title_and_its_gaps",
                Box::new(move || the_rules_editor_content_follows_the_title_and_its_gaps(mtm)),
            ),
        ];
        let mut failed = Vec::new();
        let filters = tessera_backend_test_support::runner::sub_filters();
        for (name, run) in tests.iter().filter(|(name, _)| {
            filters.is_empty() || filters.iter().any(|filter| name.contains(filter))
        }) {
            if !run_case(mtm, name, run) {
                failed.push(*name);
            }
        }
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
