// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn layout_gallery_lists_every_layout_in_order_and_draws_each_one() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    // Non-default pane settings, so a preview that ignores them cannot match.
    model.main_pane_count = 2;
    model.main_pane_ratio_percent = 70;
    model.selected_layout = model.layouts.available()[1].id;
    let gallery = LayoutsGallery::new(&model, &localizer);

    let listed: Vec<_> = model.layouts.available().to_vec();
    assert!(listed.len() > 2, "the gallery has layouts to tell apart");
    let entries = gallery.entries();
    assert_eq!(
        entries.iter().map(|e| e.id).collect::<Vec<_>>(),
        listed.iter().map(|e| e.id).collect::<Vec<_>>(),
        "one entry per available layout, in the model's order"
    );
    for (entry, listed) in entries.iter().zip(&listed) {
        let name = localizer.text(listed.message.as_str());
        assert_ne!(
            name,
            listed.message.as_str(),
            "the catalog names {:?}",
            entry.id
        );
        assert_eq!(entry.name, name);
        assert_eq!(
            entry.is_default,
            entry.id == model.selected_layout,
            "default flag of {:?}",
            entry.id
        );
        assert_eq!(
            entry.in_cycle,
            model.layouts.cycle().contains(&entry.id),
            "cycle flag of {:?}",
            entry.id
        );
    }
    assert_eq!(
        entries.iter().filter(|e| e.is_default).count(),
        1,
        "exactly one default layout"
    );

    let mut distinct = HashSet::new();
    for entry in entries {
        let svg = gallery.render_preview(entry.id);
        assert!(svg.starts_with("<svg") && svg.contains("</svg>"), "{svg}");
        assert_eq!(
            gallery.render_preview_for(entry.id, 4, tessera_ui::preview::PreviewColorScheme::Light),
            expected_svg(entry.id, &model, Insets::default()),
            "the preview of {:?} is that layout drawn with the model's panes and no margin",
            entry.id
        );
        // Centered and middle-wide share their final multi-window geometry.
        let single =
            gallery.render_preview_for(entry.id, 1, tessera_ui::preview::PreviewColorScheme::Light);
        let five =
            gallery.render_preview_for(entry.id, 5, tessera_ui::preview::PreviewColorScheme::Light);
        distinct.insert((single, svg, five));
    }
    assert_eq!(
        distinct.len(),
        entries.len(),
        "every layout looks different from every other"
    );
}

#[test]
fn layout_gallery_previews_follow_the_pane_settings() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.main_pane_count = 1;
    model.main_pane_ratio_percent = 50;
    let base = LayoutsGallery::new(&model, &localizer);
    model.main_pane_ratio_percent = 70;
    let wider = LayoutsGallery::new(&model, &localizer);
    model.main_pane_ratio_percent = 50;
    model.main_pane_count = 2;
    let two_main = LayoutsGallery::new(&model, &localizer);

    let changed = |other: &LayoutsGallery| {
        base.entries()
            .iter()
            .filter(|e| base.render_preview(e.id) != other.render_preview(e.id))
            .count()
    };
    assert!(changed(&wider) > 0, "a wider main pane redraws a layout");
    assert!(
        changed(&two_main) > 0,
        "a second main pane redraws a layout"
    );
}

#[test]
fn layout_gallery_preview_draws_the_sample_windows_and_the_scheme_it_is_asked_for() {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let gallery = LayoutsGallery::new(&model, &localizer);
    let id = gallery.entries()[0].id;

    let windows = |svg: &str| {
        svg.matches("<g class=\"window\"").count() + svg.matches("<g class=\"accent\"").count()
    };
    let light = gallery.render_preview_for(id, 2, tessera_ui::preview::PreviewColorScheme::Light);
    let dark = gallery.render_preview_for(id, 6, tessera_ui::preview::PreviewColorScheme::Dark);
    assert_eq!((windows(&light), windows(&dark)), (2, 6), "{light}");
    assert_ne!(light, dark, "the stepper redraws the picture");

    // One fixed scheme: no media query for a renderer that ignores it.
    assert!(!light.contains("prefers-color-scheme") && !dark.contains("prefers-color-scheme"));
    // The screen is the ink of the scheme asked for (white ink also colours light windows, so
    // read the rule of the screen).
    let screen = |ink: tessera_ui::preview::PreviewColor| format!(".canvas{{fill:{}", ink.hex());
    let (light_ink, dark_ink) = (
        DrawnValues::DEFAULT.light.preview.ink,
        DrawnValues::DEFAULT.dark.preview.ink,
    );
    assert!(light.contains(&screen(light_ink)) && !light.contains(&screen(dark_ink)));
    assert!(dark.contains(&screen(dark_ink)) && !dark.contains(&screen(light_ink)));
    // The reader-scheme picture keeps both and the sample count.
    let reader = gallery.render_preview(id);
    assert!(reader.contains("prefers-color-scheme"));
    assert_eq!(
        windows(reader.split_once(r#"<g class="night">"#).unwrap().0),
        tessera_ui::preview::SAMPLE_WINDOWS as usize
    );
}

#[test]
fn layout_gallery_spaced_preview_follows_the_gap_and_the_screen_edges_the_user_set() {
    let localizer = Localizer::with_locale("en");
    let spaced = |edit: &dyn Fn(&mut PreferencesModel)| {
        let mut model = PreferencesModel::new(&localizer);
        model.general.window_margins = true;
        model.general.window_margin_size = 10;
        edit(&mut model);
        let gallery = LayoutsGallery::new(&model, &localizer);
        let id = gallery.entries()[0].id;
        let scheme = tessera_ui::preview::PreviewColorScheme::Light;
        (
            gallery.render_spaced_preview_for(id, 4, scheme),
            gallery.render_preview_for(id, 4, scheme),
        )
    };
    let (base, plain) = spaced(&|_| {});
    assert_ne!(
        base, plain,
        "the big picture keeps the user's spacing, the thumbnail its own look"
    );
    let (wide_gap, _) = spaced(&|m| m.general.window_margin_size = 30);
    let (no_margins, _) = spaced(&|m| m.general.window_margins = false);
    let (wide_edge, _) = spaced(&|m| {
        m.general.screen_padding = tessera_ui::preferences::Margins {
            top: 30,
            right: 30,
            bottom: 30,
            left: 30,
        };
    });
    assert!(
        [&wide_gap, &no_margins, &wide_edge]
            .iter()
            .all(|svg| **svg != base),
        "gap, margins switch and edge each redraw the picture"
    );
}

#[test]
fn the_spacing_preview_draws_three_windows_and_the_panel_bar_unless_ignored() {
    let with_bar = spacing_svg(|m| m.general.ignore_menu_bar = false);
    let without = spacing_svg(|m| m.general.ignore_menu_bar = true);
    for image in [&with_bar, &without] {
        let doc = roxmltree::Document::parse(image).unwrap();
        for scheme in ["day", "night"] {
            let group = doc
                .descendants()
                .find(|n| n.attribute("class") == Some(scheme))
                .unwrap();
            assert_eq!(
                group
                    .descendants()
                    .filter(|n| matches!(n.attribute("class"), Some("window" | "accent")))
                    .count(),
                3
            );
        }
    }
    assert!(with_bar.contains(r#"class="bar""#));
    assert!(!without.contains(r#"class="bar""#));
}

#[test]
fn the_spacing_preview_border_follows_the_screen_padding() {
    let tight = spacing_svg(|m| m.general.screen_padding = Margins::default());
    let wide = spacing_svg(|m| {
        m.general.screen_padding = Margins {
            top: 10,
            right: 4,
            bottom: 4,
            left: 4,
        };
    });
    // Compare only window geometry; the canvas is fixed while its windows follow the padding.
    assert_ne!(
        tight
            .lines()
            .filter(|line| line.contains("<g class="))
            .collect::<Vec<_>>(),
        wide.lines()
            .filter(|line| line.contains("<g class="))
            .collect::<Vec<_>>(),
    );
}

#[test]
fn the_spacing_preview_gap_follows_the_margins() {
    let margins = |on, size| {
        spacing_svg(move |m| {
            m.general.window_margins = on;
            m.general.window_margin_size = size;
        })
    };
    assert_ne!(margins(true, 24), margins(false, 24));
    assert_eq!(margins(false, 24), margins(false, 0));
}

#[test]
fn removing_a_whole_floating_rule_asks_the_session_and_undo_puts_it_back_in_place() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![
        bundle("org.a", &[], true),
        bundle("org.b", &["Calculator".to_owned()], true),
        bundle("org.c", &[], true),
    ];
    let (rules, sent, _) = recording_rules_over(model, localizer, no_windows(), None);
    assert_eq!(apps(&rules), ["org.a", "org.b", "org.c"]);

    assert_eq!(rules.remove(1), Ok(()));

    assert_eq!(apps(&rules), ["org.a", "org.c"]);
    assert!(rules.has_undo());
    assert_eq!(
        *sent.borrow(),
        [PreferencesChange::RemoveFloatingRule { index: 1 }],
        "the session is asked to drop exactly that rule"
    );

    assert_eq!(rules.undo(), Ok(()));

    assert_eq!(
        apps(&rules),
        ["org.a", "org.b", "org.c"],
        "the rule returns to its own position"
    );
    assert!(!rules.has_undo(), "an undo is spent once used");
    assert_eq!(
        sent.borrow()[1],
        PreferencesChange::RestoreFloatingRule {
            removed: RemovedFloatingRule {
                bundle: bundle("org.b", &["Calculator".to_owned()], true),
                template: None,
                index: 1,
            }
        },
        "the session gets the removed rule back with its titles and position"
    );
    assert_eq!(sent.borrow().len(), 2);
}

#[test]
fn removing_one_title_of_a_rule_keeps_the_others_and_undo_restores_all() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![
        bundle("org.a", &[], true),
        bundle("org.x", &["t1".to_owned(), "t2".to_owned()], true),
    ];
    let (rules, sent, _) = recording_rules_over(model, localizer, no_windows(), None);
    assert_eq!(
        apps(&rules),
        ["org.a", "org.x", "org.x"],
        "one row per title"
    );

    assert_eq!(rules.remove(2), Ok(()));
    assert_eq!(apps(&rules), ["org.a", "org.x"]);
    assert_eq!(rules.undo(), Ok(()));
    assert_eq!(apps(&rules), ["org.a", "org.x", "org.x"]);
    assert_eq!(rules.remove(1), Ok(()));
    assert_eq!(apps(&rules), ["org.a", "org.x"]);

    assert_eq!(
        *sent.borrow(),
        [
            PreferencesChange::SetFloatingRuleTitles {
                index: 1,
                titles: vec!["t1".to_owned()]
            },
            PreferencesChange::SetFloatingRuleTitles {
                index: 1,
                titles: vec!["t1".to_owned(), "t2".to_owned()]
            },
            PreferencesChange::SetFloatingRuleTitles {
                index: 1,
                titles: vec!["t2".to_owned()]
            },
        ],
        "each removal drops the title of its own row, and undo sends them all back"
    );
}

#[test]
fn removing_a_workspace_assignment_asks_the_session_and_undo_restores_its_row() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle("org.f", &[], true)];
    model.workspace_assignment_rows = vec![
        assignment("org.a", &[], 1, true),
        assignment("org.b", &[], 3, true),
        assignment("org.c", &[], 5, true),
    ];
    let (rules, sent, _) = recording_rules_over(model, localizer, no_windows(), None);
    assert_eq!(apps(&rules), ["org.f", "org.a", "org.b", "org.c"]);

    // Position 2 is the second assignment: the one in the middle of the list.
    assert_eq!(rules.remove(2), Ok(()));
    assert_eq!(apps(&rules), ["org.f", "org.a", "org.c"]);
    assert_eq!(rules.undo(), Ok(()));
    assert_eq!(
        apps(&rules),
        ["org.f", "org.a", "org.b", "org.c"],
        "the assignment returns to its own position, not to the front"
    );

    assert_eq!(
        *sent.borrow(),
        [
            PreferencesChange::RemoveWorkspaceAssignment { index: 1 },
            PreferencesChange::RestoreWorkspaceAssignment {
                index: 1,
                row: assignment("org.b", &[], 3, true)
            },
        ]
    );
}

#[test]
fn removing_one_title_of_an_assignment_sends_the_whole_assignment_list_each_time() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    let titled = |app: &str, workspace: u32, titles: &[&str]| WorkspaceAssignmentRow {
        window_titles: titles.iter().map(|t| (*t).to_owned()).collect(),
        ..assignment(app, &[], workspace, true)
    };
    model.workspace_assignment_rows =
        vec![titled("org.a", 1, &[]), titled("org.x", 2, &["t1", "t2"])];
    let (rules, sent, _) = recording_rules_over(model, localizer, no_windows(), None);
    assert_eq!(
        apps(&rules),
        ["org.a", "org.x", "org.x"],
        "one row per title"
    );

    assert_eq!(rules.remove(2), Ok(()));
    assert_eq!(rules.undo(), Ok(()));
    assert_eq!(apps(&rules), ["org.a", "org.x", "org.x"]);

    assert_eq!(
        *sent.borrow(),
        [
            PreferencesChange::SetWorkspaceAssignments(vec![
                titled("org.a", 1, &[]),
                titled("org.x", 2, &["t1"]),
            ]),
            PreferencesChange::SetWorkspaceAssignments(vec![
                titled("org.a", 1, &[]),
                titled("org.x", 2, &["t1", "t2"]),
            ]),
        ],
        "each change carries every row, with the titles the session must now hold"
    );
}

#[test]
fn a_refused_removal_or_undo_changes_nothing_and_keeps_the_reason() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle("org.a", &[], true)];
    let (rules, sent, refusal) = recording_rules_over(model, localizer, no_windows(), None);

    *refusal.borrow_mut() = Some("read-only configuration".to_owned());
    assert_eq!(
        rules.remove(0),
        Err(ChangeFailure::Rejected(
            "read-only configuration".to_owned()
        ))
    );
    assert_eq!(apps(&rules), ["org.a"], "a refused removal keeps the rule");
    assert!(!rules.has_undo(), "nothing was removed, so nothing to undo");
    assert_eq!(
        rules.last_error().as_deref(),
        Some("read-only configuration")
    );

    *refusal.borrow_mut() = None;
    assert_eq!(rules.remove(0), Ok(()));
    assert_eq!(rules.last_error(), None, "a saved change clears the error");

    *refusal.borrow_mut() = Some("still read-only".to_owned());
    assert_eq!(
        rules.undo(),
        Err(ChangeFailure::Rejected("still read-only".to_owned()))
    );
    assert!(apps(&rules).is_empty(), "a refused undo restores nothing");
    assert!(rules.has_undo(), "the undo stays available to retry");
    assert_eq!(rules.last_error().as_deref(), Some("still read-only"));

    *refusal.borrow_mut() = None;
    assert_eq!(rules.undo(), Ok(()));
    assert_eq!(apps(&rules), ["org.a"]);
    assert_eq!(rules.last_error(), None);
    assert_eq!(sent.borrow().len(), 2, "only accepted changes were sent");
}

#[test]
fn removing_a_missing_rule_or_undoing_nothing_is_a_quiet_no_op() {
    let (rules, sent) = accepting_rules();

    assert_eq!(rules.remove(4), Ok(()));
    assert_eq!(rules.undo(), Ok(()));

    assert!(!rules.has_undo());
    assert!(sent.borrow().is_empty(), "the session hears nothing");
}

#[test]
fn rules_state_adds_each_condition_and_effect_to_the_session_and_to_its_list() {
    use RuleCondition as C;
    use RuleEffect as E;
    let cases = [
        (C::TitleContains("Video".to_owned()), E::Float),
        (C::TitleExact("Video".to_owned()), E::Float),
        (C::Regex("^Vid.*$".to_owned()), E::Float),
        (
            C::TitleContains("Video".to_owned()),
            E::Workspace(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(2),
            )),
        ),
        (
            C::App,
            E::Workspace(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            )),
        ),
    ];
    for (condition, effect) in cases {
        let (rules, sent) = accepting_rules();

        let res = rules.add_rule("  org.mozilla.firefox  ", condition.clone(), effect.clone());

        assert_eq!(res, Ok(()), "{condition:?} {effect:?}");
        assert_eq!(
            *sent.borrow(),
            [PreferencesChange::AddRule {
                app: "org.mozilla.firefox".to_owned(),
                condition: condition.clone(),
                effect: effect.clone(),
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }],
            "the session gets the trimmed application, the condition and the effect"
        );
        let rows = rules.rows();
        assert_eq!(rows.len(), 1, "{condition:?} {effect:?}: {rows:?}");
        assert_eq!(rows[0].app, "org.mozilla.firefox");
        assert_eq!(rows[0].condition, condition, "the list reads the rule back");
        assert_eq!(rows[0].effect, effect);
    }
}

#[test]
fn a_rule_that_floats_and_assigns_a_workspace_is_listed_as_both() {
    let (rules, sent) = accepting_rules();

    assert_eq!(
        rules.add_rule(
            "org.a",
            RuleCondition::App,
            RuleEffect::Both(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(3)
            ))
        ),
        Ok(())
    );

    let rows = rules.rows();
    assert_eq!(
        rows.iter()
            .map(|r| (r.app.as_str(), r.effect.clone()))
            .collect::<Vec<_>>(),
        [
            ("org.a", RuleEffect::Float),
            (
                "org.a",
                RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(3)
                ))
            )
        ],
        "floating first, then the assignment"
    );
    assert_eq!(sent.borrow().len(), 1, "one change carries the whole rule");
}
