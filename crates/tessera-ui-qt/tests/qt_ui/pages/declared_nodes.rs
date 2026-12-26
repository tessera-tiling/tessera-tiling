// SPDX-License-Identifier: GPL-3.0-or-later
//! Every text the core declares on a page is drawn by the window: a row, a button or a note the
//! QML does not reach at the place the tree holds it is a fault, whatever the page. No text and no
//! control covers another one or leaves its row, and the pointer reaches every
//! level of a permission and every button of a line at its middle.

use super::areas_common;
use crate::support;
use crate::support::fixtures::{OpenWindow, change_language};
use std::collections::BTreeSet;
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, TreeNode};

/// `text` as it is compared: without isolation marks and the colon of a form label.
fn compared(text: &str) -> String {
    areas_common::plain(text)
        .trim_end_matches([':', ' '])
        .replace(['\n', '\t'], " ")
}

/// The nodes under `node` the reader sees now: a closed fold hides its body.
fn shown<'a>(node: &'a TreeNode, out: &mut Vec<&'a TreeNode>) {
    out.push(node);
    if node.kind == NodeKind::Fold && node.state != NodeState::Checked(true) {
        return;
    }
    for child in &node.children {
        shown(child, out);
    }
}

/// The ends of the ids whose text no item paints as it stands: the name a reader hears for a
/// picture or a control beside its own label, a sentence drawn joined to the one before it, and the
/// note drawn as rich text. The name of an area card (`card:<area>`) is spoken too.
const NOT_PAINTED: [&str; 10] = [
    "/diagram",
    "/spacing-preview",
    "/thumbnail",
    "/controls/recorder",
    "/small-windows/threshold",
    "/says/select",
    "/board",
    "/layout",
    "/areas/hint/more",
    "/group:hidden/hint",
];

/// The nodes of the page shown whose text no visible item draws, as `id: text`.
fn undrawn(open: &OpenWindow, dump: &str) -> Vec<String> {
    let app = open.app();
    let controller = app.controller();
    let page = controller.page().expect("a page is shown");
    let mut nodes = Vec::new();
    shown(page.tree().root(), &mut nodes);
    let drawn: BTreeSet<String> = dump
        .lines()
        .filter_map(|line| line.split('\t').nth(7))
        .map(compared)
        .collect();
    let factory = app.factory();
    nodes
        .into_iter()
        .filter_map(|node| {
            let id = node.id.to_string();
            let area_card = id
                .rsplit('/')
                .next()
                .is_some_and(|last| last.starts_with("card:"));
            if area_card || NOT_PAINTED.iter().any(|end| id.ends_with(end)) {
                return None;
            }
            let text = compared(factory.record(&node.id)?.text.as_deref()?);
            (!text.is_empty() && !drawn.contains(&text)).then(|| format!("{id}: {text}"))
        })
        .collect()
}

/// What the window draws: a text, a control, or a container of them.
struct Drawn<'a> {
    kind: &'a str,
    name: &'a str,
    text: &'a str,
    frame: [f64; 4],
    /// The positions of the items that hold this one, the outermost first.
    holders: Vec<usize>,
}

impl Drawn<'_> {
    fn is_control(&self) -> bool {
        const KINDS: [&str; 7] = [
            "Button",
            "Switch",
            "Check",
            "TextField",
            "ComboBox",
            "SpinBox",
            "Stepper",
        ];
        KINDS.iter().any(|kind| self.kind.contains(kind)) && !self.kind.contains("ButtonPanel")
    }

    fn says(&self) -> String {
        format!(
            "{} {} `{}` {:?}",
            self.kind, self.name, self.text, self.frame
        )
    }
}

fn drawn(dump: &str) -> Vec<Drawn<'_>> {
    let mut items: Vec<Drawn<'_>> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for line in dump.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let number = |at: usize| {
            fields[at]
                .parse::<f64>()
                .expect("a number of the tree dump")
        };
        open.truncate(fields[0].parse().expect("the depth of an item"));
        items.push(Drawn {
            kind: fields[1],
            name: fields[2],
            text: fields[7].trim(),
            frame: [number(3), number(4), number(5), number(6)],
            holders: open.clone(),
        });
        open.push(items.len() - 1);
    }
    items
}

/// The texts and controls that share more than an edge with one outside their own family, and the
/// ones that leave the row they stand in.
fn misplaced(dump: &str) -> Vec<String> {
    /// The edge two items may share, and a row may miss.
    const EDGE: f64 = 2.0;
    let items = drawn(dump);
    let of_texts: BTreeSet<usize> = items
        .iter()
        .filter(|item| !item.text.is_empty())
        .flat_map(|item| item.holders.iter().copied())
        .collect();
    let seen: Vec<usize> = (0..items.len())
        .filter(|at| {
            let item = &items[*at];
            let [_, _, w, h] = item.frame;
            w > EDGE
                && h > EDGE
                && (item.is_control() || !item.text.is_empty() && !of_texts.contains(at))
        })
        .collect();
    let mut faults = Vec::new();
    for (place, one) in seen.iter().enumerate() {
        let item = &items[*one];
        let [x, y, w, h] = item.frame;
        for other in &seen[..place] {
            let [left, top, wide, high] = items[*other].frame;
            // What one control holds (the box and the buttons of a number) is its own to place, and
            // the keycaps of a shortcut lie over the recorder that takes the next one. The hint of
            // the filter lies in its empty field.
            let family = item.holders.contains(other)
                || (item.name, items[*other].name)
                    == ("shortcuts-filter-title", "shortcuts-filter")
                || item.holders.iter().any(|at| {
                    (items[*at].is_control() || items[*at].name.starts_with("shortcuts-keycaps-"))
                        && items[*other].holders.contains(at)
                });
            if !family
                && (x + w).min(left + wide) - x.max(left) > EDGE
                && (y + h).min(top + high) - y.max(top) > EDGE
            {
                let ancestry = |item: &Drawn<'_>| {
                    item.holders
                        .iter()
                        .map(|at| items[*at].says())
                        .collect::<Vec<_>>()
                        .join(" > ")
                };
                faults.push(format!(
                    "{} covers {}\n  first ancestry: {}\n  second ancestry: {}",
                    item.says(),
                    items[*other].says(),
                    ancestry(item),
                    ancestry(&items[*other])
                ));
            }
        }
        let row = item
            .holders
            .iter()
            .rev()
            .map(|at| &items[*at])
            .find(|holder| {
                (holder.name.starts_with("settings-row-")
                    || holder.name.starts_with("settings-line-"))
                    && !holder.name.ends_with("-controls")
            });
        if let Some(row) = row {
            let [left, top, wide, high] = row.frame;
            if x < left - EDGE
                || y < top - EDGE
                || x + w > left + wide + EDGE
                || y + h > top + high + EDGE
            {
                faults.push(format!("{} leaves {}", item.says(), row.says()));
            }
        }
    }
    faults
}

/// The levels of a permission and the buttons of a line the pointer does not reach at their middle.
fn unreached(open: &OpenWindow, dump: &str) -> Vec<String> {
    let app = open.app();
    let declared = app
        .controller()
        .page()
        .expect("a page is shown")
        .tree()
        .nodes()
        .filter(|node| node.look == Look::Levels)
        .map(|node| node.children.len())
        .sum::<usize>();
    let named = |part: &str| -> Vec<String> {
        drawn(dump)
            .into_iter()
            .filter(|item| item.is_control() && item.name.contains(part))
            .map(|item| item.name.to_owned())
            .collect()
    };
    let levels = named("/level:");
    let mut faults = Vec::new();
    if levels.len() != declared {
        faults.push(format!("{} of {declared} levels are drawn", levels.len()));
    }
    let of_head = [
        "rules-new",
        "shortcuts-cheat-sheet",
        "shortcuts-copy-markdown",
    ];
    let others = ["settings-action-"]
        .into_iter()
        .chain(of_head)
        .flat_map(named);
    let buttons: Vec<String> = levels.into_iter().chain(others).collect();
    for button in &buttons {
        // The offscreen platform has no theme to turn hover on.
        assert!(open.root.set_text(button, "hoverEnabled", "true"));
        assert!(open.root.point_at(button, false));
        // A button that is off takes no pointer.
        let reached = || {
            open.root.text_of(button, "hovered").as_deref() == Some("true")
                || open.root.text_of(button, "enabled").as_deref() == Some("false")
        };
        if !(0..5).any(|_| {
            reached() || {
                support::settle();
                false
            }
        }) {
            faults.push(format!("the pointer does not reach {button}"));
        }
    }
    if !buttons.is_empty() {
        // Leave the hovered control so a tooltip cannot linger into the next width or page check.
        assert!(open.root.leave_pointer());
        assert!(support::until(|| {
            buttons
                .iter()
                .all(|button| open.root.text_of(button, "hovered").as_deref() != Some("true"))
        }));
        support::settle();
    }
    faults
}

/// Checks the page shown at the width the window opens with, on a small screen and at the least
/// width; the faults of all.
pub(super) fn faults_at_each_width(open: &OpenWindow) -> Vec<String> {
    let mut faults = Vec::new();
    for width in ["1120", "640", "430"] {
        assert!(open.root.set_text("preferences", "fixedWidth", width));
        support::settle();
        // Delegates come late on a busy host: only what stays wrong is a fault.
        let last = std::cell::RefCell::default();
        support::until(|| {
            let dump = open.root.tree_dump().expect("the window's tree");
            let missing = undrawn(open, &dump);
            let missing = missing.into_iter().map(|text| format!("not drawn: {text}"));
            let found: Vec<String> = missing.chain(misplaced(&dump)).collect();
            let right = found.is_empty();
            last.replace((dump, found));
            right
        });
        let (dump, found) = last.into_inner();
        let of_width = found.into_iter().chain(unreached(open, &dump));
        faults.extend(of_width.map(|fault| format!("{width} px: {fault}")));
    }
    faults
}

crate::support::qt_tests! {
    fn every_text_the_core_declares_is_drawn_on_every_page() {
        let open = OpenWindow::builder()
            .model(areas_common::model())
            .edit(|model| model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS].into_iter().collect())
            .windows(areas_common::windows())
            .open();
        check_pages(&open, &[]);
    }
}

pub(super) fn check_pages(open: &OpenWindow, expected: &[SectionId]) {
    let pages = open.state.pages();
    assert!(!pages.is_empty());
    for section in expected {
        assert!(
            pages.iter().any(|page| page.section == *section),
            "{section:?}"
        );
    }
    assert!(open.root.set_text("preferences", "compactWidth", "680"));
    // Tall enough for a list to build every delegate.
    assert!(open.root.set_text("preferences", "openHeight", "6000"));
    let mut faults = Vec::new();
    for locale in ["en", "de"] {
        change_language(&open.services, &(open.services.snapshot)(), locale);
        for page in &pages {
            open.show(page.section);
            assert!(
                open.app()
                    .controller()
                    .page()
                    .unwrap()
                    .tree()
                    .nodes()
                    .any(|node| node.text.is_some())
            );
            faults.extend(
                faults_at_each_width(open)
                    .into_iter()
                    .map(|fault| format!("{locale}, {:?}: {fault}", page.section)),
            );
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
