// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the narrow window (430 px, English) against the measured prototype: no page
//! lays out wider than the viewport.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::TestTable;
use tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model;

const NARROW: u32 = 430;
/// The room the pages are laid out in; the measurements are of `NARROW`.
const ROOM: u32 = NARROW;
/// The pages that overflowed the narrow window, with the name the measurements give them.
const PAGES: [(&str, SectionId); 4] = [
    ("keys", SectionId::Shortcuts),
    ("mouse", SectionId::Mouse),
    ("look", SectionId::Spacing),
    ("rules", SectionId::Rules),
];
const SYSTEMS: [&str; 5] = ["gnome", "kde", "macos", "windows", "xfce"];

struct Narrow;

impl Profile for Narrow {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn model() -> PreferencesModel {
    let en = Localizer::with_locale("en");
    let mut model = macos_preferences_model(&en);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_mode = tessera_settings::McpMode::Control;
    // The tool boxes are drawn only while the reader chose the tools.
    model.general.mcp_allowed_tools = model
        .general
        .mcp_tools
        .iter()
        .map(|tool| tool.name.clone())
        .collect::<Vec<_>>()
        .into();
    model
}

fn tree_of(section: SectionId) -> Tree {
    let mut ui = UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    ui.preferences = model();
    let snapshot = PreferencesDraft::from_model(ui);
    SettingsState::<Narrow>::new(
        content(),
        section,
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

/// The measured page: `(text, width, height)` of every text node the prototype drew at 430 px
/// in `system`, kept in `narrow_430.jsonl` (one line per system and page).
fn measured(system: &str, page: &str) -> Vec<(String, u32, u32)> {
    let line = include_str!("narrow_430.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("a JSON line"))
        .find(|json| json["sistema"] == system && json["pagina"] == page)
        .unwrap_or_else(|| panic!("{system} {page} is measured"));
    assert_eq!(line["largura"], NARROW);
    line["textos"]
        .as_array()
        .expect("textos")
        .iter()
        .map(|node| {
            (
                node["texto"].as_str().unwrap_or_default().to_owned(),
                node["largura"].as_f64().unwrap_or_default().ceil() as u32,
                node["altura"].as_f64().unwrap_or_default().ceil() as u32,
            )
        })
        .collect()
}

#[test]
fn no_narrow_page_is_wider_than_the_viewport() {
    let en = Localizer::with_locale("en");
    for (page, section) in PAGES {
        let tree = tree_of(section);
        for system in SYSTEMS {
            let texts = measured(system, page);
            let wanted = std::cell::RefCell::new(std::collections::BTreeMap::new());
            let frames = solve(
                &tree,
                &TestTable,
                Viewport {
                    size: Size {
                        width: ROOM,
                        height: 20_000,
                    },
                    compact: true,
                },
                Direction::Ltr,
                &DrawnValues::DEFAULT,
                |node: &TreeNode, limit| {
                    // A switch takes its native size; its `text` is only an accessible name.
                    if node.kind == NodeKind::Switch {
                        return Size {
                            width: 32,
                            height: 24,
                        };
                    }
                    // Number nodes use `text` as an accessible name; the native control draws
                    // the value, while its titled row draws the label.
                    let shown = if node.kind == NodeKind::Number {
                        String::new()
                    } else {
                        node.text
                            .as_ref()
                            .map(|text| text.resolve(&en))
                            .unwrap_or_default()
                    };
                    let head: String = shown.chars().take(60).collect();
                    texts
                        .iter()
                        .find(|(text, ..)| !head.is_empty() && text.starts_with(head.as_str()))
                        .map_or(
                            Size {
                                width: limit,
                                height: 20,
                            },
                            |&(_, width, height)| {
                                if height <= 24 {
                                    wanted.borrow_mut().insert(node.id.clone(), width);
                                }
                                Size { width, height }
                            },
                        )
                },
            );
            for frame in &frames {
                if let Some(width) = wanted.borrow().get(&frame.id) {
                    assert!(
                        frame.rect.width + 8 >= *width,
                        "{system} {page}: {} is given {} but its one-line text is {width} wide",
                        frame.id,
                        frame.rect.width
                    );
                }
                assert!(
                    frame.rect.x + frame.rect.width <= ROOM,
                    "{system} {page}: {} ends at {} of {ROOM}",
                    frame.id,
                    frame.rect.x + frame.rect.width
                );
            }
        }
    }
}
