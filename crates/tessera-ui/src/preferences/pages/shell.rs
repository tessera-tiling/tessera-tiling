// SPDX-License-Identifier: GPL-3.0-or-later
//! The shell of the Preferences window: the window, its header with the
//! organization switch, the sidebar with the search and one navigation item per section, the
//! compact section selector, the content band (the page title above the page). Each page
//! starts with its head ([`headed`]). The window has no footer.
//!
//! The window size is not declared here: it is the one [`WindowSpec::PREFERENCES`] reads. The
//! compact form is a layout rule too: the sidebar is hidden by [`NodeKind::Sidebar`], and the
//! selector exists only there ([`Compact::Only`]). Every text is a catalog id.
//!
//! [`WindowSpec::PREFERENCES`]: crate::toolkit::layout::WindowSpec::PREFERENCES
//! [`Compact::Only`]: crate::toolkit::layout::Compact::Only

use std::collections::BTreeMap;

use super::super::navigation::{
    NavGroup, NavRow, NavigationSearch, SearchIndex, SectionId, navigation_rows, search_clear_node,
    search_node,
};
use super::super::sections::{page_description_id, shown_collisions};
use super::nav::{list_id, permission_item_id, selector_id};
use crate::preferences::PreferencesModel;
use crate::preferences::edit::ControlId;
use crate::toolkit::component::{
    ChoiceOption, HeadingLevel, Level, Live, Look, NodeKind, NodeState, Symbol, TagTone, TextArg,
    TextRef, Tree, TreeNode,
};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, ShellFrame, SizeRule};
use crate::toolkit::names::{Measure, Spacing, Text};
use crate::tray::TrayShortcut;

fn node(id: &NodeId, kind: NodeKind, text: tessera_i18n::Message) -> TreeNode {
    TreeNode::new(id.clone(), kind).with_text(TextRef::new(text))
}

/// The id of the sidebar row of `section`: the one [`ShellState`] names as selected while the
/// page of `section` is open, and the one a press on it opens the page of.
///
/// [`ShellState`]: super::shell_state::ShellState
pub fn nav_item_id(section: SectionId) -> NodeId {
    super::nav::item_id(section)
}

/// The id of the head of `page`: its description, the primary button of the page, and the
/// failure band while a save failed ([`with_band`](super::notices::with_band)).
pub fn page_head_id(page: &NodeId) -> NodeId {
    page.child("page-head")
}

/// The id of the line of the head of `page`: the parent of the description and of the primary
/// button of the page.
pub fn page_head_line(page: &NodeId) -> NodeId {
    page_head_id(page).child("line")
}

/// `page` with its head first: the description of the page `section`
/// ([`page_description_id`]) and, at the end of its line, the primary `action` of the page
/// (an id under [`page_head_line`]); the description takes the rest of the line, and the
/// compact form puts the action under it. The rest of the page stands a page-head gap under
/// the head.
pub fn headed(
    page: TreeNode,
    section: SectionId,
    model: &PreferencesModel,
    action: Option<TreeNode>,
) -> TreeNode {
    headed_with(page, section, model, action)
}
pub(super) fn headed_with(
    mut page: TreeNode,
    section: SectionId,
    model: &PreferencesModel,
    action: impl IntoIterator<Item = TreeNode>,
) -> TreeNode {
    let line = page_head_line(&page.id);
    let title = TreeNode::new(page_head_id(&page.id).child("title"), NodeKind::Info)
        .with_text(TextRef::new(section.message_id()))
        .with_heading(HeadingLevel::One);
    let description = TreeNode::new(line.child("description"), NodeKind::Note)
        .with_text(TextRef::new(page_description_id(section, model)))
        .with_layout(LayoutSpec::description());
    let head = TreeNode::new(page_head_id(&page.id), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Head),
            page_head: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(title)
        .with_child(
            TreeNode::new(line, NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Start,
                    gap: Some(Spacing::Row),
                    // The description stands this far under the title (`.page-head p`).
                    lead: Some(Spacing::Tight),
                    compact: Compact::Stack,
                    // The action ends the line, the description starts it (`.page-head`).
                    buttons: Some(Align::End),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(description)
                .with_children(action),
        );
    if let Some(first) = page.children.first_mut() {
        first.layout.lead = Some(Spacing::Head);
    }
    page.children.insert(0, head);
    page
}

/// The shell tree. The sidebar and the compact selector list, in navigation order, the
/// sections `offered` accepts (a session may leave a page out, see [`SectionId::offered`]);
/// the selector is a leaf whose options and whose selected one (`shown`, when offered) come
/// from the same list as the sidebar items; the page header names the section `shown`. The
/// description of the page is the page's own ([`headed`]).
///
/// With `tiling`, the window header holds the organization switch, on while `tiling` is: its
/// id is the row id of the control ([`ControlId::Tiling`]), so a toggle reaches the same change
/// as a row, and no page lists it. Beside it, a line says whether organization is on; a library
/// whose header has no room for it may leave that line out. Without it the header holds
/// neither: a library that still draws its own header switch passes `None`.
pub fn shell(offered: impl Fn(SectionId) -> bool, shown: SectionId, tiling: Option<bool>) -> Tree {
    shell_with(offered, shown, tiling, &ShellOptions::default())
}

/// A count or status badge rendered as a [`Look::NavBadge`] on a sidebar [`NodeKind::NavItem`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavBadge {
    pub text: TextRef,
    pub level: Level,
}

/// The sidebar shows the shared shortcut conflict count. No section carries a Pro marker: the
/// Pro group's caption states the requirement, and a locked page explains it.
pub fn section_badges(model: &PreferencesModel) -> BTreeMap<SectionId, NavBadge> {
    let mut badges = BTreeMap::new();
    let conflicts = shown_collisions(model).len();
    if conflicts > 0 {
        badges.insert(
            SectionId::Shortcuts,
            NavBadge {
                text: TextRef::verbatim(conflicts.to_string()),
                level: Level::Warning,
            },
        );
    }
    badges
}

/// The id of the inline "Resume" action button on the persistent paused-tiling banner.
pub fn paused_resume_id() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .keyed("banner", "paused")
        .child("action")
}

/// What a library needs beyond the plain [`shell`] to build the window from the tree alone.
/// The default adds nothing: the title sits at the start and the organization switch packs
/// at the end of the header line.
pub struct ShellOptions<'a> {
    pub waiting_for_answer: bool,
    pub integration_reason: Option<tessera_i18n::Message>,
    /// The neutral permission-page capability, absent until the page is listed; `Some` carries
    /// whether that available page is open. The row and caption follow the sections.
    pub permission: Option<bool>,
    /// The search results and the shortcut hint the sidebar shows.
    pub search: Option<ShellSearch<'a>>,
    /// The session could not read the windows of any other app: the organization line becomes
    /// a warning and its hint follows it.
    pub unreadable: bool,
    /// The permission Tessera needs is missing: the header says that organization is paused and
    /// its switch is off, with the reason. The page can stay listed after the grant, so
    /// [`permission`](Self::permission) does not say this.
    pub permission_missing: bool,
    /// The Settings pane the unreadable-windows hint names.
    pub permission_pane: super::permission::PermissionPane,
    /// Optional per-section badges rendered as [`Look::NavBadge`] on sidebar [`NodeKind::NavItem`]s.
    pub badges: BTreeMap<SectionId, NavBadge>,
    /// Optional badge rendered as [`Look::NavBadge`] on the sidebar permission [`NodeKind::NavItem`].
    pub permission_badge: Option<NavBadge>,
    /// Where the header title sits, in both forms.
    pub title_align: Align,
    /// Where the organization switch packs on the header line.
    pub switch_align: Align,
}

impl Default for ShellOptions<'_> {
    fn default() -> Self {
        Self {
            waiting_for_answer: false,
            integration_reason: None,
            permission: None,
            search: None,
            unreadable: false,
            permission_missing: false,
            permission_pane: super::permission::PermissionPane::Accessibility,
            badges: BTreeMap::new(),
            permission_badge: None,
            title_align: Align::Start,
            switch_align: Align::End,
        }
    }
}

/// The state the search popup shows: the query the core holds, the index it runs on and the
/// combination that focuses the field.
pub struct ShellSearch<'a> {
    pub query: &'a NavigationSearch,
    pub index: &'a SearchIndex,
    pub shortcut: TrayShortcut,
}

/// The popup children for `search`: nothing while the query is blank; else the hits (with
/// section icon, section tag, and an optional "Showing X of N" footer), or the empty note with
/// a clear-search button.
fn popup_children(popup: &NodeId, search: &ShellSearch<'_>) -> Vec<TreeNode> {
    if search.query.is_blank() {
        return Vec::new();
    }
    let (hits, total) = search.query.results_with_total(search.index);
    if hits.is_empty() {
        return vec![
            node(
                &popup.child("empty"),
                NodeKind::Note,
                tessera_i18n::ids::UI_NAV_SEARCH_NOTHING_FOUND,
            )
            .with_live(Live::Polite),
            TreeNode::new(popup.child("clear"), NodeKind::Button)
                .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_CLEAR))
                .with_symbol(Symbol::Clear),
        ];
    }
    let count = TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_RESULT_COUNT).arg(
        "count",
        TextArg::Count(i64::try_from(hits.len()).unwrap_or(i64::MAX)),
    );
    let shown_count = hits.len();
    let mut children: Vec<TreeNode> = hits
        .into_iter()
        .map(|hit| {
            let entry = hit.entry;
            let id = popup.keyed("hit", &entry.key);
            let opened = TextRef::new(tessera_i18n::ids::UI_NAV_RESULT_OPENED)
                .arg("label", TextArg::Data(entry.label.clone()))
                .arg(
                    "section",
                    TextArg::Text(TextRef::new(entry.section.message_id())),
                );
            let section_tag = TreeNode::new(id.child("section"), NodeKind::Info)
                .with_look(Look::Tag(TagTone::Muted))
                .with_text(TextRef::new(entry.section.message_id()));
            TreeNode::new(id.clone(), NodeKind::ListRow)
                .with_symbol(Symbol::Section(entry.section))
                .with_text(TextRef::verbatim(entry.label))
                .with_summary(TextRef::new(entry.section.message_id()))
                .with_opens(entry.section)
                .with_anchor(entry.anchor)
                .with_child(section_tag)
                .with_child(TreeNode::new(id.child("opened"), NodeKind::Toast).with_text(opened))
        })
        .collect();
    if total > shown_count {
        children.push(
            TreeNode::new(popup.child("more"), NodeKind::Note)
                .with_look(Look::Muted)
                .with_text(
                    TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_SHOWING_OF)
                        .arg(
                            "shown",
                            TextArg::Count(i64::try_from(shown_count).unwrap_or(i64::MAX)),
                        )
                        .arg(
                            "total",
                            TextArg::Count(i64::try_from(total).unwrap_or(i64::MAX)),
                        ),
                ),
        );
    }
    children.push(
        TreeNode::new(popup.child("count"), NodeKind::Info)
            .with_accessible_name(count)
            .with_live(Live::Polite),
    );
    children
}

/// The shell tree with its `options`; see [`shell`] for the rest.
pub fn shell_with(
    offered: impl Fn(SectionId) -> bool,
    shown: SectionId,
    tiling: Option<bool>,
    options: &ShellOptions<'_>,
) -> Tree {
    let sections: Vec<SectionId> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| offered(*section))
        .collect();
    let window = NodeId::root(Surface::Preferences).child("window");
    let header = window.child("header");
    let sidebar = window.child("sidebar");
    let list = list_id();
    let search = search_node();

    let title_id = if options.permission == Some(true) {
        super::permission::GROUP_TITLE
    } else {
        shown.message_id()
    };
    // Without the permission nothing else in the header is true: no session reads a window.
    let missing = options.permission_missing;
    let unreadable = options.unreadable && !missing;
    let reason = missing
        .then(|| TextRef::new(tessera_i18n::ids::UI_HEADER_TILING_SWITCH_PERMISSION))
        .or_else(|| options.integration_reason.map(TextRef::new));
    let header_node = node(&header, NodeKind::Header, title_id)
        .with_layout(LayoutSpec {
            text_align: options.title_align,
            text_align_compact: options.title_align,
            // shortcut: only End trails, Center and Stretch pack from the start, upgrade when a header needs them
            trail: options.switch_align == Align::End,
            ..LayoutSpec::of(NodeKind::Header)
        })
        .with_children(
            tiling
                .map(|tiling| {
                    let mut switch = node(
                        &header.keyed("row", ControlId::Tiling.id()),
                        NodeKind::Switch,
                        tessera_i18n::ids::UI_HEADER_TILING_SWITCH,
                    );
                    switch.accessible_name = reason.clone();
                    [
                        if options.waiting_for_answer {
                            node(
                                &header.child("organization"),
                                NodeKind::Info,
                                tessera_i18n::ids::UI_WELCOME_WAIT,
                            )
                        } else if options.integration_reason.is_some() {
                            node(
                                &header.child("organization"),
                                NodeKind::Info,
                                tessera_i18n::ids::UI_INTEGRATION_PAUSED,
                            )
                        } else {
                            organization_line(&header, tiling, unreadable, missing)
                        },
                        switch
                            .with_state(NodeState::Checked(tiling && reason.is_none()))
                            .with_enabled(reason.is_none())
                            .with_disabled_reason(reason)
                            .with_anchor(ControlId::Tiling.id())
                            .with_layout(LayoutSpec {
                                text_align: options.switch_align,
                                text_align_compact: options.switch_align,
                                ..LayoutSpec::of(NodeKind::Switch)
                            }),
                    ]
                })
                .into_iter()
                .flatten(),
        )
        .with_children((tiling.is_some() && unreadable).then(|| {
            node(
                &header.child("organization-hint"),
                NodeKind::Note,
                options.permission_pane.unreadable_hint_id(),
            )
            .with_layout(LayoutSpec {
                compact: Compact::Hide,
                ..LayoutSpec::of(NodeKind::Note)
            })
        }));

    let badge_node = |row_id: &NodeId, badge: &NavBadge| {
        TreeNode::new(row_id.child("badge"), NodeKind::Info)
            .with_look(Look::NavBadge(badge.level))
            .with_text(badge.text.clone())
    };
    let item = |section: SectionId| {
        let row_id = nav_item_id(section);
        node(&row_id, NodeKind::NavItem, section.message_id())
            .with_symbol(Symbol::Section(section))
            .with_state(NodeState::Checked(
                options.permission != Some(true) && section == shown,
            ))
            .with_children(
                options
                    .badges
                    .get(&section)
                    .map(|badge| badge_node(&row_id, badge)),
            )
    };
    // The permissions page is not a section: its row leads the General group.
    let permission_row = options.permission.map(|open| {
        let perm_id = permission_item_id();
        node(&perm_id, NodeKind::NavItem, super::permission::GROUP_TITLE)
            .with_symbol(Symbol::Permission)
            .with_state(NodeState::Checked(open))
            .with_children(
                options
                    .permission_badge
                    .as_ref()
                    .map(|badge| badge_node(&perm_id, badge)),
            )
    });
    let mut rows = navigation_rows(&sections);
    if permission_row.is_some() && rows.first() != Some(&NavRow::Caption(NavGroup::General)) {
        rows.insert(0, NavRow::Caption(NavGroup::General));
    }
    let mut permission_row = permission_row;
    let mut items = Vec::new();
    for row in rows {
        match row {
            NavRow::Caption(group) => {
                items.extend(group.message_id().map(|id| caption(&list, id)));
                if group == NavGroup::General {
                    items.extend(permission_row.take());
                }
            }
            NavRow::Item(section) => items.push(item(section)),
            NavRow::Separator => items.push(
                TreeNode::new(list.child("nav-item-separator"), NodeKind::Separator)
                    .with_decorative(true),
            ),
        }
    }

    let choices = sections.iter().map(|section| ChoiceOption {
        key: section.id().to_owned(),
        text: TextRef::new(section.message_id()),
        accessible_name: None,
    });
    let compact_nav = window.child("compact-nav");
    let selector_node = node(
        &selector_id(),
        NodeKind::Choice,
        tessera_i18n::ids::UI_NAV_SECTION,
    )
    .with_layout(LayoutSpec {
        compact: Compact::Only,
        // The one height the band's own names leave out.
        min_height: Some(Measure::SearchHeight),
        ..LayoutSpec::of(NodeKind::Choice)
    })
    .with_options(
        choices,
        sections.iter().position(|section| *section == shown),
    );

    // The compact form's caption of the selector (`.nav-compact label`): small, muted, over it.
    let selector_caption = node(
        &compact_nav.child("selector-caption"),
        NodeKind::Info,
        tessera_i18n::ids::UI_NAV_SECTION,
    )
    .with_look(Look::Muted)
    .with_layout(LayoutSpec {
        compact: Compact::Only,
        text: Some(Text::Caption),
        ..LayoutSpec::of(NodeKind::Info)
    });

    // The compact navigation band (`.nav-compact`): the caption over the selector in one
    // group; its pad, its caption, its gap and the selector's height are its whole height.
    let band_node = TreeNode::new(compact_nav, NodeKind::Group)
        .with_layout(LayoutSpec {
            compact: Compact::Only,
            pad: Some(Spacing::Related),
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children([selector_caption, selector_node]);

    // The hairline under the band (`.nav-compact` border-bottom): a sibling the divider
    // draws above.
    let separator_node =
        TreeNode::new(window.child("separator"), NodeKind::Group).with_layout(LayoutSpec {
            compact: Compact::Only,
            divider: true,
            ..LayoutSpec::of(NodeKind::Group)
        });

    let content = window.child("content");
    let paused_banner = (tiling == Some(false) && !missing && options.integration_reason.is_none())
        .then(|| {
            let mut banner = super::notices::banner(
                &content,
                "paused",
                Level::Warning,
                [TextRef::new(tessera_i18n::ids::UI_SHELL_TILING_PAUSED)],
                Some(TextRef::new(tessera_i18n::ids::UI_SHELL_TILING_RESUME)),
            );
            if let Some(action) = banner
                .children
                .iter_mut()
                .find(|child| child.kind == NodeKind::Button)
            {
                action.anchor = Some(ControlId::Tiling.id().to_owned());
            }
            banner
        });
    let content_node = TreeNode::new(content.clone(), NodeKind::Page)
        .with_layout(LayoutSpec {
            max_width: Some(Measure::PageColumnMaxWidth),
            scrolls: true,
            centered: true,
            ..LayoutSpec::of(NodeKind::Page)
        })
        .with_children(paused_banner);

    let query = options
        .search
        .as_ref()
        .map_or_else(String::new, |found| found.query.query().to_owned());
    // The search stays put; the rows scroll under it, this far below it (`.sidebar .search`
    // margin), in the room the search leaves.
    let list_node = TreeNode::new(list, NodeKind::List)
        .with_layout(LayoutSpec {
            scrolls: true,
            lead_frame: Some(ShellFrame::TreeGap),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::List)
        })
        .with_children(items);
    let sidebar_node = node(
        &sidebar,
        NodeKind::Sidebar,
        tessera_i18n::ids::UI_NAV_SECTIONS_LABEL,
    )
    .with_child(
        node(
            &search,
            NodeKind::Search,
            tessera_i18n::ids::UI_NAV_SEARCH_PLACEHOLDER,
        )
        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_LABEL))
        .with_symbol(Symbol::Search)
        .with_state(NodeState::Text(query.clone()))
        .with_child(
            TreeNode::new(search.child("popup"), NodeKind::SearchPopup)
                .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_LABEL))
                .with_children(
                    options
                        .search
                        .as_ref()
                        .map(|found| popup_children(&search.child("popup"), found))
                        .into_iter()
                        .flatten(),
                ),
        )
        .with_children(options.search.as_ref().map(|found| {
            node(
                &search.child("hint"),
                NodeKind::Info,
                tessera_i18n::ids::UI_NAV_SEARCH_SHORTCUT,
            )
            .with_accelerator(found.shortcut.clone())
        }))
        .with_children((!query.is_empty()).then(|| {
            TreeNode::new(search_clear_node(), NodeKind::Button)
                .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_CLEAR))
                .with_symbol(Symbol::Clear)
        })),
    )
    .with_child(list_node);

    let root = node(
        &window,
        NodeKind::Window,
        tessera_i18n::ids::UI_PREFERENCES_TITLE,
    )
    .with_children([
        header_node,
        sidebar_node,
        band_node,
        separator_node,
        content_node,
    ]);
    Tree::new(root).expect("the shell ids are unique and nested")
}

/// The line beside the organization switch: on or off, paused while the permission is `missing`,
/// or the warning while the windows of other apps cannot be read.
fn organization_line(header: &NodeId, tiling: bool, unreadable: bool, missing: bool) -> TreeNode {
    let id = header.child("organization");
    // The compact bar keeps the switch alone.
    let hidden = LayoutSpec {
        compact: Compact::Hide,
        ..LayoutSpec::of(NodeKind::Info)
    };
    if unreadable {
        let mut line = node(
            &id,
            NodeKind::Info,
            tessera_i18n::ids::UI_HEADER_WINDOW_LISTS_UNREADABLE,
        );
        line.level = Level::Warning;
        return line.with_layout(hidden);
    }
    node(
        &id,
        NodeKind::Info,
        if missing {
            tessera_i18n::ids::UI_HEADER_TILING_PAUSED
        } else if tiling {
            tessera_i18n::ids::UI_HEADER_TILING_ON
        } else {
            tessera_i18n::ids::UI_HEADER_TILING_OFF
        },
    )
    .with_layout(hidden)
}

/// The caption of a sidebar group: it names the rows that follow it.
fn caption(list: &NodeId, id: tessera_i18n::Message) -> TreeNode {
    node(&list.keyed("group", id.as_str()), NodeKind::Info, id)
}
