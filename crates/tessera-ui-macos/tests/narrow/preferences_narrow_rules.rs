// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page breaks for the width.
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
    use tessera_ui::{ActionBus, PreferencesHost};

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAccessibility, NSButton, NSStackView, NSTextField, NSUserInterfaceLayoutOrientation,
        NSView,
    };
    use objc2_foundation::NSRect;

    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui_tables::macos::AppKitTable;

    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::rules::RulesPageState;
    use tessera_ui::preferences::{OpenWindows, RulesState};

    use tessera_i18n::Localizer;
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// "New rule" under the description at the leading edge; the switch of a rule on a line under
    /// its text.
    fn the_rules_page_breaks_for_the_width(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Rules);
        let title = Localizer::with_locale("en").text("ui-rules-new");
        let button = found(&window, "NSButton").into_iter().find(|button| {
            button
                .downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        });
        match button {
            None => broken.push("no \"New rule\" button".to_owned()),
            Some(button) => {
                let parent = superview(&button).expect("a parent");
                if button.frame().origin.x != 0.0
                    || parent.downcast_ref::<NSStackView>().is_none_or(|stack| {
                        stack.orientation() != NSUserInterfaceLayoutOrientation::Vertical
                    })
                {
                    broken.push(format!(
                        "the button is not at the leading edge of the page (x {})",
                        button.frame().origin.x
                    ));
                }
            }
        }
        close(&window);
        // The row of a rule stacks in the compact form (`Compact::Stack`): its text on top, its
        // controls on a line under it. In the wide form the text of each rule has room, so every
        // rule keeps one line.
        let declared = declared_rule_switches().len();
        let narrow = rules_in_two_lines(adapter, COMPACT);
        let wide = rules_in_two_lines(adapter, WindowSpec::PREFERENCES.width());
        if declared == 0 || narrow != declared || wide != 0 {
            broken.push(format!(
                "of {declared} rules {narrow} break in two lines when narrow and {wide} when wide"
            ));
        }
        broken
    }

    /// How many rules of a window `width` wide have the line of their switch under their text.
    fn rules_in_two_lines(adapter: &AppKitRuntimeAdapter, width: u32) -> usize {
        let declared = declared_rule_switches();
        let window = open(adapter, width, SectionId::Rules);
        let under = found(&window, "NSSwitch")
            .iter()
            .filter(|switch| {
                switch
                    .accessibilityIdentifier()
                    .is_some_and(|id| declared.contains(&id.to_string()))
            })
            .filter(|switch| {
                // The row is the nearest turning stack above the switch.
                let mut row = superview(switch);
                while row.as_ref().is_some_and(|view| {
                    view.class().name().to_string_lossy() != "TesseraTurningStack"
                }) {
                    row = row.and_then(|view| superview(&view));
                }
                // The line over a rule is a subview of the row too, but not one of its columns; the
                // empty title of the row is a hidden column.
                row.and_then(|row| row.downcast::<NSStackView>().ok())
                    .and_then(|row| row.arrangedSubviews().iter().find(|part| !part.isHidden()))
                    .is_some_and(|text| rect(switch).max_y() <= rect(&text).origin.y + 0.5)
            })
            .count();
        close(&window);
        under
    }

    /// The control ids of the rule switches the core declares on the Rules page of [`model`]:
    /// the switch under the controls group of each rule row. The Mac names a switch's view with
    /// this id (its `accessibilityIdentifier`).
    fn declared_rule_switches() -> Vec<String> {
        let model = model();
        let state = RulesState::new(
            model.clone(),
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let page = RulesPageState::new(
            NodeId::root(Surface::Preferences).child("window"),
            state,
            Box::new(move || model.clone()),
        );
        let tree = page.tree();
        tree.nodes()
            .filter_map(|row| tree.get(&row.id.child("controls").child("enabled")))
            .filter(|switch| switch.kind == NodeKind::Switch)
            .filter_map(|switch| switch.id.key("row").map(str::to_owned))
            .collect()
    }

    /// The leading edge of the controls group that holds the switch of each rule, on the Rules
    /// page at `width`, beside the number of rule switches the core declares: the least x of the
    /// controls inside their wrapping group, so the indent the core declares shows. `None` for
    /// a switch that stands in no group. The switch stands in its own captioned stack, so the
    /// group is the parent of that stack.
    fn control_leads(adapter: &AppKitRuntimeAdapter, width: u32) -> (usize, Vec<Option<f64>>) {
        let declared = declared_rule_switches();
        let window = open(adapter, width, SectionId::Rules);
        let leads = found(&window, "NSSwitch")
            .iter()
            .filter(|switch| {
                switch
                    .accessibilityIdentifier()
                    .is_some_and(|id| declared.contains(&id.to_string()))
            })
            .map(|switch| {
                superview(switch)
                    .and_then(|own| superview(&own))
                    .and_then(|group| {
                        group
                            .subviews()
                            .iter()
                            .map(|control| control.frame().origin.x)
                            .reduce(f64::min)
                    })
            })
            .collect();
        close(&window);
        (declared.len(), leads)
    }

    /// The controls of a rule stand `Spacing::CompactIndent` in from the leading edge of their
    /// line in the compact form, so they stand under the words past the icon
    /// (`.rule-row .ctl { padding-left: 44px }`). The wide form has no inset around them.
    fn the_controls_of_a_rule_stand_in_only_in_the_compact_form(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let indent = f64::from(AppKitTable.spacing(Spacing::CompactIndent));
        let wide = WindowSpec::PREFERENCES.width();
        let mut broken = Vec::new();
        for (form, width, leading) in [("compact", COMPACT, indent), ("wide", wide, 0.0)] {
            let (declared, leads) = control_leads(adapter, width);
            if declared == 0 || leads.len() != declared {
                broken.push(format!(
                    "{form}: {} rule switches on screen, the core declares {declared}",
                    leads.len()
                ));
            }
            for lead in leads {
                match lead {
                    None => broken.push(format!("{form}: a rule switch stands in no group")),
                    Some(lead) if (lead - leading).abs() > 0.5 => broken.push(format!(
                        "{form}: the controls of a rule start at x {lead}, not {leading}"
                    )),
                    Some(_) => {}
                }
            }
        }
        broken
    }

    fn the_rules_column_follows_the_window(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let language = crate::common::Language::new("pt-BR");
        let lang = language.clone();
        let capture_model = move || -> tessera_ui::preferences::PreferencesModel {
            let mut model = lang.model();
            model.floating.applications = [
                ("com.apple.Terminal", Vec::new()),
                ("com.apple.Safari", vec!["^Tessera".to_owned()]),
            ]
            .into_iter()
            .map(
                |(bundle_id, window_titles)| tessera_settings::FloatingBundle {
                    bundle_id: bundle_id.to_owned(),
                    window_titles,
                    enabled: true,
                    open_in_main: false,
                    sticky: false,
                    open_fullscreen: false,
                    float_placement: None,
                },
            )
            .collect();
            model
        };
        let _ = adapter;
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let place =
            |app: &str, title: Option<&str>, window: u64| tessera_ui::preferences::OpenWindowRow {
                app_name: Some(app.to_owned()),
                size: None,
                app: format!("com.apple.{app}"),
                instance: format!("com.apple.{app}").to_lowercase(),
                title: title.map(str::to_owned),
                placement: Some(tessera_ui::preferences::WindowPlacement {
                    output: Some(1),
                    ..tessera_ui::preferences::WindowPlacement::new(
                        tessera_core::layout::WindowId::new(window),
                        0,
                    )
                }),
                workspace: Some(0),
                identity: Default::default(),
            };
        adapter.configure_preferences(
            capture_model(),
            Rc::new(capture_model.clone()),
            Rc::new(move || {
                OpenWindows::Listed(vec![
                    place("Safari", Some("Tessera documentation"), 11),
                    place("Terminal", Some("zsh"), 12),
                ])
            }),
            None,
            Rc::new(|_: tessera_ui::preferences::PreferencesChange| Ok(())),
        );
        let adapter = &adapter;
        adapter.set_work_area_width_for_test(Some(430));
        adapter.activate_action(
            &tessera_ui::preferences::navigation::preferences_page_action(SectionId::Rules),
        );
        let window = objc2_app_kit::NSApplication::sharedApplication(
            objc2::MainThreadMarker::new().unwrap(),
        )
        .windows()
        .into_iter()
        .find(|w| w.isVisible())
        .unwrap();
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        settle(&window);
        let mut broken = Vec::new();
        // The column of the page is the stack that stands in its page view.
        let column = |window: &objc2_app_kit::NSWindow| {
            found(window, "NSStackView")
                .into_iter()
                .find(|view| {
                    !view.isHiddenOrHasHiddenAncestor()
                        && superview(view).is_some_and(|above| {
                            above.class().name().to_string_lossy() == "TesseraPrefsPageView"
                        })
                })
                .expect("the column of the rules page")
        };
        {
            // The window holds the page at the work area the capture sets: 430 pt.
            let width = 430.0;
            let inset =
                f64::from(AppKitTable.metric(tessera_ui::toolkit::names::Measure::CompactInset));
            let expected = width - 2.0 * inset;
            let page = superview(&column(&window)).expect("page");
            let room = rect(&page).size.width - 2.0 * inset;
            let got = rect(&column(&window)).size.width;
            if (got - room).abs() > 1.0 || (got - expected).abs() > 1.0 {
                broken.push(format!(
                    "window {width}: the rules column is {got} wide, the page leaves {room} (expected {expected})"
                ));
            }
            // Every block of the column, the lists of rules with their cards among them, takes
            // the whole width of the column (a card, less the margin it keeps on each side):
            // none stands at the width of its content. A button of the column keeps its own width.
            let blocks: Vec<f64> = column(&window)
                .subviews()
                .iter()
                .filter(|block| {
                    !block.isHidden() && block.downcast_ref::<objc2_app_kit::NSButton>().is_none()
                })
                .map(|block| rect(&block).size.width)
                .filter(|block| {
                    (block - got).abs() > 1.0
                        && (block - (got - 2.0 * f64::from(AppKitTable.spacing(Spacing::Related))))
                            .abs()
                            > 1.0
                        && *block > 0.0
                })
                .collect();
            if !blocks.is_empty() {
                broken.push(format!(
                    "window {width}: blocks of the column narrower than its {got}: {blocks:?}"
                ));
            }
        }
        close(&window);
        broken
    }

    fn long_title_model() -> tessera_ui::preferences::PreferencesModel {
        let mut model = model();
        model.floating.applications[0].window_titles = vec![
            "^ファイアフォックス — 受信トレイ — メール設定ウィンドウ".to_owned(),
            "^Firefox — Caixa de entrada — Mozilla Thunderbird".to_owned(),
        ];
        model
    }

    /// A regex rule with a long title, laid out as `.rule-row .copy { flex: 1; flex-wrap: wrap }`
    /// lays it out. The title keeps one line, cut at `Measure::RULE_MATCH_CHARS` characters and an ellipsis. At 1000 and
    /// at 430 pt each part follows the one before it on its line or starts a line under it at
    /// the leading edge of the words, and the effect is drawn whole inside the window.
    fn long_exception_titles_wrap_as_rule_row_copy_does(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        configure(adapter, long_title_model);
        let localizer = Localizer::with_locale("en");
        let type_name = localizer.text("ui-rules-regex-tag");
        let effect_names =
            ["ui-rules-effect-float", "ui-rules-effect-tile"].map(|id| localizer.text(id));
        let title_cap = tessera_ui::toolkit::names::Measure::RULE_MATCH_CHARS;
        let mut broken = Vec::new();
        for width in [430, 1000] {
            let window = open(adapter, width, SectionId::Rules);
            let shown = |views: Vec<Retained<NSView>>, keep: &dyn Fn(&NSView) -> bool| {
                views
                    .into_iter()
                    .filter(|view| keep(view) && !view.isHiddenOrHasHiddenAncestor())
                    .collect::<Vec<_>>()
            };
            let text = |view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .map(|field| field.stringValue().to_string())
            };
            let fields = shown(found(&window, "NSTextField"), &|_| true);
            let patterns = shown(fields.clone(), &|view| {
                text(view).is_some_and(|text| text.starts_with('^'))
            });
            let effects = shown(fields.clone(), &|view| {
                text(view).is_some_and(|text| effect_names.contains(&text))
            });
            // The type is a system symbol led into a stack; the name is on the image or on
            // that stack.
            let named = |view: &NSView| {
                view.accessibilityLabel()
                    .is_some_and(|label| label.to_string() == type_name)
            };
            let types = shown(found(&window, "NSImageView"), &|view| {
                named(view) || superview(view).is_some_and(|holder| named(&holder))
            });
            if patterns.len() != 2 || types.len() != 2 {
                broken.push(format!(
                    "width {width}: expected two title patterns and two types, got {} and {}",
                    patterns.len(),
                    types.len()
                ));
            }
            // The mark stands for words, so its name is also its help tag.
            for mark in &types {
                if mark.toolTip().map(|tip| tip.to_string()).as_deref() != Some(type_name.as_str())
                {
                    broken.push(format!("width {width}: regex mark shows no help tag"));
                }
            }
            let overlaps = |a: NSRect, b: NSRect| a.origin.y < b.max_y() && b.origin.y < a.max_y();
            // The views that hold `view`, nearest first.
            let chain = |view: &NSView| {
                let mut out = Vec::new();
                let mut at = superview(view);
                while let Some(holder) = at {
                    at = superview(&holder);
                    out.push(holder);
                }
                out
            };
            let within = |view: &NSView, board: &NSView| {
                chain(view)
                    .iter()
                    .any(|holder| std::ptr::eq(&**holder, board))
            };
            for pattern in &patterns {
                let field = pattern.downcast_ref::<NSTextField>().expect("label");
                let title = rect(pattern);
                if field.maximumNumberOfLines() != 1 {
                    broken.push(format!("width {width}: title has no single-line limit"));
                }
                let shown_title = field.stringValue().to_string();
                if shown_title.starts_with("^Firefox")
                    && (shown_title.chars().count() != title_cap + 1 || !shown_title.ends_with('…'))
                {
                    broken.push(format!(
                        "width {width}: the title is not cut at {title_cap} and an ellipsis: {shown_title}"
                    ));
                }
                // The row's words (`.copy`) hold the type's stack, `.when` and the effect: the
                // type of this row is the one whose words also hold this title.
                let row = types.iter().find_map(|kind| {
                    let words = chain(kind).into_iter().nth(1)?;
                    within(pattern, &words).then(|| (rect(kind), words))
                });
                let effect_view = row
                    .as_ref()
                    .and_then(|(_, words)| effects.iter().find(|effect| within(effect, words)));
                let (Some((kind, words)), Some(effect_view)) = (row, effect_view) else {
                    broken.push(format!("width {width}: no type or effect beside {title:?}"));
                    continue;
                };
                let effect = rect(effect_view);
                // `.when` is one flex item: the app, the words and the title may take two
                // lines, and the type is centred beside that block (`align-items: center`).
                let when = chain(pattern)
                    .into_iter()
                    .find(|holder| superview(holder).is_some_and(|up| std::ptr::eq(&*up, &*words)))
                    .map_or(title, |block| rect(&block));
                let lead = rect(&words).origin.x;
                // `flex-wrap`: after `a` on its line, or on a line under it that starts at the
                // words' edge (the decorative arrow may lead that line; a label's text sits a
                // few points in from its frame, an image does not).
                let follows = |a: NSRect, end: f64, b: NSRect| {
                    (overlaps(a, b) && b.origin.x >= end)
                        || (b.max_y() <= a.origin.y + 0.5 && b.origin.x >= lead - 4.0)
                };
                if !follows(when, title.origin.x + title.size.width, kind) {
                    broken.push(format!(
                        "width {width}: the type {kind:?} does not follow the words {when:?}"
                    ));
                }
                if !follows(kind, kind.origin.x + kind.size.width, effect) {
                    broken.push(format!(
                        "width {width}: the effect {effect:?} does not follow the type {kind:?}"
                    ));
                }
                let whole = effect_view
                    .downcast_ref::<NSTextField>()
                    .expect("effect label")
                    .fittingSize()
                    .width;
                if effect.size.width + 0.5 < whole
                    || effect.origin.x + effect.size.width > window.frame().size.width
                {
                    broken.push(format!(
                        "width {width}: the effect {effect:?} is cut (needs {whole} wide)"
                    ));
                }
            }
            close(&window);
        }
        broken
    }

    /// At 430 pt the small-window row keeps its whole unit after the size: the label "pt" is
    /// as wide as its text, and the switch stands after it, inside the window.
    fn the_small_window_unit_keeps_its_width(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, 430, SectionId::Rules);
        let localizer = Localizer::with_locale("en");
        let units = ["ui-unit-points", "ui-unit-pixels"].map(|id| localizer.text(id));
        let labels: Vec<_> = found(&window, "NSTextField")
            .into_iter()
            .filter(|label| {
                label
                    .downcast_ref::<objc2_app_kit::NSTextField>()
                    .is_some_and(|label| units.contains(&label.stringValue().to_string()))
            })
            .collect();
        // The window holds every page; the unit of the Rules page is the one on show.
        let labels: Vec<_> = labels
            .into_iter()
            .filter(|label| !label.isHiddenOrHasHiddenAncestor())
            .collect();
        if labels.is_empty() {
            broken.push("no unit label shown on the Rules page".to_owned());
        }
        let right = window.contentView().expect("content").bounds().size.width;
        for label in labels {
            let frame = rect(&label);
            let wanted = label.fittingSize().width;
            if label.isHiddenOrHasHiddenAncestor()
                || frame.size.width + 0.5 < wanted
                || frame.origin.x + frame.size.width > right
            {
                let parent = superview(&label);
                broken.push(format!(
                    "the unit {frame:?} is not whole ({wanted} wide) inside {right}: hidden {} \
                     in {:?} {:?} hidden {:?}",
                    label.isHidden(),
                    parent
                        .as_ref()
                        .map(|parent| parent.class().name().to_owned()),
                    parent.as_ref().map(|parent| rect(parent)),
                    parent
                        .as_ref()
                        .map(|parent| parent.isHiddenOrHasHiddenAncestor()),
                ));
            }
        }
        close(&window);
        broken
    }

    /// The row of a rule in the compact form (`.rule-row { flex-wrap }`, the controls
    /// `flex: 1 0 100%`): the controls take a line under the words, whatever the room, and the
    /// row is as tall as everything it holds, the effect that wrapped included.
    fn a_rule_row_in_the_compact_form_holds_its_wrapped_parts_and_stacks_its_controls(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        configure(adapter, long_title_model);
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Rules);
        let declared = declared_rule_switches();
        let mut rows = 0;
        for switch in found(&window, "NSSwitch").iter().filter(|switch| {
            switch
                .accessibilityIdentifier()
                .is_some_and(|id| declared.contains(&id.to_string()))
        }) {
            // The row is the nearest turning stack above the switch.
            let mut at = superview(switch);
            while at
                .as_ref()
                .is_some_and(|view| view.class().name().to_string_lossy() != "TesseraTurningStack")
            {
                at = at.and_then(|view| superview(&view));
            }
            let Some(row) = at else { continue };
            rows += 1;
            let bounds = rect(&row);
            let parts: Vec<_> = row
                .subviews()
                .iter()
                .filter(|part| !part.isHidden())
                .collect();
            let controls = parts.last().map(|part| rect(part)).expect("the controls");
            for part in &parts[..parts.len() - 1] {
                let part = rect(part);
                if part.origin.y < controls.max_y() && controls.origin.y < part.max_y() {
                    broken.push(format!(
                        "the controls {controls:?} overlap the words {part:?}"
                    ));
                }
            }
            for part in &parts {
                let part = rect(part);
                if part.max_y() > bounds.max_y() + 0.5 || part.origin.y < bounds.origin.y - 0.5 {
                    broken.push(format!(
                        "the part {part:?} stands out of its row {bounds:?}"
                    ));
                }
            }
        }
        if rows == 0 {
            broken.push("no rule row on the page".to_owned());
        }
        close(&window);
        broken
    }

    pub fn main() {
        let cases: [Case; 6] = [
            (
                "the_small_window_unit_keeps_its_width",
                the_small_window_unit_keeps_its_width,
            ),
            (
                "long_exception_titles_wrap_as_rule_row_copy_does",
                long_exception_titles_wrap_as_rule_row_copy_does,
            ),
            (
                "the_rules_column_follows_the_window",
                the_rules_column_follows_the_window,
            ),
            (
                "the_rules_page_breaks_for_the_width",
                the_rules_page_breaks_for_the_width,
            ),
            (
                "the_controls_of_a_rule_stand_in_only_in_the_compact_form",
                the_controls_of_a_rule_stand_in_only_in_the_compact_form,
            ),
            (
                "a_rule_row_in_the_compact_form_holds_its_wrapped_parts_and_stacks_its_controls",
                a_rule_row_in_the_compact_form_holds_its_wrapped_parts_and_stacks_its_controls,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
