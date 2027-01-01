// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: a row breaks its line where the core lets it, with the long words of German and French.

use tessera_i18n::Localizer;
use tessera_i18n::ids::UI_LAYOUTS_IN_USE_IN;
use tessera_ui::toolkit::component::{Look, NodeKind, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, stack_width};
use tessera_ui::{Design, Platform};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::sweep;
use tessera_ui_windows::{WinUiProfile, WinUiTranslation};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::{
    UIA_SliderControlTypeId, UIA_SpinnerControlTypeId, UIA_TextControlTypeId,
};

use crate::common;
use crate::common::uia::{dip, live_window};
use crate::winui_row_lines::{close, named, open_page, page, placed, settled};

/// `part` with every id under `from` moved under `to`: a node stands one segment below its parent.
fn moved(part: &TreeNode, from: &NodeId, to: &NodeId) -> TreeNode {
    let at = |id: &NodeId| id.moved(from, to).unwrap_or_else(|| id.clone());
    let mut node = part.clone();
    node.id = at(&part.id);
    node.described_by = part.described_by.iter().map(at).collect();
    node.choices = part.choices.iter().map(at).collect();
    node.children = part
        .children
        .iter()
        .map(|child| moved(child, from, to))
        .collect();
    node
}

/// The rows `wanted` of the pages the core declares, one of each kind, each alone in the part that
/// holds it.
fn held(wanted: impl Fn(&TreeNode) -> bool) -> Vec<TreeNode> {
    let mut rows: Vec<TreeNode> = Vec::new();
    for page in sweep::<WinUiProfile>(Platform::Windows) {
        for holder in page.tree.nodes() {
            for row in holder.children.iter().filter(|row| wanted(row)) {
                let known = rows.iter().any(|held| {
                    let held = &held.children[0];
                    held.look == row.look && held.text.is_some() == row.text.is_some()
                });
                if !known {
                    let mut holder = holder.clone();
                    holder.children = vec![row.clone()];
                    let place = page().child("held");
                    rows.push(moved(&holder, &holder.id, &place));
                }
            }
        }
    }
    rows
}

fn page_of(part: TreeNode) -> Tree {
    Tree::of(TreeNode::new(page(), NodeKind::Page).with_child(part))
}

const fn middle(rect: RECT) -> i32 {
    (rect.top + rect.bottom) / 2
}

/// The line that says where a layout is in use takes as many lines as it needs, inside its row.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_places_of_a_layout_in_use_wrap_in_its_row() {
    let _live = live_window();
    let cycle =
        held(|row| row.look == Look::CycleRow && row.nodes().any(|node| node.id == in_use(row)));
    let [cycle] = <[TreeNode; 1]>::try_from(cycle).expect("one list holds the cycle");
    let row = cycle.children[0].clone();
    let ids = [
        row.id.clone(),
        row.id.child("copy").child("name"),
        in_use(&row),
    ];
    for (locale, place) in [
        ("de", "Arbeitsbereich für Dokumentation"),
        ("fr", "Espace de travail pour la documentation"),
    ] {
        let places: Vec<_> = (1..=9).map(|count| format!("{place} {count}")).collect();
        let mut cycle = cycle.clone();
        let copy = cycle.children[0]
            .children
            .iter_mut()
            .find(|part| part.id == row.id.child("copy"))
            .expect("the row holds its texts");
        let line = copy
            .children
            .iter_mut()
            .find(|line| line.id == in_use(&row))
            .expect("the row says where the layout is in use");
        line.text =
            Some(TextRef::new(UI_LAYOUTS_IN_USE_IN).arg("areas", TextArg::Data(places.join(", "))));
        for compact in [false, true] {
            let _area = compact.then(common::work_area::narrow_work_area);
            let (_owner, window) = open_page(locale, page_of(cycle.clone()));
            let [row, name, places] =
                settled(window, "the row of the layout", |seen| placed(seen, &ids));
            let case = format!(
                "{locale}, compact {compact}: row {row:?}, name {name:?}, places {places:?}"
            );
            assert!(places.right <= row.right, "the line leaves its row, {case}");
            assert!(
                places.top >= name.bottom && places.bottom <= row.bottom,
                "the line does not stand under the name in its row, {case}"
            );
            assert!(
                places.bottom - places.top > (name.bottom - name.top) * 3 / 2,
                "the line does not wrap, {case}"
            );
            close(window);
        }
    }
}

fn in_use(row: &TreeNode) -> NodeId {
    row.id.child("copy").child("in-use")
}

/// The link of the Movement card goes under the keys when it does not fit beside their
/// combination. The label does not count: it stands over the keys before the link moves. The
/// combination stays on one line.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_link_goes_under_the_keys_when_their_line_is_full() {
    const LONG_LABEL: &str = "Modifikatortaste zum Ziehen und Verschieben der Fenster";
    let _live = live_window();
    let [card] =
        <[TreeNode; 1]>::try_from(held(|row| row.id.to_string().ends_with("drag-modifier")))
            .expect("one card holds the keys");
    let header = card.children[0].clone();
    let keys = header.id.child("keys");
    let link = header.id.child("shortcuts");
    let ids = [header.id.clone(), keys.clone(), link.clone()];
    for (locale, label, words, compact, under) in [
        ("de", None, None, false, false),
        ("fr", None, None, false, false),
        ("de", Some(LONG_LABEL), Some("Mehr"), true, false),
        (
            "de",
            None,
            Some("Alle Tastenkürzel ansehen und gleich ändern"),
            true,
            true,
        ),
        (
            "fr",
            None,
            Some("Voir et modifier tous les raccourcis du clavier"),
            true,
            true,
        ),
    ] {
        let mut card = card.clone();
        for part in &mut card.children[0].children {
            if part.id == link
                && let Some(words) = words
            {
                part.text = Some(TextRef::verbatim(words));
            } else if part.id == keys
                && let Some(label) = label
            {
                part.children[0].text = Some(TextRef::verbatim(label));
            }
        }
        // The label leads the keys.
        let caps: Vec<_> = header
            .children
            .iter()
            .filter(|part| part.id == keys)
            .flat_map(|keys| &keys.children[1..])
            .map(|cap| cap.id.to_string())
            .collect();
        let _area = compact.then(common::work_area::narrow_work_area);
        let (_owner, window) = open_page(locale, page_of(card));
        let ([row, keys, link], caps) = settled(window, "the keys and the link", |seen| {
            let caps: Vec<RECT> = seen
                .iter()
                .filter(|part| caps.contains(&part.id))
                .map(|part| part.rect)
                .collect();
            Some((placed(seen, &ids)?, caps))
        });
        let case = format!(
            "{locale}, compact {compact}: row {row:?}, keys {keys:?}, link {link:?}, caps {caps:?}"
        );
        assert!(
            caps.len() > 1
                && caps.iter().all(|cap| {
                    dip(window, (middle(*cap) - middle(caps[0])).abs()) <= 2.0
                        && cap.right <= row.right
                }),
            "the keys do not stand on one line in their row, {case}"
        );
        assert!(link.right <= row.right, "the link leaves its row, {case}");
        if under {
            assert!(
                link.top >= keys.bottom && link.bottom <= row.bottom,
                "the link does not stand under the keys, {case}"
            );
        } else {
            assert!(
                link.top < keys.bottom
                    && link.bottom > keys.top
                    && caps.iter().all(|cap| cap.right <= link.left),
                "the link does not stand beside the keys, {case}"
            );
        }
        close(window);
    }
}

/// The box of a side of the screen fills the width of its row in the wide window, as its label
/// stands over it.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_box_of_a_side_fills_its_row() {
    let _live = live_window();
    // The Spacing page shapes the row of a knob so when it sets each side apart.
    let mut field = held(|row| {
        row.look == Look::FormRow && stack_width(row, &WinUiTranslation::default()).is_some()
    })
    .remove(0);
    let row = &mut field.children[0];
    row.look = Look::Plain;
    row.layout.axis = Axis::Vertical;
    row.layout.align = Align::Stretch;
    row.children.retain(|part| part.kind == NodeKind::Number);
    let number = row.children.first_mut().expect("the row holds a number");
    number.box_only = true;
    number.described_by.clear();
    number.layout.size = SizeRule::Fill;
    let id = row.id.clone();
    let (_owner, window) = open_page("de", page_of(field));
    let [row, number] = settled(window, "the box in its row", |seen| {
        let number = seen
            .iter()
            .find(|part| part.kind == UIA_SpinnerControlTypeId)?
            .rect;
        let [row] = placed(seen, &[id.clone()])?;
        Some([row, number])
    });
    let (wide, inner) = (row.right - row.left, number.right - number.left);
    assert!(
        inner * 4 > wide * 3 && number.right <= row.right,
        "the box {number:?} does not fill its row {row:?}"
    );
    close(window);
}

/// Every kind of row that the core lets wrap keeps its parts inside it and apart.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_parts_of_a_row_that_wraps_stay_in_it() {
    let _live = live_window();
    let rows = held(|row| {
        row.kind == NodeKind::ListRow && (row.layout.wrap || row.layout.compact == Compact::Wrap)
    });
    assert!(rows.len() > 1, "the pages hold more than one kind of row");
    for holder in rows {
        let row = holder.children[0].id.to_string();
        let parts: Vec<_> = holder.children[0]
            .children
            .iter()
            .map(|part| part.id.to_string())
            .collect();
        for locale in ["de", "fr"] {
            for compact in [false, true] {
                let _area = compact.then(common::work_area::narrow_work_area);
                let (_owner, window) = open_page(locale, page_of(holder.clone()));
                let (bounds, inner) = settled(window, "the parts of the row", |seen| {
                    let bounds = seen.iter().find(|part| part.id == row)?.rect;
                    let inner: Vec<(String, RECT)> = seen
                        .iter()
                        .filter(|part| {
                            part.id != row
                                && part.id.starts_with(&row)
                                && part.rect.right > part.rect.left
                        })
                        .map(|part| (part.id.clone(), part.rect))
                        .collect();
                    (bounds.right > bounds.left).then_some((bounds, inner))
                });
                let case = format!("{locale}, compact {compact}: row {bounds:?}, parts {inner:?}");
                assert!(
                    inner
                        .iter()
                        .all(|(_, part)| part.left >= bounds.left && part.right <= bounds.right),
                    "a part leaves its row, {case}"
                );
                let beside: Vec<RECT> = inner
                    .iter()
                    .filter(|(id, _)| parts.contains(id))
                    .map(|(_, part)| *part)
                    .collect();
                for (index, a) in beside.iter().enumerate() {
                    for b in &beside[index + 1..] {
                        assert!(
                            a.right <= b.left
                                || b.right <= a.left
                                || a.bottom <= b.top
                                || b.bottom <= a.top,
                            "a part covers the other, {case}"
                        );
                    }
                }
                close(window);
            }
        }
    }
}

/// The knob of a row stands beside its title, and under it in a row narrower than the width the
/// core gives, in a wide window too. The unit stays beside the knob.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_knob_goes_under_the_title_of_a_narrow_row() {
    let _live = live_window();
    let table = WinUiTranslation::default();
    let [card] = <[TreeNode; 1]>::try_from(held(|row| {
        row.look == Look::FormRow && stack_width(row, &table).is_some()
    }))
    .expect("one kind of row in a card holds a knob");
    let least = stack_width(&card.children[0], &table).expect("the row gives its width");
    let title = card.children[0].text.clone().expect("the row has a title");
    // Half of the page is wide enough for the title beside the knob without its box, and less than
    // the core asks for.
    let columns = page().child("columns");
    let narrow =
        TreeNode::new(columns.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_children([0, 1].map(|column| {
                TreeNode::new(columns.keyed("column", column.to_string()), NodeKind::Group)
                    .with_layout(LayoutSpec {
                        size: SizeRule::Fill,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_children((column == 0).then(|| {
                        moved(&card, &card.id, &columns.keyed("column", "0").child("held"))
                    }))
            }));
    for locale in ["de", "fr"] {
        let words = title.resolve(&Localizer::with_locale(locale));
        for (part, compact, under) in [
            (&card, false, false),
            (&narrow, false, true),
            (&card, true, true),
        ] {
            let row = part
                .nodes()
                .find(|node| node.look == Look::FormRow)
                .expect("the part holds the row")
                .id
                .clone();
            let _area = compact.then(common::work_area::narrow_work_area);
            let (_owner, window) = open_page(locale, page_of(part.clone()));
            let [title, knob, row, unit] = settled(window, "the title and the knob", |seen| {
                let knob = seen
                    .iter()
                    .find(|part| part.kind == UIA_SliderControlTypeId)?
                    .rect;
                let [row, unit] = placed(seen, &[row.clone(), row.child("unit")])?;
                Some([named(seen, UIA_TextControlTypeId, &words)?, knob, row, unit])
            });
            let case = format!(
                "{locale}, compact {compact}, under {under}: title {title:?}, knob {knob:?}, \
                 row {row:?}, unit {unit:?}, least {least}"
            );
            assert_eq!(
                dip(window, row.right - row.left) < f64::from(least),
                under,
                "the row has another width than the case needs, {case}"
            );
            if under {
                // Beside a title with a long help text the knob can start under the title too.
                assert!(
                    knob.top >= title.bottom && knob.left < row.left + (row.right - row.left) / 4,
                    "the knob is not under, {case}"
                );
            } else {
                assert!(
                    knob.left >= title.right && knob.top < title.bottom,
                    "the knob is not beside, {case}"
                );
            }
            assert!(
                unit.left >= knob.right && unit.top < knob.bottom && unit.bottom > knob.top,
                "the unit leaves the line of the knob, {case}"
            );
            close(window);
        }
    }
}

/// The keys of a shortcut stand the gap of their row under its name in the compact window.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_keys_stand_the_gap_of_their_row_under_its_name() {
    let _live = live_window();
    let drawn = DrawnValues::for_design(Design::Windows);
    let gap = drawn
        .look_box(Look::ShortcutRow)
        .and_then(|look| look.gap)
        .expect("the row of a shortcut has a gap of its own");
    let [list] = <[TreeNode; 1]>::try_from(held(|row| row.look == Look::ShortcutRow))
        .expect("one list holds the shortcuts");
    let row = &list.children[0];
    let name = row.text.clone().expect("the row has a name");
    let controls = row.id.child("controls").to_string();
    for locale in ["de", "fr"] {
        let words = name.resolve(&Localizer::with_locale(locale));
        let _area = common::work_area::narrow_work_area();
        let (_owner, window) = open_page(locale, page_of(list.clone()));
        let [name, keys] = settled(window, "the name and the keys", |seen| {
            let keys = seen
                .iter()
                .filter(|part| part.id.starts_with(&controls) && part.rect.right > part.rect.left)
                .min_by_key(|part| part.rect.top)?
                .rect;
            Some([named(seen, UIA_TextControlTypeId, &words)?, keys])
        });
        let space = dip(window, keys.top - name.bottom);
        assert!(
            (space - f64::from(gap)).abs() <= 1.5,
            "{locale}: {space} px between the name {name:?} and the keys {keys:?}, not {gap}"
        );
        close(window);
    }
}
