// SPDX-License-Identifier: GPL-3.0-or-later
//! Native label, card and control bounds in compact windows.
use std::rc::Rc;
use std::sync::Arc;

use crate::support::fixtures::{OpenWindow, Probe};
use crate::support::{self, rerun};
use tessera_i18n::ids;
use tessera_ui::SectionId;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{
    ContributedSection, NavGroup, SectionAnchors, SectionDescriptor,
};
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::{RowsError, card_at, form_row, group_card};
use tessera_ui::preferences::pages::shell;
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Axis, Compact, LayoutSpec};
use tessera_ui::toolkit::names::Spacing;

static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "small-rows",
    title_id: ids::UI_TAB_APPLICATION,
    header_description_id: ids::UI_HEADER_DESC_APPLICATION,
    icon_name: "",
    glyph: None,
    group: NavGroup::Contributed(ids::UI_SECTION_INTEGRATION),
    anchors: SectionAnchors::Controls(&[]),
    requires: None,
    offered: |_| true,
};

static SECTIONS: [&SectionDescriptor; 1] = [&DESCRIPTOR];

const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// Set in the child run of the test.
const CHILD: &str = "TESSERA_QT_SMALL_ROWS_CHILD";

struct Page(Tree);

impl PreferencesPage for Page {
    fn section(&self) -> SectionId {
        SECTION
    }
    fn tree(&self) -> &Tree {
        &self.0
    }
    fn handle_event(&mut self, _: &NodeId, _: Edit) -> Option<Vec<PageEffect>> {
        None
    }
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
    fn session_changed(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
}

struct Section;

impl SectionContribution for Section {
    fn section(&self) -> SectionId {
        SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        let page = content.child("small-rows");
        let card = page.child("card");
        let mut rows = Vec::new();
        for key in ["first", "second"] {
            let row = card.keyed("row", key);
            let line = row.child("buttons");
            let buttons = TreeNode::new(line.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    gap: Some(Spacing::OptionColumn),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(["local", "remote"].map(|name| {
                    TreeNode::new(line.child(name), NodeKind::Button).with_text(words(name))
                }));
            let copy = ["key", "here", "there"].map(|name| {
                TreeNode::new(
                    row.child("copy").child(name),
                    if name == "key" {
                        NodeKind::Info
                    } else {
                        NodeKind::Note
                    },
                )
                .with_text(words(name))
            });
            let mut item = form_row(row, copy, [buttons]);
            item.layout.compact = Compact::Stack;
            rows.push(item);
        }
        let group = page.child("tools");
        let row = group.child("card").keyed("row", "tool");
        let mut tool = form_row(
            row.clone(),
            [
                TreeNode::new(row.child("copy").child("title"), NodeKind::Info)
                    .with_text(words("Windows")),
            ],
            [TreeNode::new(row.child("tool"), NodeKind::Switch)
                .with_state(NodeState::Checked(true))
                .with_accessible_name(words("Windows"))],
        );
        tool.layout.compact = Compact::Stack;
        let list = page.child("profiles");
        let profiles = list.child("card");
        let mut lines = Vec::new();
        for key in ["home", "work"] {
            let action = profiles.keyed("actions", key);
            lines.push(
                TreeNode::new(profiles.keyed("line", key), NodeKind::ListRow).with_text(words(key)),
            );
            lines.push(TreeNode::new(action.clone(), NodeKind::Group).with_child(
                TreeNode::new(action.child("use"), NodeKind::Button).with_text(words("Use")),
            ));
        }
        let root = TreeNode::new(page.clone(), NodeKind::Group)
            .with_child(
                TreeNode::new(page.keyed("note", "help"), NodeKind::Note)
                    .with_text(words("Help"))
                    .with_look(Look::Help),
            )
            .with_child(group_card(
                group,
                Some(TextRef::new(ids::UI_SECTION_ACTIONS)),
                vec![tool],
            ))
            .with_child(card_at(card, rows).with_look(Look::RowList))
            .with_child(
                TreeNode::new(list.clone(), NodeKind::Group)
                    .with_child(
                        TreeNode::new(list.child("heading"), NodeKind::Info)
                            .with_heading(tessera_ui::toolkit::component::HeadingLevel::Two)
                            .with_text(words("Profiles")),
                    )
                    .with_child(card_at(profiles, lines).with_look(Look::RowList)),
            );
        Ok(Box::new(Page(
            Tree::new(shell::headed(root, SECTION, &snapshot(), None)).expect("valid tree"),
        )))
    }
}

fn words(text: &str) -> TextRef {
    TextRef::verbatim(text.to_owned())
}

fn resize(open: &OpenWindow, width: &str) {
    assert!(open.root.set_text("preferences", "compactWidth", "680"));
    assert!(open.root.set_text("preferences", "fixedWidth", width));
    support::settle();
}

fn contrast(open: &OpenWindow) -> f64 {
    let dump = open.root.tree_dump().unwrap();
    let rgba = |name: &str, index: usize| {
        let line = dump
            .lines()
            .find(|line| line.split('\t').nth(2) == Some(name))
            .unwrap();
        let mut parts = line.split('\t').nth(index).unwrap().split(',');
        std::array::from_fn::<_, 4, _>(|_| parts.next().unwrap().parse::<f64>().unwrap() / 255.0)
    };
    let bg = rgba("PreferencesWindow", 12);
    let ink = rgba("settings-note-help", 11);
    let luminance = |rgb: [f64; 3]| {
        rgb.into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(c, w)| {
                w * if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })
            .sum::<f64>()
            + 0.05
    };
    let paper = luminance([bg[0], bg[1], bg[2]]);
    let text = luminance(std::array::from_fn(|i| {
        ink[i] * ink[3] + bg[i] * (1.0 - ink[3])
    }));
    paper.max(text) / paper.min(text)
}

crate::support::qt_tests! {
    fn compact_list_geometry_and_help_contrast() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::compact_list_geometry_and_help_contrast");
            assert!(rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]).success());
            return;
        }
        tessera_ui::register_sections(&SECTIONS).unwrap();
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        for width in ["640", "430"] {
            resize(&open, width);
            let rect = |name| open.root.item_rect(name).unwrap_or_else(|| panic!("missing {name}"));
            let [x, y, w, h] = rect("settings-row-tool-title");
            let [left, top, _, high] = rect("settings-row-tool-tool");
            assert!(left >= x + w && top < y + h && top + high > y);
            let [_, y, _, h] = rect("settings-row-first-card");
            let gap = rect("settings-row-second-card")[1] - y - h;
            assert!((0.0..=1.0).contains(&gap), "card gap {gap}");
            for name in ["settings-line-home-card", "settings-line-work-card"] {
                assert_eq!(open.text(name, "position"), "only");
            }
            assert!(contrast(&open) >= 4.5);
        }
    }

    fn mouse_link_and_arrow_fit_the_row() {
        for locale in ["en", "de"] {
            let open = OpenWindow::builder().locale(locale).open();
            open.show(SectionId::Mouse);
            for width in ["430", "640"] {
                resize(&open, width);
                let rect = |name| open.root.item_rect(name).unwrap();
                let [x, y, w, h] = rect("settings-item-");
                let [left, top, wide, high] = rect("settings-row--link");
                let [a, b, s, t] = rect("mouse-link-arrow");
                assert!(s > 0.0 && t > 0.0 && a >= left + wide && a + s <= x + w);
                assert!(b >= y && b + t <= y + h && b < top + high && b + t > top);
            }
        }
    }

    fn short_fold_titles_keep_one_line() {
        let open = OpenWindow::builder().locale("de").open();
        open.show(SectionId::About);
        resize(&open, "430");
        for title in ["diag-recovery-title", "about-license-toggle-title"] {
            assert_eq!(open.number(title, "lineCount"), 1.0, "{title}");
        }
    }
}
