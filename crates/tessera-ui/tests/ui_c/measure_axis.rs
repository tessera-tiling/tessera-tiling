// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::areas::{self, MonitorTabs};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::{AreasState, OpenWindowRow, PreferencesModel, WindowPlacement};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Compact, Direction, Size, SizeRule, TranslationTable, Viewport, placed_layout, solve,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::TestTable;

struct Plain;
impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

#[test]
fn named_widths_and_heights_have_their_named_axes() {
    for &measure in Measure::ALL {
        let name = format!("{measure:?}");
        if name.ends_with("Height") {
            assert_eq!(measure.axis(), Some(Axis::Vertical), "{name}");
        } else if name.ends_with("Width") {
            assert_eq!(measure.axis(), Some(Axis::Horizontal), "{name}");
        }
    }
}

#[test]
fn page_size_limits_apply_on_the_measure_axis() {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let row = OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: "Firefox".to_owned(),
        instance: String::new(),
        title: Some("Docs".to_owned()),
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Floating,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(10), 0)
        }),
        workspace: Some(0),
    };
    let areas = AreasState::new(vec![(0, "Work".to_owned())], &[row], 0);
    let areas_tree = Tree::new(areas::page(
        &content,
        &areas,
        &model,
        &MonitorTabs::default(),
        None,
        None,
    ))
    .unwrap();
    let shortcuts_model = model.clone();
    let shortcuts = ShortcutsPageState::new(
        content.clone(),
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || shortcuts_model.clone()),
    );
    let snapshot = PreferencesDraft::from_model(UiModel::for_locale("en"));
    let mut trees = vec![
        ("Session".to_owned(), areas_tree),
        ("Shortcuts".to_owned(), shortcuts.tree().clone()),
    ];
    for section in [SectionId::Application, SectionId::Spacing, SectionId::Mouse] {
        let snapshot = snapshot.clone();
        let state = SettingsState::<Plain>::new(
            content.clone(),
            section,
            Rc::new(Localizer::with_locale("en")),
            Box::new(move || snapshot.clone()),
        )
        .expect("page builds");
        trees.push((format!("{section:?}"), state.tree().clone()));
    }
    let mut mismatches = Vec::new();
    for (section, tree) in &trees {
        for width in [1120, 430] {
            let compact = width == 430;
            let frames = solve(
                tree,
                &TestTable,
                Viewport {
                    size: Size {
                        width,
                        height: 4000,
                    },
                    compact,
                },
                Direction::Ltr,
                &DrawnValues::DEFAULT,
                |_, limit| Size {
                    width: 60.min(limit),
                    height: 20,
                },
            );
            if section == "Session" {
                if compact {
                    let id = content.child("page:session").child("head").child("search");
                    let search = frames
                        .iter()
                        .find(|frame| frame.id.to_string() == id.to_string())
                        .expect("search");
                    assert!(
                        search.rect.height < TestTable.metric(Measure::FilterFieldMinWidth),
                        "search height {}",
                        search.rect.height
                    );
                } else {
                    let id = content
                        .child("page:session")
                        .child("board")
                        .child("card:0")
                        .child("layout");
                    let picker = frames
                        .iter()
                        .find(|frame| frame.id.to_string() == id.to_string())
                        .expect("layout picker");
                    let head = content
                        .child("page:session")
                        .child("board")
                        .child("card:0")
                        .child("head");
                    let head = frames
                        .iter()
                        .find(|frame| frame.id.to_string() == head.to_string())
                        .expect("card content");
                    assert_eq!(
                        picker.rect.width, head.rect.width,
                        "picker fills card content"
                    );
                }
            }
            for parent in tree.nodes() {
                for (measure, expected) in [
                    (parent.layout.min_width, Axis::Horizontal),
                    (parent.layout.max_width, Axis::Horizontal),
                    (parent.layout.min_height, Axis::Vertical),
                ] {
                    if let Some(measure) = measure {
                        assert!(
                            measure.axis().is_none_or(|axis| axis == expected),
                            "{section} node {}: {measure:?} expected {expected:?}",
                            parent.id
                        );
                    }
                }
                for (index, child) in parent.children.iter().enumerate() {
                    let parent_axis = if compact && parent.layout.compact == Compact::Stack {
                        Axis::Vertical
                    } else {
                        parent.layout.axis
                    };
                    if child.layout.size == SizeRule::AtLeast(Measure::FilterFieldMinWidth) {
                        assert_eq!(
                            placed_layout(parent, index, compact).size,
                            if compact && parent.layout.compact == Compact::Stack {
                                SizeRule::Intrinsic
                            } else {
                                child.layout.size
                            },
                            "{section} width {width}: {}",
                            child.id,
                        );
                    }
                    let measure = match placed_layout(parent, index, compact).size {
                        SizeRule::AtLeast(m) | SizeRule::AtMost(m) | SizeRule::Metric(m) => m,
                        _ => continue,
                    };
                    if !frames.iter().any(|frame| frame.id == child.id) {
                        continue;
                    }
                    let Some(axis) = measure.axis() else {
                        eprintln!("axis-free size limit: {measure:?} on {}", child.id);
                        continue;
                    };
                    if axis != parent_axis {
                        mismatches.push(format!("{section} width {width}: {} {measure:?} {axis:?}, parent {} {parent_axis:?}", child.id, parent.id));
                    }
                }
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
