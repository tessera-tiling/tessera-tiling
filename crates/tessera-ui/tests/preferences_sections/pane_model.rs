// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_pane_model_reads_the_four_groups_from_the_bindings() {
    use tessera_ui::preferences::ShortcutsPaneModel;
    let model = ShortcutsPaneModel::new();
    assert_eq!(
        model.modifier_groups[0],
        Some(vec!["option".to_owned(), "shift".to_owned()])
    );
    assert_eq!(model.modifier_groups[2], None);
    assert!(model.modifier_group_uses[0] > 0 && model.modifier_group_uses[1] > 0);
    assert_eq!(model.modifier_group_uses[2], 0);
}

#[test]
fn the_bases_are_described_and_their_refusals_are_worded() {
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::{
        ModifierGroupError as E, ShortcutsPaneModel, describe_modifier_groups,
        modifier_group_error_text,
    };
    let localizer = Localizer::with_locale("en");
    let described = describe_modifier_groups(&localizer, &ShortcutsPaneModel::new());
    assert_eq!(described.len(), 4);
    assert!(!described[0].title.is_empty());
    assert!(!described[0].uses.is_empty());
    assert!(described[0].unset.is_none() && described[2].unset.is_some());
    for (group, error) in [(3, E::InUse(2)), (1, E::Empty), (1, E::ShiftOnly)] {
        assert!(
            !modifier_group_error_text(&localizer, group, &error).is_empty(),
            "{error:?}"
        );
    }
}

/// Every filter chip formats in every shipped locale: `Conflicts` gets its
/// `count` argument, so no provider panics on the label.
#[test]
fn every_shortcut_filter_caption_formats_without_a_panic() {
    let filters = [
        ShortcutFilter::Primary,
        ShortcutFilter::All,
        ShortcutFilter::Conflicts,
    ]
    .into_iter()
    .chain(ShortcutSubject::ORDER.map(ShortcutFilter::Subject));
    let filters: Vec<ShortcutFilter> = filters.collect();
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for filter in &filters {
            assert!(
                !filter.caption(&localizer, 3).is_empty(),
                "{locale} {filter:?}"
            );
        }
        assert!(
            ShortcutFilter::Conflicts
                .caption(&localizer, 3)
                .contains('3'),
            "{locale}"
        );
    }
}

/// The switch of one layout per monitor says what it does when off.
#[test]
fn the_per_monitor_switch_describes_the_shared_layout() {
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    let mut draft = PreferencesDraft::from_model(UiModel::for_locale("en"));
    draft.model.preferences.outputs = vec!["DP-1".to_owned(), "DP-2".to_owned()];
    let controls = draft.section_controls(SectionId::Layouts);
    let row = controls
        .iter()
        .find(|control| control.id == ControlId::Arrangement.id())
        .expect("the switch is on the Layouts page");
    assert_eq!(
        row.description,
        english().text("ui-tooltip-independent-per-output")
    );
}

/// The pt-BR pages expose their groups, rows and options in declared order.
#[test]
fn the_layouts_appearance_and_default_rules_blocks_read_in_pt_br() {
    use tessera_ui::view_model::{PreferencesDraft, SectionControlDescriptor};

    let group_count = |controls: &[SectionControlDescriptor]| {
        controls
            .iter()
            .filter_map(|control| control.group.as_ref().map(|group| group.id))
            .collect::<std::collections::HashSet<_>>()
            .len()
    };
    fn control<'a>(
        controls: &'a [SectionControlDescriptor],
        id: &str,
    ) -> &'a SectionControlDescriptor {
        controls
            .iter()
            .find(|control| control.id == id)
            .unwrap_or_else(|| panic!("no {id}"))
    }
    let page = |section| {
        let mut draft = PreferencesDraft::for_locale("pt-BR");
        draft.model.preferences.outputs = vec!["DP-1".to_owned(), "DP-2".to_owned()];
        draft.section_controls(section)
    };

    let layouts = page(SectionId::Layouts);
    assert_eq!(group_count(&layouts), 4);
    for id in [
        "session.arrangement",
        "tiling.layout",
        "general.restore-layouts",
        "layouts.new-windows-to-main",
        "layouts.resize-interval",
        "layouts.min-width",
        "layouts.min-height",
        "layouts.max-count",
        "layouts.overflow-policy",
        "layouts.overflow-hud-warning",
        "session.main-pane-count",
    ] {
        let row = control(&layouts, id);
        assert!(!row.label.is_empty(), "{id}");
        if id != "session.main-pane-count" {
            assert!(!row.description.is_empty(), "{id}");
        }
    }

    let appearance = page(SectionId::Spacing);
    assert!(group_count(&appearance) >= 3);
    for id in [
        "tiling.outer-margins",
        "spacing.smart-margins",
        "tiling.padding",
        "spacing.disable-padding",
        "tiling.gap",
    ] {
        assert!(!control(&appearance, id).label.is_empty(), "{id}");
    }

    let rules = page(SectionId::Rules);
    let others: Vec<_> = rules
        .iter()
        .filter(|control| {
            control
                .group
                .as_ref()
                .is_some_and(|group| group.id == tessera_i18n::ids::UI_RULES_OTHERS_TITLE)
        })
        .collect();
    assert!(!others.is_empty());
    let small = control(&rules, "window-rules.small-windows");
    assert!(!small.label.is_empty());
    assert!(!small.description.is_empty());
    let mode = others.last().expect("the default mode closes the group");
    assert!(!mode.label.is_empty());
    assert_eq!(mode.options.len(), 2);
    assert!(
        mode.options
            .iter()
            .all(|option| !option.label.is_empty() && !option.description.is_empty())
    );
}
