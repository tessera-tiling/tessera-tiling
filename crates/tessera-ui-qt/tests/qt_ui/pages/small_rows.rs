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
    heading_id: None,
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
        let row = group.child("card").keyed("row", "agent");
        let command = form_row(
            row.clone(),
            [
                TreeNode::new(row.child("copy").child("title"), NodeKind::Info)
                    .with_text(words("Agent")),
            ],
            [TreeNode::new(row.child("command"), NodeKind::Info)
                .with_look(Look::Command)
                .with_text(words("tessera mcp"))
                .with_state(NodeState::Text("tessera mcp".to_owned()))],
        );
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
            .with_child(group_card(
                group,
                Some(TextRef::new(ids::UI_SECTION_ACTIONS)),
                vec![tool, command],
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
    assert!(open.root.set_text("preferences", "fixedWidth", width));
    support::settle();
}

crate::support::qt_tests! {
    fn compact_list_geometry() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::compact_list_geometry");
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
        }
    }

    /// A list on a card is no form: its controls stay at the end of the row in the wide window.
    fn a_list_on_a_card_keeps_its_controls_at_the_end_of_the_row() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::a_list_on_a_card_keeps_its_controls_at_the_end_of_the_row");
            assert!(rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]).success());
            return;
        }
        tessera_ui::register_sections(&SECTIONS).unwrap();
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        resize(&open, "1120");
        for key in ["first", "second"] {
            let rect = |part: &str| {
                let name = format!("settings-row-{key}{part}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("missing {name}"))
            };
            let ([x, _, w, _], [left, _, wide, _]) = (rect(""), rect("-remote"));
            assert!(x + w - left - wide <= 24.0, "{key}: the controls end at {}, the row at {}", left + wide, x + w);
        }
    }

    /// A command the page shows but does not edit is set in the fixed-width font.
    fn a_command_row_draws_its_command_in_the_fixed_width_font() {
        use crate::components::fixed_font::{family_of, fixed_width_family};
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::a_command_row_draws_its_command_in_the_fixed_width_font");
            assert!(rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]).success());
            return;
        }
        tessera_ui::register_sections(&SECTIONS).unwrap();
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        let command = "settings-row-agent-command";
        assert_eq!(open.text(command, "text"), "tessera mcp");
        assert_eq!(family_of(&open.text(command, "font")), fixed_width_family());
    }

    /// The link ends at the padding of its card, as the other controls do, and its arrow is in it.
    fn the_mouse_link_holds_its_arrow_and_ends_the_row() {
        let pad = f64::from(tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.card.padding_inline);
        for locale in ["en", "de"] {
            let open = OpenWindow::builder().locale(locale).open();
            open.show(SectionId::Mouse);
            for width in ["430", "640", "1120"] {
                resize(&open, width);
                let rect = |name| open.root.item_rect(name).unwrap();
                let [x, y, w, h] = rect("settings-item-");
                let [left, top, wide, high] = rect("settings-row--link");
                let [a, b, s, t] = rect("mouse-link-arrow");
                assert!(s > 0.0 && t > 0.0, "{locale} {width}: no arrow");
                assert!(a > left && a + s <= left + wide && b >= top && b + t <= top + high, "{locale} {width}: the arrow is outside the link");
                assert!(top >= y && top + high <= y + h, "{locale} {width}: the link is outside the row");
                assert!((x + w - left - wide - pad).abs() <= 1.0, "{locale} {width}: the link ends at {}, the row at {}", left + wide, x + w);
            }
        }
    }

    /// The height of a control is the least one of the link: a large font makes its face higher.
    fn the_mouse_link_grows_with_its_font() {
        let open = OpenWindow::builder().open();
        open.show(SectionId::Mouse);
        let link = "settings-row--link";
        let before = open.number(link, "height");
        let font = open.text(link, "font");
        let mut fields: Vec<&str> = font.split(',').collect();
        fields[1] = "40";
        assert!(open.root.set_text(link, "font", &fields.join(",")));
        support::settle();
        let words = open.number(link, "implicitContentHeight");
        assert!(words > before, "the font of the link did not change: {words}");
        assert!(open.number(link, "height") >= words, "the face of the link cuts its text");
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
