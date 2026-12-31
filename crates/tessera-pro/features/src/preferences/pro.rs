// SPDX-License-Identifier: Elastic-2.0
//! The Pro page of the Preferences window: a license panel (name, terms, status, the buy
//! action where a Free session can purchase, and decorative tiled windows), the supported
//! benefits, then license management. The shell already heads the page.
//!
//! The page decides its content and order; a peer only realizes the nodes. The link targets live
//! here, beside the buttons that name them.

use crate::access::{
    Access, FeatureAccess, FreeReason, ProFeature, ProOffer, ProStatus, SeatRequest, utc_minute,
};
use crate::i18n::ids as pro_ids;
use tessera_i18n::{Message, ids};

use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::rows::{form_row, group_card, row_help};
use tessera_ui::preferences::pages::shell;
use tessera_ui::preferences::{PreferencesModel, diagram};
use tessera_ui::toolkit::component::{
    Level, Live, Look, NodeKind, NodeState, Symbol, TagTone, TextArg, TextRef, TreeNode,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Weight};
use tessera_ui::toolkit::names::{Color, Measure, Spacing, Text};

/// The navigation row of the Pro section, first in the Pro group.
pub static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "pro",
    title_id: pro_ids::UI_TAB_ACTIVATE,
    heading_id: None,
    header_description_id: pro_ids::UI_HEADER_DESC_PRO,
    icon_name: "app.tesseratiling.Tessera-pro-symbolic",
    glyph: Some("⚿"),
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
    requires: None,
    offered,
};

/// The Pro section.
pub const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// The Pro rows: the licence key and the pages that sell and recover one.
const ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control("pro.activate", pro_ids::UI_PRO_KEY_ACTIVATE, &[])
        .when_offered()
        .shown_when(|model| !licensed(&super::access(model))),
    SearchAnchor::control("pro.remove", ids::UI_PREFERENCES_LICENSE_REMOVE, &[])
        .when_offered()
        .shown_when(|model| licensed(&super::access(model))),
    SearchAnchor::control("pro.buy", pro_ids::UI_PRO_BUY, &[])
        .shown_when(|model| can_buy(&super::access(model))),
    SearchAnchor::control("pro.recover", pro_ids::UI_PRO_RECOVER, &[]),
];

/// Only where Pro is offered.
fn offered(model: &PreferencesModel) -> bool {
    super::access(model).offer() == ProOffer::Offered
}

/// Where the Buy button leads.
pub const BUY_URL: &str = "https://tesseratiling.app/buy";

/// Where the Recover button leads: the page that sends a lost key again.
pub const RECOVER_URL: &str = "https://keys.tesseratiling.app/recover";

/// The links of the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Open the purchase page.
    Buy,
    /// Open the key recovery page.
    Recover,
}

impl Action {
    /// Where the button leads.
    #[must_use]
    pub const fn url(self) -> &'static str {
        match self {
            Self::Buy => BUY_URL,
            Self::Recover => RECOVER_URL,
        }
    }
}

const ACTIONS: [Action; 2] = [Action::Buy, Action::Recover];

/// What the page keeps beside the model: the text typed in the key field, the answer to the
/// last activation and whether Remove or Deactivate waits for its confirmation.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KeyDraft {
    pub text: String,
    /// Why the last pasted key was refused, in the words of the session.
    pub error: Option<String>,
    /// Remove was pressed once; the confirmation button is shown.
    pub confirm_remove: bool,
    pub confirm_installation: bool,
    /// Deactivate was pressed once; the confirmation button is shown.
    pub confirm_deactivate: bool,
}

/// The id of the page under `content`.
#[must_use]
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SECTION.id())
}

fn license_id(page: &NodeId) -> NodeId {
    page.child("license")
}

/// The one row of the licence card: the key to paste, or the key in force.
fn license_row(page: &NodeId) -> NodeId {
    license_id(page).child("card").keyed("row", "key")
}

/// The line of controls of the licence row.
fn license_controls(page: &NodeId) -> NodeId {
    license_row(page).child("controls")
}

/// The line under the licence group that holds the actions that leave the key.
fn license_actions(page: &NodeId) -> NodeId {
    page.child("actions")
}

/// The status line: Free, or the licence holder. It leads the panel, not the management group.
#[must_use]
pub fn status_id(page: &NodeId) -> NodeId {
    page.child("panel").child("copy").child("status")
}

/// The line that says why a key was refused; absent when none was.
#[must_use]
pub fn reason_id(page: &NodeId) -> NodeId {
    license_row(page).child("copy").child("reason")
}

/// The line that says that a request to the issuer waits for its answer.
#[must_use]
pub fn waiting_id(page: &NodeId) -> NodeId {
    license_row(page).child("copy").child("waiting")
}

/// The text field that takes the pasted key.
#[must_use]
pub fn key_field_id(page: &NodeId) -> NodeId {
    license_controls(page).child("key")
}

/// The button that activates the pasted key.
#[must_use]
pub fn activate_id(page: &NodeId) -> NodeId {
    license_controls(page).child("activate")
}

pub fn confirm_installation_id(page: &NodeId) -> NodeId {
    license_controls(page).child("confirm-installation")
}

/// The button that asks to remove the licence.
#[must_use]
pub fn remove_id(page: &NodeId) -> NodeId {
    license_actions(page).child("remove")
}

/// The button that confirms the removal.
#[must_use]
pub fn remove_confirm_id(page: &NodeId) -> NodeId {
    license_actions(page).child("remove-confirm")
}

/// The line that says until when the lease grants Pro.
#[must_use]
pub fn lease_id(page: &NodeId) -> NodeId {
    license_row(page).child("copy").child("lease")
}

/// The button that asks to release this computer's seat.
#[must_use]
pub fn deactivate_id(page: &NodeId) -> NodeId {
    license_controls(page).child("deactivate")
}

/// The button that confirms the release.
#[must_use]
pub fn deactivate_confirm_id(page: &NodeId) -> NodeId {
    license_controls(page).child("deactivate-confirm")
}

/// The id of the link button `action` on the page `page`.
#[must_use]
pub fn button_id(page: &NodeId, action: Action) -> NodeId {
    match action {
        Action::Buy => page.child("panel").child("copy").child("buy"),
        Action::Recover => license_actions(page).child("recover"),
    }
}

/// What the button `node` of the page `page` asks for, `None` for any other node.
#[must_use]
pub fn action_of(page: &NodeId, node: &NodeId) -> Option<Action> {
    ACTIONS
        .into_iter()
        .find(|action| button_id(page, *action) == *node)
}

fn group(id: NodeId, gap: Spacing) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        gap: Some(gap),
        ..LayoutSpec::of(NodeKind::Group)
    })
}

fn line(id: NodeId) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        axis: Axis::Horizontal,
        align: Align::Start,
        gap: Some(Spacing::Row),
        compact: Compact::Stack,
        ..LayoutSpec::of(NodeKind::Group)
    })
}

/// Whether a licence is stored: Remove is drawn, the key field and Activate are not.
fn licensed(access: &FeatureAccess) -> bool {
    matches!(access.status(), ProStatus::Licensed { .. })
}

/// Whether an activation or a release waits for the issuer: no licence action is offered.
pub(super) fn waiting(access: &FeatureAccess) -> bool {
    access.request() == Some(&SeatRequest::Waiting)
}

fn can_buy(access: &FeatureAccess) -> bool {
    access.offer() == ProOffer::Offered && matches!(access.status(), ProStatus::Free(_))
}

/// Name, one-time terms, status and, for a Free session that can buy, the purchase action.
/// The tiled windows sit beside that copy and under it once two columns do not fit. The shell
/// title is the page heading, so the name here is not a second one.
fn panel(page: &NodeId, access: &FeatureAccess) -> TreeNode {
    let id = page.child("panel");
    let copy_id = id.child("copy");
    let licensed = licensed(access);
    let copy = TreeNode::new(copy_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            // Each line keeps its own width: the status tag hugs its text, not the column.
            align: Align::Start,
            gap: Some(Spacing::Tight),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(copy_id.child("name"), NodeKind::Info)
                .with_text(TextRef::new(pro_ids::UI_PRO_HEADING))
                .with_layout(LayoutSpec {
                    text: Some(Text::Brand),
                    weight: Weight::Heading,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_child(
            TreeNode::new(copy_id.child("terms"), NodeKind::Note)
                .with_text(TextRef::new(pro_ids::UI_PRO_DESCRIPTION))
                .with_layout(LayoutSpec {
                    max_width: Some(Measure::ParagraphMaxWidth),
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_child(
            TreeNode::new(status_id(page), NodeKind::Info)
                .with_text(status_text(access.status()))
                .with_look(Look::Tag(if licensed {
                    TagTone::Brand
                } else {
                    TagTone::Muted
                }))
                // The free-mode tag uses the normal text ink (`.pro-status`).
                .with_layout(LayoutSpec {
                    ink: (!licensed).then_some(Color::Text),
                    ..LayoutSpec::of(NodeKind::Info)
                })
                .with_live(Live::Polite),
        )
        .with_children(can_buy(access).then(|| {
            TreeNode::new(button_id(page, Action::Buy), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_PRO_BUY))
                .with_anchor("pro.buy")
                .with_prominent()
        }));
    let artwork = TreeNode::new(id.child("artwork"), NodeKind::Diagram)
        .with_decorative(true)
        .with_diagram(diagram::pro_tiles())
        .with_layout(LayoutSpec {
            size: SizeRule::Metric(Measure::GalleryCardMinWidth),
            min_height: Some(Measure::LicenseSummaryMinHeight),
            ..LayoutSpec::of(NodeKind::Diagram)
        });
    TreeNode::new(id, NodeKind::Card)
        .with_look(Look::Identity)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Row),
            compact: Compact::Stack,
            flush: true,
            min_height: Some(Measure::LicenseSummaryMinHeight),
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(copy)
        .with_child(artwork)
}

/// The Pro features this platform offers; an `Unsupported` one is not listed. Each row is a
/// name, one explanation and a decorative glyph.
fn features(page: &NodeId, access: &FeatureAccess) -> TreeNode {
    let id = page.child("features");
    // The approved screen lists the sync last.
    let (sync, others): (Vec<_>, Vec<_>) = ProFeature::ALL
        .iter()
        .partition(|&&feature| feature == ProFeature::ConfigSync);
    let rows = others
        .into_iter()
        .chain(sync)
        .filter(|&&feature| access.access(feature) != Access::Unsupported)
        .map(|feature| {
            let (key, label, detail, symbol) = match feature {
                ProFeature::CustomLayouts => (
                    "custom-layouts",
                    pro_ids::UI_PRO_FEATURE_CUSTOM_LAYOUTS,
                    pro_ids::UI_PRO_FEATURE_CUSTOM_LAYOUTS_DETAIL,
                    Symbol::Edit,
                ),
                ProFeature::Mcp => (
                    "mcp",
                    pro_ids::UI_PRO_FEATURE_MCP,
                    pro_ids::UI_PRO_FEATURE_MCP_DETAIL,
                    Symbol::Section(super::agents::SECTION),
                ),
                ProFeature::LayoutPresets => (
                    "presets",
                    pro_ids::UI_PRO_FEATURE_PRESETS,
                    pro_ids::UI_PRO_FEATURE_PRESETS_DETAIL,
                    Symbol::Section(SectionId::Layouts),
                ),
                ProFeature::ContextProfiles => (
                    "context-profiles",
                    pro_ids::UI_PRO_FEATURE_CONTEXT_PROFILES,
                    pro_ids::UI_PRO_FEATURE_CONTEXT_PROFILES_DETAIL,
                    Symbol::Section(super::profiles::SECTION),
                ),
                ProFeature::ConfigSync => (
                    "sync",
                    pro_ids::UI_TAB_SYNC,
                    pro_ids::UI_PRO_FEATURE_SYNC_DETAIL,
                    Symbol::Section(super::sync::SECTION),
                ),
                ProFeature::WindowSessions => (
                    "sessions",
                    pro_ids::UI_PRO_FEATURE_WINDOW_SESSIONS,
                    pro_ids::UI_PRO_FEATURE_WINDOW_SESSIONS_DETAIL,
                    Symbol::Section(super::window_sessions::SECTION),
                ),
            };
            let row = id.child("card").keyed("row", key);
            let copy = row.child("copy");
            let detail_id = copy.child("detail");
            let mut node = form_row(
                row.clone(),
                [
                    TreeNode::new(copy.child("label"), NodeKind::Info)
                        .with_text(TextRef::new(label)),
                    TreeNode::new(detail_id.clone(), NodeKind::Note)
                        .with_text(TextRef::new(detail))
                        .with_look(Look::Help),
                ],
                [],
            )
            .with_described_by([detail_id]);
            node.layout.gap = Some(Spacing::IconTileGap);
            node.layout.min_height = Some(Measure::LicenseFeatureMinHeight);
            // The glyph leads the row (`.row.pro-feature`), before its copy.
            node.children.insert(
                0,
                TreeNode::new(row.child("glyph"), NodeKind::Diagram)
                    .with_decorative(true)
                    .with_symbol(symbol)
                    .with_look(Look::IconTile)
                    .with_layout(LayoutSpec {
                        size: SizeRule::Metric(Measure::AppTileSize),
                        ..LayoutSpec::of(NodeKind::Diagram)
                    }),
            );
            node
        })
        .collect();
    group_card(
        id,
        Some(TextRef::new(pro_ids::UI_PRO_FEATURES_HEADING)),
        rows,
    )
}

fn status_text(status: &ProStatus) -> TextRef {
    match status {
        ProStatus::Licensed { holder: Some(name) } => {
            TextRef::new(pro_ids::UI_PRO_STATUS_LICENSED).arg("name", TextArg::Data(name.clone()))
        }
        ProStatus::Licensed { holder: None } => {
            TextRef::new(pro_ids::UI_PRO_STATUS_LICENSED_GENERIC)
        }
        ProStatus::Free(_) => TextRef::new(pro_ids::UI_PRO_STATUS_FREE),
    }
}

/// Why the last key was refused: the page's own answer first, else the stored file's refusal.
fn reason(status: &ProStatus, draft: &KeyDraft) -> Option<TextRef> {
    if let Some(error) = &draft.error {
        return Some(TextRef::verbatim(error.clone()));
    }
    match status {
        ProStatus::Free(FreeReason::Refused(id)) => Message::new(id.clone()).ok().map(TextRef::new),
        ProStatus::Free(FreeReason::Unreadable) => {
            Some(TextRef::new(pro_ids::ERROR_LICENSE_MALFORMED))
        }
        ProStatus::Free(FreeReason::Absent | FreeReason::NotRead) | ProStatus::Licensed { .. } => {
            None
        }
    }
}

fn recover(page: &NodeId) -> TreeNode {
    TreeNode::new(button_id(page, Action::Recover), NodeKind::Button)
        .with_text(TextRef::new(pro_ids::UI_PRO_RECOVER))
        .with_anchor("pro.recover")
}

/// The licence card (`group('Your license', rows)`): one row with the key to paste and its
/// Activate button, or the key in force with its Deactivate button; why a key was refused, or
/// that the issuer has not answered yet, stands in the row.
fn license(page: &NodeId, access: &FeatureAccess, draft: &KeyDraft) -> TreeNode {
    let id = license_id(page);
    let row = license_row(page);
    let copy = row.child("copy");
    let status = access.status();
    let licensed = matches!(status, ProStatus::Licensed { .. });
    let waiting = waiting(access);
    let answer = if waiting {
        Some(
            TreeNode::new(waiting_id(page), NodeKind::Note)
                .with_text(TextRef::new(pro_ids::UI_PRO_LICENSE_WAITING))
                .with_live(Live::Polite),
        )
    } else {
        let reason = if draft.confirm_installation {
            Some(TextRef::new(pro_ids::ERROR_SEAT_CONFIRM))
        } else if let Some(SeatRequest::StoreError(id)) = access.request() {
            Message::new(id.clone()).ok().map(TextRef::new)
        } else {
            reason(status, draft)
        };
        reason.map(|text| {
            TreeNode::new(reason_id(page), NodeKind::Note)
                .with_text(text)
                .with_level(Level::Failure)
                .with_live(Live::Polite)
        })
    };
    let card_row = if licensed {
        let title = access.valid_until().map_or_else(
            || TreeNode::new(copy.child("title"), NodeKind::Info).with_text(status_text(status)),
            |end| {
                TreeNode::new(lease_id(page), NodeKind::Info).with_text(
                    TextRef::new(pro_ids::UI_PRO_LEASE_UNTIL)
                        .arg("time", TextArg::Data(utc_minute(end))),
                )
            },
        );
        let lines = [
            title,
            row_help(
                copy.child("remove-note"),
                TextRef::new(pro_ids::UI_PRO_REMOVE_NOTE),
            ),
        ]
        .into_iter()
        .chain(answer);
        let deactivate = TreeNode::new(deactivate_id(page), NodeKind::Button)
            .with_text(TextRef::new(ids::UI_PREFERENCES_LICENSE_DEACTIVATE))
            .with_enabled(!waiting)
            .with_anchor("pro.deactivate");
        let confirm = draft.confirm_deactivate.then(|| {
            TreeNode::new(deactivate_confirm_id(page), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_PRO_DEACTIVATE_CONFIRM))
                .with_level(Level::Failure)
        });
        let controls = std::iter::once(deactivate).chain(confirm);
        let controls = super::controls_line(license_controls(page), controls);
        form_row(row, lines, [controls])
    } else {
        let lines = [
            TreeNode::new(copy.child("title"), NodeKind::Info)
                .with_text(TextRef::new(ids::UI_PREFERENCES_LICENSE_KEY_LABEL)),
            row_help(
                copy.child("activation-note"),
                TextRef::new(pro_ids::UI_PRO_ACTIVATION_NOTE),
            ),
        ]
        .into_iter()
        .chain(answer);
        let field = TreeNode::new(key_field_id(page), NodeKind::TextField)
            .with_accessible_name(TextRef::new(ids::UI_PREFERENCES_LICENSE_KEY_LABEL))
            .with_state(NodeState::Text(draft.text.clone()))
            .with_enabled(!waiting)
            .with_layout(LayoutSpec {
                size: SizeRule::AtLeast(Measure::EntryMinWidth),
                ..LayoutSpec::of(NodeKind::TextField)
            });
        let (button, label) = if draft.confirm_installation {
            (confirm_installation_id(page), pro_ids::UI_PRO_INSTALL_YES)
        } else {
            (activate_id(page), pro_ids::UI_PRO_KEY_ACTIVATE)
        };
        let activate = TreeNode::new(button, NodeKind::Button)
            .with_text(TextRef::new(label))
            .with_enabled(!waiting)
            .with_anchor("pro.activate")
            .with_prominent();
        let controls = super::controls_line(license_controls(page), [field, activate]);
        form_row(row, lines, [controls])
    };
    group_card(
        id,
        Some(TextRef::new(pro_ids::UI_PRO_LICENSE_HEADING)),
        vec![card_row],
    )
}

/// The actions that leave the key, on a line under the licence group
/// (`<div class="actions pro-actions">`).
fn actions(page: &NodeId, access: &FeatureAccess, draft: &KeyDraft) -> TreeNode {
    let licensed = matches!(access.status(), ProStatus::Licensed { .. });
    let mut actions = line(license_actions(page)).with_child(recover(page));
    if licensed {
        actions = actions.with_child(
            TreeNode::new(remove_id(page), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_PREFERENCES_LICENSE_REMOVE))
                .with_enabled(!waiting(access))
                .with_anchor("pro.remove")
                .with_look(Look::Borderless),
        );
        if draft.confirm_remove && !waiting(access) {
            actions = actions.with_child(
                TreeNode::new(remove_confirm_id(page), NodeKind::Button)
                    .with_text(TextRef::new(pro_ids::UI_PRO_REMOVE_CONFIRM))
                    .with_level(Level::Failure),
            );
        }
    }
    actions
}

/// The page, a group under `content`, in this order: panel, benefits, licence management.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel, draft: &KeyDraft) -> TreeNode {
    page_with_feedback(content, model, draft, None)
}

pub(super) fn page_with_feedback(
    content: &NodeId,
    model: &PreferencesModel,
    draft: &KeyDraft,
    open_failure: Option<&str>,
) -> TreeNode {
    let access = super::access(model);
    let id = page_id(content);
    let note = if licensed(&access) {
        draft
            .confirm_remove
            .then_some(pro_ids::UI_PRO_REMOVE_EFFECT)
    } else {
        Some(pro_ids::UI_PRO_DATA_RETAINED)
    };
    let page = group(id.clone(), Spacing::Section)
        .with_children([panel(&id, &access), features(&id, &access)])
        .with_children(note.map(|text| {
            TreeNode::new(id.child("retained"), NodeKind::Note).with_text(TextRef::new(text))
        }))
        .with_children([license(&id, &access, draft), actions(&id, &access, draft)])
        .with_children(open_failure.map(|reason| {
            TreeNode::new(id.child("open-failure"), NodeKind::Note)
                .with_text(TextRef::verbatim(reason))
                .with_level(Level::Failure)
                .with_live(Live::Polite)
        }));
    shell::headed(page, SECTION, model, None)
}
