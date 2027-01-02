// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows the prototype draws in a list (`.list`) and the lines between them, on the pages
//! that draw their own groups (Areas, Layouts, Rules): each row and each separator lies in
//! a card, as the parity gate reads the window's tree.

use super::areas_common;
use crate::support;
use crate::support::fixtures::{OpenWindow, PANEL};
use tessera_ui::SectionId;
use tessera_ui_qt::platform::shim::Root;

/// One visible item of the window's tree.
struct Node {
    depth: usize,
    class: String,
    name: String,
    width: f64,
}

/// The visible items of `root`, depth first.
fn nodes(root: Root) -> Vec<Node> {
    let dump = root.tree_dump().expect("the window's tree");
    dump.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            Some(Node {
                depth: fields.first()?.parse().ok()?,
                class: (*fields.get(1)?).to_owned(),
                name: (*fields.get(2)?).to_owned(),
                width: fields.get(5)?.parse().ok()?,
            })
        })
        .collect()
}

/// Whether `node` is a card as the parity gate reads it: a card class or a settings block.
fn is_card(node: &Node) -> bool {
    node.class.contains("Card")
        || node
            .name
            .strip_prefix("settings-block-")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The positions of the items that hold the item at `index`, nearest first.
fn ancestors(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> + '_ {
    let mut depth = nodes[index].depth;
    (0..index).rev().filter(move |&i| {
        let holds = nodes[i].depth < depth;
        if holds {
            depth = nodes[i].depth;
        }
        holds
    })
}

fn in_card(nodes: &[Node], index: usize) -> bool {
    ancestors(nodes, index).any(|i| is_card(&nodes[i]))
}

/// Checks the rows named with `rows` (a name or a name prefix ending in `-`) and every
/// separator under `scope` (the whole window when `None`); the faults, one per line.
fn faults(root: Root, scope: Option<&str>, rows: &[&str]) -> Vec<String> {
    let nodes = nodes(root);
    let inside = |index: usize| match scope {
        None => true,
        Some(scope) => ancestors(&nodes, index).any(|i| nodes[i].name == scope),
    };
    let mut faults = Vec::new();
    for row in rows {
        let hits: Vec<usize> = (0..nodes.len())
            .filter(|&i| {
                let name = &nodes[i].name;
                if row.ends_with('-') {
                    name.starts_with(row)
                } else {
                    name == row
                }
            })
            .collect();
        if hits.is_empty() {
            faults.push(format!("no row named {row}"));
        }
        for i in hits.into_iter().filter(|&i| !in_card(&nodes, i)) {
            faults.push(format!("row {} lies outside a card", nodes[i].name));
        }
    }
    for (i, node) in nodes.iter().enumerate() {
        if node.class.contains("Separator") && node.width > 8.0 && inside(i) && !in_card(&nodes, i)
        {
            faults.push(format!("separator {} lies outside a card", node.class));
        }
    }
    faults
}

/// A window open on `section`, its panel loaded.
fn shown(section: SectionId, panel: &str) -> OpenWindow {
    let open = OpenWindow::open();
    open.show(section);
    assert!(
        support::until(|| open
            .panel()
            .is_some_and(|type_name| type_name.contains(panel))),
        "the {section:?} page never loaded"
    );
    support::settle();
    open
}

crate::support::qt_tests! {
    fn areas_rows_and_separators_lie_in_cards() {
        let open = OpenWindow::builder()
            .model(areas_common::model())
            .windows(areas_common::windows())
            .open();
        open.show(SectionId::Session);
        assert!(
            support::until(|| open.panel().is_some_and(|type_name| type_name.contains("AreasPanel"))),
            "the Areas page never loaded"
        );
        support::settle();
        let faults = faults(open.root, Some(PANEL), &["areas-follow-"]);
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    fn layouts_rows_and_separators_lie_in_cards() {
        let open = shown(SectionId::Layouts, "LayoutGalleryPanel");
        let limit = open.row("layouts.min-width");
        let faults = faults(
            open.root,
            Some(PANEL),
            &["layouts-switch-", &limit, "layouts-custom-folder"],
        );
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    fn rules_rows_and_separators_lie_in_cards() {
        let open = shown(SectionId::Rules, "RulesPagePanel");
        let faults = faults(open.root, Some(PANEL), &["rules-small-windows"]);
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// The design leaves a form list unpainted (`.list.form`: transparent, no shadow).
    fn the_application_lists_paint_no_card() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        support::settle();
        let nodes = nodes(open.root);
        let is_block = |node: &Node| node.name.starts_with("settings-block-");
        assert!(nodes.iter().any(is_block), "the page shows no list");
        let painted = (0..nodes.len())
            .filter(|&i| nodes[i].class.starts_with("CardSegment"))
            .filter(|&i| ancestors(&nodes, i).any(|parent| is_block(&nodes[parent])))
            .count();
        assert_eq!(painted, 0, "lists that paint a card");
    }

    fn tree_dump_reports_a_rendered_font_size_for_text() {
        let open = shown(SectionId::Rules, "RulesPagePanel");
        let dump = open.root.tree_dump().expect("the window's tree");
        let mut labels = 0;
        let mut missing = Vec::new();
        for line in dump.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            assert!(fields.len() == 19, "the dump is 19 columns (iconLoaded 14, text extent 15 to 17, accessible name 18)");
            let name: serde_json::Value = serde_json::from_str(fields[18]).expect("accessible name JSON");
            assert!(name.is_string() || name.is_null(), "a name is measured text or unavailable");
            let is_text = fields
                .get(1)
                .is_some_and(|class| class.contains("Label") || class.contains("Text"));
            if !is_text || fields.get(7).unwrap_or(&"").trim_end_matches(':').is_empty() {
                continue;
            }
            labels += 1;
            if fields.get(10).unwrap_or(&"").parse::<f64>().unwrap_or(0.0) <= 0.0 && missing.len() < 5 {
                missing.push(format!("{} {}", fields[1], fields[2]));
            }
        }
        assert!(labels > 0, "the Rules page shows no label text");
        assert!(missing.is_empty(), "the dump names no font size for {}", missing.join(", "));
    }
    fn tree_dump_reports_where_a_text_is_drawn_and_how_wide_it_is() {
        let open = shown(SectionId::Rules, "RulesPagePanel");
        let dump = open.root.tree_dump().expect("the window's tree");
        let mut texts = 0;
        for line in dump.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            let number = |column: usize| fields[column].parse::<f64>().ok();
            let [Some(x), Some(drawn), Some(need)] = [15, 16, 17].map(number) else {
                continue;
            };
            let (left, width) = (number(3).expect("x"), number(5).expect("width"));
            if fields[7].is_empty() || width <= 0.0 {
                continue;
            }
            texts += 1;
            assert!(
                x >= left - 0.5 && x + drawn <= left + width + 0.5 && need > 0.0,
                "a text outside its item: {line}"
            );
        }
        assert!(texts > 0, "the Rules page tells the extent of no text");
    }
    fn tree_dump_reports_foreground_and_fill_as_rgba() {
        let open = shown(SectionId::Rules, "RulesPagePanel");
        let dump = open.root.tree_dump().expect("the window's tree");
        let rgba = |field: &str| {
            field
                .split(',')
                .map(|c| c.parse::<f64>())
                .collect::<Result<Vec<_>, _>>()
                .is_ok_and(|channels| {
                    channels.len() == 4 && channels.iter().all(|c| (0.0..=255.0).contains(c))
                })
        };
        let mut labels = 0;
        let mut fills = 0;
        let mut accents = 0;
        let mut bad = Vec::new();
        for line in dump.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            for (index, name) in [(11, "foreground"), (12, "fill")] {
                if fields.get(index).is_some_and(|f| !f.is_empty())
                    && !fields.get(index).is_some_and(|f| rgba(f))
                    && bad.len() < 5
                {
                    bad.push(format!("{} {} names no {name} rgba", fields[1], fields[2]));
                }
            }
            if fields
                .get(1)
                .is_some_and(|class| class.contains("Text"))
                && !fields.get(7).unwrap_or(&"").trim_end_matches(':').is_empty()
            {
                labels += 1;
                if !fields.get(11).is_some_and(|f| rgba(f)) && bad.len() < 5 {
                    bad.push(format!("text {} {} names no foreground", fields[1], fields[2]));
                }
            }
            if fields.get(1).is_some_and(|class| class.contains("Rectangle"))
                && fields.get(12).is_some_and(|f| rgba(f))
            {
                fills += 1;
            }
            // The accent button paints through its background rectangle, which the gate
            // never matches on its own: the button row itself must carry the fill.
            if fields.get(2).is_some_and(|name| *name == "rules-new") {
                if fields.get(12).is_some_and(|f| rgba(f)) {
                    accents += 1;
                } else if bad.len() < 5 {
                    bad.push(format!("accent button {} {} names no fill", fields[1], fields[2]));
                }
            }
        }
        assert!(labels > 0, "the Rules page shows no label text");
        assert!(fills > 0, "the Rules page paints no rectangle fill");
        assert!(accents > 0, "the Rules page accent button paints no fill");
        assert!(bad.is_empty(), "{}", bad.join(", "));
    }
    fn tree_dump_reports_a_corner_radius_for_rounded_items() {
        let open = shown(SectionId::Rules, "RulesPagePanel");
        let dump = open.root.tree_dump().expect("the window's tree");
        let radius = |field: &str| field.parse::<f64>().is_ok_and(|r| r >= 0.0);
        let mut rounded = 0;
        let mut accents = 0;
        let mut bad = Vec::new();
        for line in dump.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.get(13).is_some_and(|f| !f.is_empty())
                && !fields.get(13).is_some_and(|f| radius(f))
                && bad.len() < 5
            {
                bad.push(format!("{} {} names no radius", fields[1], fields[2]));
            }
            if fields.get(1).is_some_and(|class| class.contains("Rectangle"))
                && fields.get(13).is_some_and(|f| radius(f))
            {
                rounded += 1;
            }
            // The accent button paints through its background rectangle, which the gate
            // never matches on its own: the button row itself must carry the radius.
            if fields.get(2).is_some_and(|name| *name == "rules-new") {
                if fields.get(13).is_some_and(|f| radius(f)) {
                    accents += 1;
                } else if bad.len() < 5 {
                    bad.push(format!("accent button {} {} names no radius", fields[1], fields[2]));
                }
            }
        }
        assert!(rounded > 0, "the Rules page rounds no rectangle");
        assert!(accents > 0, "the Rules page accent button rounds no corner");
        assert!(bad.is_empty(), "{}", bad.join(", "));
    }

}
