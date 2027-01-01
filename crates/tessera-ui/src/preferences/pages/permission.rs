// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accessibility permissions page of the Preferences window: where the
//! grant stands, what it buys, the two ways to get it, and the rule that lists the page only
//! while the grant is missing.
//!
//! The state machine, the text and the listing rule live here; the host's own call stays
//! behind [`PermissionProbe`], so a provider only reads the grant and performs the requests
//! the page answers with.

pub use crate::view_model::pages::permission::PermissionPane;
use std::time::Duration;

use crate::preferences::edit::Edit;
use crate::toolkit::component::{
    Level, Live, Look, NodeKind, Role, Symbol, TextArg, TextRef, TreeNode,
};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec};
use crate::toolkit::names::Spacing;

/// Catalog id of the caption of the permissions group.
pub const GROUP_TITLE: tessera_i18n::Message = tessera_i18n::ids::UI_PERMISSIONS_TITLE;

/// How often the grant is read again while the window watches it.
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Where the Accessibility grant stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionState {
    /// Not read yet.
    Unknown,
    Granted,
    /// Never granted since Tessera started watching.
    Denied,
    /// Was granted and has since been withdrawn.
    Revoked,
}

impl PermissionState {
    /// The catalog id of the state, as the status line prints it.
    pub const fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::Unknown => tessera_i18n::ids::UI_PERMISSION_STATE_UNKNOWN,
            Self::Granted => tessera_i18n::ids::UI_PERMISSION_STATE_GRANTED,
            Self::Denied => tessera_i18n::ids::UI_PERMISSION_STATE_DENIED,
            Self::Revoked => tessera_i18n::ids::UI_PERMISSION_STATE_REVOKED,
        }
    }

    /// The catalog id of the line under the status, which says what to do about it; `None`
    /// while the grant stands and there is nothing to do.
    pub const fn hint_id(self, pane: PermissionPane) -> Option<tessera_i18n::Message> {
        match self {
            Self::Denied => Some(pane.denied_hint_id()),
            Self::Revoked => Some(tessera_i18n::ids::UI_PERMISSION_REVOKED_HINT),
            Self::Unknown | Self::Granted => None,
        }
    }

    /// Whether asking for access again can change anything: not once it is granted.
    pub const fn can_request(self) -> bool {
        !matches!(self, Self::Granted)
    }

    /// The tone of the status: what the state is, not only how it looks.
    pub const fn level(self) -> Level {
        match self {
            Self::Unknown => Level::Info,
            Self::Granted => Level::Success,
            Self::Denied => Level::Failure,
            Self::Revoked => Level::Warning,
        }
    }
}

/// One reason the grant is worth having: the symbol beside it and the catalog id of its
/// sentence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Benefit {
    /// The symbol the provider draws beside the sentence.
    pub symbol: Symbol,
    /// The catalog id of the sentence.
    pub id: tessera_i18n::Message,
}

/// The reasons the grant is worth having, in display order.
pub const BENEFITS: [Benefit; 3] = [
    Benefit {
        symbol: Symbol::BenefitArrange,
        id: tessera_i18n::ids::UI_PERMISSION_BENEFIT_ARRANGE,
    },
    Benefit {
        symbol: Symbol::BenefitNoRecording,
        id: tessera_i18n::ids::UI_PERMISSION_BENEFIT_NO_RECORDING,
    },
    Benefit {
        symbol: Symbol::BenefitLocal,
        id: tessera_i18n::ids::UI_PERMISSION_BENEFIT_LOCAL,
    },
];

/// The host's own call behind the model: whether the grant Tessera needs is in place.
pub trait PermissionProbe {
    /// Whether the grant is in place now, never showing the host's prompt.
    fn is_trusted(&self) -> bool;
    /// Whether the grant is in place, asking the host to show its prompt when it is not.
    fn is_trusted_prompting(&self) -> bool;
}

/// The probe of a host that has no such permission to withhold: nothing is missing, so the
/// page is never listed and asking changes nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnsupportedProbe;

impl PermissionProbe for UnsupportedProbe {
    fn is_trusted(&self) -> bool {
        true
    }

    fn is_trusted_prompting(&self) -> bool {
        true
    }
}

/// What one press of a "Give permission…" button does next, wherever the button stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessStep {
    /// The grant stands: there is nothing to ask.
    Nothing,
    /// The host asks for the grant with its own prompt.
    Prompt,
    /// The host opens the settings pane that holds the grant.
    SettingsPane,
}

/// The next step for a grant in `state`, where `asked` says that the host was already told to
/// prompt. A host shows its prompt once and does not say whether it did, so a grant that is
/// still missing after the prompt was asked for is given in the settings pane.
pub const fn access_step(state: PermissionState, asked: bool) -> AccessStep {
    match (state, asked) {
        (PermissionState::Granted, _) => AccessStep::Nothing,
        (_, false) => AccessStep::Prompt,
        (_, true) => AccessStep::SettingsPane,
    }
}

/// What the page asks the window to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionRequest {
    /// The user asked for access: the window asks the host to prompt and reads the grant
    /// again.
    RequestAccess,
    /// The user asked to open the settings of the host.
    OpenSystemSettings,
}

/// The sidebar rows of the permissions page: the group they sit in and the row that opens it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PermissionListing {
    /// The catalog id of the group caption.
    pub group: &'static str,
    /// The catalog id of the row title.
    pub title: tessera_i18n::Message,
    /// The slug of the page.
    pub slug: &'static str,
}

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", crate::PERMISSIONS_PAGE)
}

/// The id of the button that asks the host for access.
pub fn request_id(content: &NodeId) -> NodeId {
    page_id(content).child("actions").child("request")
}

/// The id of the button that opens the settings of the host.
pub fn settings_id(content: &NodeId) -> NodeId {
    page_id(content).child("actions").child("settings")
}

fn arrange_id(page: &NodeId) -> NodeId {
    page.child("arrange")
}

/// A command from the standalone permissions window, whose tree lists the relevant actions.
pub enum PermissionWindowAction {
    Arrange,
    Request,
    OpenSettings,
}

/// Translates a reported permission-window control press into its command.
pub fn permission_window_action(
    content: &NodeId,
    node: &NodeId,
    input: Edit,
) -> Option<PermissionWindowAction> {
    if input != Edit::Press {
        return None;
    }
    if *node == arrange_id(&page_id(content)) {
        Some(PermissionWindowAction::Arrange)
    } else if *node == request_id(content) {
        Some(PermissionWindowAction::Request)
    } else if *node == settings_id(content) {
        Some(PermissionWindowAction::OpenSettings)
    } else {
        None
    }
}

/// The state of the permissions page: where the grant stands and the tree it shows.
pub struct PermissionPageState {
    content: NodeId,
    state: PermissionState,
    pane: PermissionPane,
    tiling: bool,
    waiting: bool,
    asked: bool,
}

impl PermissionPageState {
    pub fn set_waiting(&mut self, waiting: bool) {
        self.waiting = waiting;
    }
    /// The page under `content`, before the grant was read.
    pub fn new(content: &NodeId) -> Self {
        Self {
            content: content.clone(),
            state: PermissionState::Unknown,
            pane: PermissionPane::Accessibility,
            tiling: false,
            waiting: false,
            asked: false,
        }
    }

    /// Names `pane` in the checklist and the hint.
    pub fn set_pane(&mut self, pane: PermissionPane) {
        self.pane = pane;
    }

    /// Whether windows are organized, which the granted page says; `true` when it moved.
    pub fn set_tiling(&mut self, tiling: bool) -> bool {
        std::mem::replace(&mut self.tiling, tiling) != tiling
    }

    /// Where the grant stands.
    pub const fn state(&self) -> PermissionState {
        self.state
    }

    /// The state after the probe answered `trusted`; `true` when the state moved.
    ///
    /// A grant that was never in place is denied and stays denied: only a grant that stood
    /// and went away is revoked.
    pub fn observe(&mut self, trusted: bool) -> bool {
        let next = match (trusted, self.state) {
            (true, _) => PermissionState::Granted,
            (false, PermissionState::Granted | PermissionState::Revoked) => {
                PermissionState::Revoked
            }
            (false, PermissionState::Unknown | PermissionState::Denied) => PermissionState::Denied,
        };
        let moved = next != self.state;
        self.state = next;
        // A grant withdrawn later is asked for from the start.
        self.asked &= !trusted;
        moved
    }

    /// Whether the reader asked for the grant and it has not arrived yet.
    pub const fn asked(&self) -> bool {
        self.asked
    }

    /// One press of a "Give permission…" button: takes each [`access_step`] in turn, through
    /// `probe` and `open_settings`, until the grant stands or its settings pane is open.
    pub fn ask(&mut self, probe: &dyn PermissionProbe, open_settings: impl FnOnce()) {
        self.observe(probe.is_trusted());
        loop {
            match access_step(self.state, self.asked) {
                AccessStep::Nothing => return,
                AccessStep::Prompt => {
                    self.asked = true;
                    self.observe(probe.is_trusted_prompting());
                }
                AccessStep::SettingsPane => return open_settings(),
            }
        }
    }

    /// The request the press of `node` means, or nothing for any other node or input.
    pub fn on_event(&self, node: &NodeId, input: Edit) -> Option<PermissionRequest> {
        if input != Edit::Press {
            return None;
        }
        if *node == request_id(&self.content) {
            return self
                .state
                .can_request()
                .then_some(PermissionRequest::RequestAccess);
        }
        if *node == settings_id(&self.content) && self.state.can_request() {
            return Some(PermissionRequest::OpenSystemSettings);
        }
        None
    }

    /// Whether the sidebar lists the page: only while the grant is missing.
    pub const fn listed(&self) -> bool {
        !matches!(self.state, PermissionState::Granted)
    }

    /// The rows the sidebar lists for the page, or nothing while the grant stands.
    pub const fn listing(&self) -> Option<PermissionListing> {
        if !self.listed() {
            return None;
        }
        Some(PermissionListing {
            group: tessera_i18n::ids::UI_NAV_LABEL_GENERAL.as_str(),
            title: GROUP_TITLE,
            slug: crate::PERMISSIONS_PAGE,
        })
    }

    /// The page: what the permission is for and the status banner; while the grant is missing,
    /// also the live polling indicator, the 3-step guided checklist card, the benefits card and
    /// the horizontal prominent CTA group.
    pub fn tree(&self) -> TreeNode {
        let id = page_id(&self.content);
        let purpose = TreeNode::new(id.child("purpose"), NodeKind::Note).with_text(TextRef::new(
            tessera_i18n::ids::UI_PERMISSION_ACCESSIBILITY_PURPOSE,
        ));
        let granted = !self.listed();
        let (status_text, detail) = if granted {
            let line = if self.waiting {
                tessera_i18n::ids::UI_WELCOME_GRANTED
            } else if self.tiling {
                tessera_i18n::ids::UI_PERMISSION_GRANTED_TILING_ON
            } else {
                tessera_i18n::ids::UI_PERMISSION_GRANTED_TILING_OFF
            };
            (
                TextRef::new(tessera_i18n::ids::UI_PERMISSION_GRANTED),
                Some(line),
            )
        } else {
            (
                TextRef::new(tessera_i18n::ids::UI_PERMISSION_STATUS).arg(
                    "state",
                    TextArg::Text(TextRef::new(self.state.message_id())),
                ),
                self.state.hint_id(self.pane),
            )
        };
        let lines: Vec<TextRef> = std::iter::once(status_text.clone())
            .chain(detail.map(TextRef::new))
            .collect();
        let mut status = super::notices::titled(super::notices::banner(
            &id,
            "status",
            self.state.level(),
            lines,
            None,
        ));
        status.accessible_name = Some(status_text.clone());
        status.live = None;
        if granted {
            status.role = Role::Status;
            super::notices::band_shape(&mut status, true);
            // The band stands in the body of the page, the gap of the page above it.
            status.layout.lead = None;
        }
        if let Some(line0) = status
            .children
            .first_mut()
            .and_then(|group| group.children.first_mut())
        {
            line0.live = Some(Live::Polite);
            line0.accessible_name = Some(status_text);
        }

        let page = TreeNode::new(id.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                gap: Some(Spacing::Section),
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_text(TextRef::new(
                tessera_i18n::ids::UI_PERMISSION_ACCESSIBILITY_TITLE,
            ))
            .with_child(purpose)
            .with_child(status);
        if granted && self.waiting {
            return page.with_child(
                TreeNode::new(arrange_id(&id), NodeKind::Button)
                    .with_prominent()
                    .with_text(TextRef::new(tessera_i18n::ids::UI_WELCOME_ARRANGE)),
            );
        }
        if granted {
            return page;
        }

        let polling = TreeNode::new(id.child("polling"), NodeKind::Info)
            .with_look(Look::Muted)
            .with_text(TextRef::new(tessera_i18n::ids::UI_PERMISSION_POLLING));
        let request = TreeNode::new(request_id(&self.content), NodeKind::Button)
            .with_prominent()
            .with_text(TextRef::new(tessera_i18n::ids::UI_PERMISSION_REQUEST));
        let settings = TreeNode::new(settings_id(&self.content), NodeKind::Button)
            .with_text(TextRef::new(tessera_i18n::ids::UI_PERMISSION_OPEN_SETTINGS));
        let actions = TreeNode::new(id.child("actions"), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Related),
                wrap: true,
                compact: Compact::Stack,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(request)
            .with_child(settings);

        page.with_child(polling)
            .with_child(steps(&id, self.pane))
            .with_child(benefits(&id))
            .with_child(actions)
    }
}

/// The 3-step guided checklist card explaining how to grant Accessibility access.
fn steps(page: &NodeId, pane: PermissionPane) -> TreeNode {
    let id = page.child("steps");
    let step_ids = [
        tessera_i18n::ids::UI_PERMISSION_STEP_1,
        pane.step_2_id(),
        tessera_i18n::ids::UI_PERMISSION_STEP_3,
    ];
    let rows = step_ids
        .iter()
        .enumerate()
        .map(|(index, step_id)| {
            TreeNode::new(id.keyed("step", (index + 1).to_string()), NodeKind::Info)
                .with_text(TextRef::new(*step_id))
        })
        .collect::<Vec<_>>();
    TreeNode::new(id, NodeKind::Card)
        .with_accessible_name(TextRef::new(
            tessera_i18n::ids::UI_PERMISSION_ACCESSIBILITY_TITLE,
        ))
        .with_children(rows)
}

/// The card of the reasons the grant is worth having, one row per reason.
fn benefits(page: &NodeId) -> TreeNode {
    let id = page.child("benefits");
    let rows = BENEFITS
        .iter()
        .map(|benefit| {
            TreeNode::new(id.keyed("benefit", benefit.id.as_str()), NodeKind::Info)
                .with_symbol(benefit.symbol)
                .with_text(TextRef::new(benefit.id))
        })
        .collect::<Vec<_>>();
    TreeNode::new(id, NodeKind::Card)
        .with_accessible_name(TextRef::new(
            tessera_i18n::ids::UI_PERMISSION_ACCESSIBILITY_TITLE,
        ))
        .with_children(rows)
}

/// Whether the grant must be read again now: while the preferences window is visible (a
/// revocation must bring the permissions page back) or while access is missing (so a grant
/// made in the settings of the host is noticed without a restart). A granted, unwatched
/// grant costs no read.
pub const fn should_poll(state: PermissionState, window_visible: bool) -> bool {
    window_visible
        || matches!(
            state,
            PermissionState::Unknown | PermissionState::Denied | PermissionState::Revoked
        )
}

/// Whether the preferences window still counts as shown: a minimized window is hidden but
/// comes back, so the read must outlive minimization.
pub const fn window_watched(visible: bool, minimized: bool) -> bool {
    visible || minimized
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolkit::id::Surface;

    #[test]
    fn the_standalone_permission_window_only_runs_its_pressed_controls() {
        let content = NodeId::root(Surface::Preferences).child("content");
        assert!(matches!(
            permission_window_action(&content, &arrange_id(&page_id(&content)), Edit::Press),
            Some(PermissionWindowAction::Arrange)
        ));
        assert!(matches!(
            permission_window_action(&content, &request_id(&content), Edit::Press),
            Some(PermissionWindowAction::Request)
        ));
        assert!(matches!(
            permission_window_action(&content, &settings_id(&content), Edit::Press),
            Some(PermissionWindowAction::OpenSettings)
        ));
        assert!(
            permission_window_action(&content, &settings_id(&content), Edit::Toggle(true))
                .is_none()
        );
        assert!(permission_window_action(&content, &content.child("other"), Edit::Press).is_none());
    }
}
