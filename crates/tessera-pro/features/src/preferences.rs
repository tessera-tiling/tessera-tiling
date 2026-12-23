// SPDX-License-Identifier: Elastic-2.0
//! The Preferences sections of Pro, contributed to the core window.

use std::sync::Arc;

use crate::access::{FeatureAccess, ProFeature};
use tessera_ui::preferences::PreferencesModel;

use tessera_ui::extension::{ContributedIcon, IconBundle, SectionContribution};
use tessera_ui::preferences::navigation::{NavGroup, SectionDescriptor};
use tessera_ui::preferences::pages::rows::group_card;
use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, LayoutSpec};
use tessera_ui::toolkit::names::Spacing;

pub mod agents;
pub mod agents_pane;
pub mod agents_state;
pub mod pages;

/// The pages of [`SECTIONS`].
#[must_use]
pub fn pages() -> Vec<Arc<dyn SectionContribution>> {
    vec![
        Arc::new(pro_state::ProSection),
        Arc::new(sync_state::SyncSection),
        Arc::new(agents_state::AgentsSection),
        Arc::new(window_sessions_state::WindowSessionsSection),
        Arc::new(profiles_state::ProfilesSection),
    ]
}
pub mod pro;
pub mod pro_state;
pub(crate) mod profile_editor;
pub mod profiles;
pub mod profiles_pane;
pub mod profiles_state;
pub mod sync;
pub mod sync_pane;
pub mod sync_state;
pub mod window_sessions;
pub mod window_sessions_pane;
pub mod window_sessions_state;
pub mod window_sessions_tray;

/// The controls of a row that can stand under its text (`.ctl`): one line that wraps, not a
/// line for each control.
fn controls_line(id: NodeId, controls: impl IntoIterator<Item = TreeNode>) -> TreeNode {
    TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::OptionColumn),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(controls)
}

/// The navigation group of the Pro sections, titled Pro.
pub const GROUP: NavGroup = NavGroup::Contributed(crate::i18n::ids::UI_NAV_LABEL_PRO);

/// The sections Pro adds, in the order they join the Pro group.
pub static SECTIONS: [&SectionDescriptor; 5] = [
    &pro::DESCRIPTOR,
    &sync::DESCRIPTOR,
    &agents::DESCRIPTOR,
    &window_sessions::DESCRIPTOR,
    &profiles::DESCRIPTOR,
];

/// The icons of [`SECTIONS`], one per section.
pub const ICONS: IconBundle = IconBundle {
    icons: &[
        ContributedIcon {
            name: "app.tesseratiling.Tessera-pro-symbolic",
            svg: include_bytes!("../assets/icons/app.tesseratiling.Tessera-pro-symbolic.svg"),
            sf_symbol: Some("key"),
            glyph: "\u{E8D7}",
        },
        ContributedIcon {
            name: "app.tesseratiling.Tessera-sync-symbolic",
            svg: include_bytes!("../assets/icons/app.tesseratiling.Tessera-sync-symbolic.svg"),
            sf_symbol: Some("arrow.triangle.2.circlepath"),
            glyph: "\u{E895}",
        },
        ContributedIcon {
            name: "app.tesseratiling.Tessera-agents-symbolic",
            svg: include_bytes!("../assets/icons/app.tesseratiling.Tessera-agents-symbolic.svg"),
            sf_symbol: None,
            glyph: "\u{E99A}",
        },
        ContributedIcon {
            name: "app.tesseratiling.Tessera-window-sessions-symbolic",
            svg: include_bytes!(
                "../assets/icons/app.tesseratiling.Tessera-window-sessions-symbolic.svg"
            ),
            sf_symbol: Some("rectangle.on.rectangle"),
            glyph: "\u{E7C4}",
        },
        ContributedIcon {
            name: "app.tesseratiling.Tessera-profiles-symbolic",
            svg: include_bytes!("../assets/icons/app.tesseratiling.Tessera-profiles-symbolic.svg"),
            sf_symbol: Some("arrow.triangle.swap"),
            glyph: "\u{E8AB}",
        },
    ],
};

/// A [`group_card`] whose rows are a list on a card, not a form.
fn list_card(id: NodeId, title: Option<TextRef>, rows: Vec<TreeNode>) -> TreeNode {
    let mut group = group_card(id, title, rows);
    for card in &mut group.children {
        card.look = Look::RowList;
    }
    group
}

/// The licence state the session left in `model` for the Pro pages; the unknown platform when
/// it left none.
#[must_use]
pub fn access(model: &PreferencesModel) -> FeatureAccess {
    FeatureAccess::read(&model.extension)
}

/// Leaves `access` in `model` as the session does: the custom-layouts gate the core reads and
/// the state the Pro pages read.
pub fn set_access(model: &mut PreferencesModel, access: &FeatureAccess) {
    model.custom_layouts = access.access(ProFeature::CustomLayouts).into();
    model.extension = access.state();
}
