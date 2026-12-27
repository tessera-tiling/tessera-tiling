// SPDX-License-Identifier: GPL-3.0-or-later
//! What the preferences window reads from the shell tree the core declares: the sidebar rows,
//! the pages they open, the glyphs, and what the header says. Only the window that shows it
//! touches AppKit.

use std::collections::BTreeMap;

use tessera_i18n::Localizer;
#[cfg(target_os = "macos")]
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
#[cfg(target_os = "macos")]
use tessera_ui::preferences::pages::nav::{list_id, selector_id};
#[cfg(target_os = "macos")]
use tessera_ui::preferences::pages::shell::section_badges;
use tessera_ui::preferences::pages::shell::{NavBadge, ShellOptions, shell_with};
use tessera_ui::preferences::pages::shell_state::ShellState;
#[cfg(target_os = "macos")]
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, Symbol, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
#[cfg(target_os = "macos")]
use tessera_ui::view_model::{PreferencesDraft, PreferencesPage};

/// The image name the table gives a glyph the core names for a nav row, or the registered icon
/// bundle gives a contributed section; `None` for any other.
pub(crate) fn nav_symbol(symbol: Symbol) -> Option<&'static str> {
    Some(match symbol {
        Symbol::Section(section @ SectionId::Contributed(_)) => {
            return tessera_ui::extension::registered_icons()
                .icon(section.icon_name())
                .map(|icon| icon.sf_symbol.unwrap_or(icon.name));
        }
        Symbol::Section(SectionId::Application) => "sun.max",
        Symbol::Section(SectionId::Spacing) => "viewfinder",
        Symbol::Section(SectionId::Session) => "square.grid.2x2",
        Symbol::Section(SectionId::Rules) => "slider.horizontal.3",
        Symbol::Section(SectionId::Layouts) => "rectangle.split.2x2",
        Symbol::Section(SectionId::Shortcuts) => "keyboard",
        Symbol::Section(SectionId::Mouse) => "computermouse",
        Symbol::Section(SectionId::About) => "info.circle",
        Symbol::Permission => "accessibility",
        _ => return None,
    })
}

/// One section page of the window.
#[derive(Clone, Debug)]
pub struct SidebarSection {
    pub slug: &'static str,
    pub title: String,
    /// The compact selector's name for this section.
    pub picker: String,
    /// The heading of the detail pane: the page's heading, or the title of a section without
    /// a page.
    pub heading: String,
}

/// The shell tree for the state `shell` holds: the sidebar with the sections `offered` accepts
/// and their captions, the permissions row while it is listed, and, with `search`, the popup of
/// the query.
pub(super) fn shell_tree(
    shell: &ShellState,
    offered: impl Fn(SectionId) -> bool,
    tiling: Option<bool>,
    search: Option<tessera_ui::preferences::pages::shell::ShellSearch<'_>>,
) -> Tree {
    shell_tree_with_badges(shell, offered, tiling, search, &BTreeMap::new())
}

/// The shell tree with badges on the sidebar rows.
pub(super) fn shell_tree_with_badges(
    shell: &ShellState,
    offered: impl Fn(SectionId) -> bool,
    tiling: Option<bool>,
    search: Option<tessera_ui::preferences::pages::shell::ShellSearch<'_>>,
    badges: &BTreeMap<SectionId, NavBadge>,
) -> Tree {
    shell_with(
        offered,
        shell.shown(),
        tiling,
        &ShellOptions {
            permission: shell.permission_row(),
            search,
            badges: badges.clone(),
            ..ShellOptions::default()
        },
    )
}

/// The sidebar listing for `model` in the language `localizer` speaks, badges included.
#[cfg(target_os = "macos")]
pub(super) fn listing_of_model(
    shell: &ShellState,
    model: &PreferencesModel,
    localizer: &Localizer,
) -> Listing {
    let pages = PreferencesDraft::from_model(crate::runtime::preferences_ui_model(model.clone()))
        .pages(localizer);
    Listing::of(
        &shell_tree_with_badges(
            shell,
            |section| section.offered(model),
            None,
            None,
            &section_badges(model),
        ),
        &pages,
        localizer,
    )
}

/// The sidebar the shell tree lists: its rows in tree order and the section pages they open,
/// which come before the permissions page.
#[cfg(target_os = "macos")]
pub(super) struct Listing {
    pub rows: Vec<crate::preferences::widgets::SidebarRow>,
    pub sections: Vec<SidebarSection>,
}

#[cfg(target_os = "macos")]
impl Listing {
    pub(super) fn of(tree: &Tree, pages: &[PreferencesPage], localizer: &Localizer) -> Self {
        use crate::preferences::widgets::SidebarRow;
        let mut rows = Vec::new();
        let mut sections = Vec::new();
        let mut permission_row = None;
        // The compact selector's names, by section key.
        let mut pickers = BTreeMap::new();
        if let Some(selector) = tree.get(&selector_id()) {
            for option in &selector.options {
                pickers.insert(option.key.clone(), option.text.resolve(localizer));
            }
        }
        let list = tree.get(&list_id());
        for node in list.into_iter().flat_map(|list| &list.children) {
            let title = node.text.as_ref().map(|text| text.resolve(localizer));
            match (node.kind, node.symbol, title) {
                (NodeKind::Info, _, Some(title)) => rows.push(SidebarRow::Group(title)),
                (NodeKind::Separator, _, _) => rows.push(SidebarRow::Separator),
                (NodeKind::NavItem, Some(symbol @ Symbol::Section(section)), Some(title)) => {
                    let badge_node = node.children.iter().find(|child| {
                        child.kind == NodeKind::Info && matches!(child.look, Look::NavBadge(_))
                    });
                    let badge = badge_node.and_then(|child| match child.look {
                        Look::NavBadge(level) => child
                            .text
                            .as_ref()
                            .map(|text| (text.resolve(localizer), level)),
                        _ => None,
                    });
                    // The pill is a decoration: the row's name carries its count, as the
                    // shared tree words it, or the badge's spoken text after the title.
                    let accessible = node
                        .accessible_name
                        .as_ref()
                        .map(|text| text.resolve(localizer))
                        .or_else(|| {
                            badge_node
                                .and_then(|child| child.accessible_name.as_ref())
                                .map(|spoken| {
                                    tessera_ui::preferences::navigation::SearchPresentation::badge_name(
                                        &title,
                                        &spoken.resolve(localizer),
                                    )
                                })
                        });
                    rows.push(SidebarRow::Page {
                        title: title.clone(),
                        symbol: nav_symbol(symbol).unwrap_or("gearshape"),
                        page: sections.len(),
                        badge,
                        accessible,
                    });
                    sections.push(SidebarSection {
                        slug: section.id(),
                        picker: pickers
                            .remove(section.id())
                            .unwrap_or_else(|| title.clone()),
                        heading: pages
                            .iter()
                            .find(|page| page.slug == section.id())
                            .map_or_else(|| title.clone(), |page| page.header_title.clone()),
                        title,
                    });
                }
                (NodeKind::NavItem, Some(Symbol::Permission), Some(title)) => {
                    permission_row = Some(rows.len());
                    rows.push(SidebarRow::Page {
                        title,
                        symbol: nav_symbol(Symbol::Permission).unwrap_or("gearshape"),
                        page: 0,
                        badge: None,
                        accessible: None,
                    });
                }
                _ => {}
            }
        }
        // The permissions page is built after the sections, wherever its row leads.
        if let Some(SidebarRow::Page { page, .. }) =
            permission_row.and_then(|index| rows.get_mut(index))
        {
            *page = sections.len();
        }
        Self { rows, sections }
    }

    /// The position of the page of `slug` among the sections, in display order.
    pub(super) fn position(&self, slug: &str) -> Option<usize> {
        self.sections
            .iter()
            .position(|section| section.slug == slug)
    }

    /// Every section with the position of its page.
    pub(super) fn positions(&self) -> Vec<(SectionId, usize)> {
        SectionId::all()
            .iter()
            .copied()
            .filter_map(|section| self.position(section.id()).map(|index| (section, index)))
            .collect()
    }
}

/// The organization switch of the title bar, as the shell the core declares has it: the state,
/// the caption and the anchor of the switch, and the line beside it.
pub struct HeaderSwitch {
    pub on: bool,
    /// The accessible name.
    pub caption: String,
    pub enabled: bool,
    /// Why the switch is off and cannot be used, for its tooltip.
    pub reason: Option<String>,
    pub anchor: String,
}

/// The shell the core declares for the header alone: the organization switch on `tiling`, and
/// the line and hint beside it, as they read while the permission is `missing` or the windows of
/// other apps are `unreadable`.
fn header_tree(
    waiting_for_answer: bool,
    tiling: bool,
    missing: bool,
    unreadable: bool,
    permission_pane: tessera_ui::preferences::pages::permission::PermissionPane,
) -> Tree {
    shell_with(
        |_| false,
        SectionId::Application,
        Some(tiling),
        &ShellOptions {
            unreadable,
            waiting_for_answer,
            permission_missing: missing,
            permission_pane,
            ..ShellOptions::default()
        },
    )
}

/// The switch the shell of `tessera-ui` declares in its header, for the session `tiling` says
/// and with the permission `missing` or not.
pub(super) fn header_switch(
    localizer: &Localizer,
    tiling: bool,
    missing: bool,
) -> Option<HeaderSwitch> {
    let tree = header_tree(false, tiling, missing, false, Default::default());
    let node = tree.nodes().find(|node| node.kind == NodeKind::Switch)?;
    let NodeState::Checked(on) = node.state else {
        return None;
    };
    Some(HeaderSwitch {
        on,
        caption: node
            .accessible_name
            .as_ref()
            .or(node.text.as_ref())?
            .resolve(localizer),
        enabled: node.enabled,
        reason: node
            .disabled_reason
            .as_ref()
            .map(|reason| reason.resolve(localizer)),
        anchor: node.anchor.clone()?,
    })
}

/// The line beside the organization switch, as the core's shell words it: the catalog id of the
/// line, whether it is a warning, and the id of the hint that follows a warning.
pub(super) struct OrganizationLine {
    pub text: String,
    pub warning: bool,
    pub hint: Option<String>,
}

/// The line the header shows while organization is `tiling`, the permission is `missing` or not
/// and the windows of other apps are `unreadable` or not.
pub(super) fn organization_line(
    waiting: bool,
    tiling: bool,
    missing: bool,
    unreadable: bool,
    pane: tessera_ui::preferences::pages::permission::PermissionPane,
) -> OrganizationLine {
    let header = NodeId::root(Surface::Preferences)
        .child("window")
        .child("header");
    let tree = header_tree(waiting, tiling, missing, unreadable, pane);
    let text_of = |id: &NodeId| {
        tree.get(id)
            .and_then(|node| node.text.as_ref())
            .map(|text| text.id.clone())
    };
    OrganizationLine {
        text: text_of(&header.child("organization")).unwrap_or_default(),
        warning: tree
            .get(&header.child("organization"))
            .is_some_and(|node| node.level == Level::Warning),
        hint: text_of(&header.child("organization-hint")),
    }
}

#[test]
fn welcome_window_header_uses_the_pending_status() {
    let line = organization_line(true, false, false, false, Default::default());
    assert_eq!(line.text, tessera_i18n::ids::UI_WELCOME_WAIT.as_str());
}
/// Permissions follows the offered sections in the page index.
pub(super) fn shown_index(shown: Option<SectionId>, sections: &[(SectionId, usize)]) -> usize {
    sections
        .iter()
        .find(|(id, _)| Some(*id) == shown)
        .map_or(sections.len(), |(_, index)| *index)
}
