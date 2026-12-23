// SPDX-License-Identifier: Elastic-2.0
//! The Window sessions page of the Preferences window: the Pro notice while locked, the save
//! form with the launch switch, the saved sessions with Restore, Rename and Delete, and the
//! report of the last restore.
//!
//! The page decides its content and order; a peer only realizes the nodes. While locked the list
//! and Delete stay active and every other control is inert.

use crate::access::{Access, ProFeature};
use crate::i18n::ids as pro_ids;
use tessera_core::saved_session::RestoreOutcome;
use tessera_i18n::{Message, ids};

use tessera_ui::extension::page_state;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::notices::pro_gate;
use tessera_ui::preferences::pages::rows::{form_row, group_card, row_help};
use tessera_ui::preferences::pages::shell;

use super::window_sessions_pane::{WindowSessionReport, WindowSessionRow, WindowSessionsPaneModel};
use tessera_ui::toolkit::component::{
    Level, Live, Look, NodeKind, NodeState, TagTone, TextArg, TextRef, TreeNode,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Compact, LayoutSpec, SizeRule};
use tessera_ui::toolkit::names::{Measure, Spacing};

/// The navigation row of the Window sessions section, in the Pro group.
pub static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "window-sessions",
    title_id: pro_ids::UI_TAB_WINDOW_SESSIONS,
    header_description_id: pro_ids::UI_HEADER_DESC_WINDOW_SESSIONS,
    icon_name: "app.tesseratiling.Tessera-window-sessions-symbolic",
    glyph: Some("❐"),
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
    offered,
};

/// The Window sessions section.
pub const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// The Window sessions rows: saving the open windows and restoring a saved session.
const ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control("window-sessions.shortcut", pro_ids::UI_WORKING_SET, &[]),
    SearchAnchor::control("window-sessions.save", ids::UI_WINDOW_SESSIONS_SAVE, &[]),
    SearchAnchor::control("window-sessions.restore", pro_ids::UI_WORKING_OPEN, &[]),
];

/// A sessions folder and Pro offered on this platform.
fn offered(model: &PreferencesModel) -> bool {
    model.pages.contains_key(SECTION.id())
        && super::access(model).access(ProFeature::WindowSessions) != Access::Unsupported
}

/// The state of the Window sessions page in `model`; empty where the session keeps no
/// sessions folder.
#[must_use]
pub fn state(model: &PreferencesModel) -> WindowSessionsPaneModel {
    page_state(model, SECTION)
}

/// What the page keeps beside the model.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SessionsDraft {
    pub picks: Option<Vec<(u64, String)>>,
    /// The name typed in the save field.
    pub name: String,
    /// The session whose Rename field is open, and the name typed in it.
    pub renaming: Option<(String, String)>,
    /// The session whose Delete waits for its confirmation.
    pub deleting: Option<String>,
    /// Why the last change was refused, in the words of the session.
    pub failure: Option<String>,
}

/// The id of the page under `content`.
#[must_use]
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SECTION.id())
}

/// The notice that the page needs Pro; absent when Pro is active.
#[must_use]
pub fn locked_id(page: &NodeId) -> NodeId {
    page.child("locked")
}

/// The button that opens the Pro page.
#[must_use]
pub fn go_pro_id(page: &NodeId) -> NodeId {
    locked_id(page).child("action")
}

fn save_row(page: &NodeId, key: &str) -> NodeId {
    page.child("save").child("card").keyed("row", key)
}

/// The text field that takes the name of the session to save.
#[must_use]
pub fn name_field_id(page: &NodeId) -> NodeId {
    save_row(page, "name").child("name")
}

/// The button that saves the open windows.
#[must_use]
pub fn save_id(page: &NodeId) -> NodeId {
    save_row(page, "actions").child("save")
}

/// The switch that makes a restore start the missing applications.
#[must_use]
pub fn launch_id(page: &NodeId) -> NodeId {
    save_row(page, "launch").child("launch")
}

/// The line that says why the last change was refused; absent when none was.
#[must_use]
pub fn failure_id(page: &NodeId) -> NodeId {
    page.child("failure")
}

/// The row of the saved session `name`.
#[must_use]
pub fn row_id(page: &NodeId, name: &str) -> NodeId {
    page.child("sessions").child("card").keyed("row", name)
}

#[must_use]
pub fn restore_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("restore")
}

#[must_use]
pub fn rename_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("rename")
}

#[must_use]
pub fn delete_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("delete")
}

/// The field that takes the new name while Rename is open.
#[must_use]
pub fn rename_field_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("rename-field")
}

/// The button that applies the new name.
#[must_use]
pub fn rename_confirm_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("rename-confirm")
}

/// The button that confirms the deletion.
#[must_use]
pub fn delete_confirm_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("delete-confirm")
}

/// The session a row button `node` belongs to, among the saved `sessions`.
#[must_use]
pub fn session_of<'a>(
    page: &NodeId,
    node: &NodeId,
    sessions: &'a [WindowSessionRow],
    button: fn(&NodeId, &str) -> NodeId,
) -> Option<&'a str> {
    sessions
        .iter()
        .map(|row| row.name.as_str())
        .find(|name| button(page, name) == *node)
}

/// Whether the session lets the reader save, restore and rename.
#[must_use]
pub fn unlocked(model: &PreferencesModel) -> bool {
    super::access(model).access(ProFeature::WindowSessions) == Access::Available
}

fn group(id: NodeId, gap: Spacing) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        gap: Some(gap),
        ..LayoutSpec::of(NodeKind::Group)
    })
}

/// A control that needs Pro: inert, with the reason, while locked.
fn pro_only(node: TreeNode, unlocked: bool) -> TreeNode {
    node.with_enabled(unlocked)
        .with_disabled_reason((!unlocked).then(|| TextRef::new(ids::ERROR_PRO_REQUIRED)))
}

pub fn choose_id(page: &NodeId) -> NodeId {
    save_row(page, "open-windows").child("choose")
}
pub fn dismiss_id(page: &NodeId) -> NodeId {
    save_row(page, "actions").child("dismiss")
}
pub fn cancel_id(page: &NodeId) -> NodeId {
    save_row(page, "opening").child("cancel")
}
pub fn pick_id(page: &NodeId, key: u64) -> NodeId {
    save_row(page, &format!("window-{key}")).child("pick")
}
pub fn key_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("recorder")
}
pub fn remove_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls").child("remove")
}

fn save(
    page: &NodeId,
    draft: &SessionsDraft,
    launches: bool,
    unlocked: bool,
    pane: &WindowSessionsPaneModel,
) -> TreeNode {
    let name = save_row(page, "name");
    let name_help = name.child("copy").child("help");
    let launch = save_row(page, "launch");
    let launch_copy = launch.child("copy");
    let field = pro_only(
        TreeNode::new(name_field_id(page), NodeKind::TextField)
            .with_accessible_name(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_NAME))
            .with_described_by([name_help.clone()])
            .with_state(NodeState::Text(draft.name.clone()))
            .with_layout(LayoutSpec {
                size: SizeRule::AtLeast(Measure::EntryMinWidth),
                ..LayoutSpec::of(NodeKind::TextField)
            }),
        unlocked,
    );
    let count = draft.picks.as_ref().map_or(0, Vec::len);
    let caption = if !unlocked {
        TextRef::new(ids::UI_WINDOW_SESSIONS_SAVE)
    } else if count == 0 {
        TextRef::new(pro_ids::UI_WORKING_PICK)
    } else if count == 1 {
        TextRef::new(pro_ids::UI_WORKING_ONE)
    } else {
        TextRef::new(pro_ids::UI_WORKING_SAVE).arg(
            "count",
            TextArg::Count(i64::try_from(count).unwrap_or(i64::MAX)),
        )
    };
    let save = pro_only(
        TreeNode::new(save_id(page), NodeKind::Button)
            .with_text(caption)
            .with_prominent(),
        unlocked && count > 0,
    );
    let switch = pro_only(
        TreeNode::new(launch_id(page), NodeKind::Switch)
            .with_accessible_name(TextRef::new(ids::UI_WINDOW_SESSIONS_LAUNCH_MISSING))
            .with_described_by([launch_copy.child("help")])
            .with_state(NodeState::Checked(launches)),
        unlocked,
    );
    let mut launch_row = form_row(
        launch,
        [
            TreeNode::new(launch_copy.child("title"), NodeKind::Info)
                .with_text(TextRef::new(ids::UI_WINDOW_SESSIONS_LAUNCH_MISSING)),
            row_help(
                launch_copy.child("help"),
                TextRef::new(pro_ids::UI_WINDOW_SESSIONS_LAUNCH_MISSING_HELP),
            ),
        ],
        [switch],
    );
    // A switch stays at the end of its row in the narrow window.
    launch_row.layout.compact = Compact::Keep;
    let mut rows = vec![form_row(
        save_row(page, "open-windows"),
        [TreeNode::new(
            save_row(page, "open-windows")
                .child("copy")
                .child("available"),
            NodeKind::Info,
        )
        .with_text(TextRef::new(if pane.windows.is_empty() {
            pro_ids::UI_WORKING_NONE
        } else {
            pro_ids::UI_WORKING_WINDOWS
        }))],
        [TreeNode::new(choose_id(page), NodeKind::Button)
            .with_anchor("window-sessions.save")
            .with_text(TextRef::new(pro_ids::UI_WORKING_CHOOSE))
            .with_enabled(unlocked && !pane.windows.is_empty())],
    )];
    if !unlocked {
        rows.clear();
        rows.push(form_row(save_row(page, "actions"), [], [save.clone()]));
    }
    if unlocked && let Some(picks) = &draft.picks {
        rows.push(form_row(
            name.clone(),
            [
                TreeNode::new(name.child("copy").child("title"), NodeKind::Info)
                    .with_text(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_NAME)),
                row_help(
                    name_help,
                    if pane.sessions.iter().any(|s| s.name == draft.name.trim()) {
                        TextRef::new(pro_ids::UI_WORKING_REPLACE)
                    } else {
                        TextRef::new(pro_ids::UI_WINDOW_SESSIONS_NAME_HELP)
                    },
                ),
            ],
            [field],
        ));
        for (key, label) in &pane.windows {
            rows.push(form_row(
                save_row(page, &format!("window-{key}")),
                [TreeNode::new(
                    save_row(page, &format!("window-{key}"))
                        .child("copy")
                        .child("label"),
                    NodeKind::Info,
                )
                .with_text(TextRef::verbatim(label.clone()))],
                [TreeNode::new(pick_id(page, *key), NodeKind::Switch)
                    .with_accessible_name(TextRef::verbatim(label.clone()))
                    .with_state(NodeState::Checked(picks.iter().any(|(k, _)| k == key)))],
            ));
        }
        rows.push(form_row(
            save_row(page, "actions"),
            [],
            [
                TreeNode::new(dismiss_id(page), NodeKind::Button)
                    .with_text(TextRef::new(ids::UI_WORKING_CANCEL)),
                save,
            ],
        ));
    }
    rows.push(launch_row);
    if unlocked && pane.restoring {
        rows.push(form_row(
            save_row(page, "opening"),
            [],
            [TreeNode::new(cancel_id(page), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_WORKING_CANCEL))],
        ));
    }
    if !pane.workspace_moves {
        rows.push(form_row(
            save_row(page, "space"),
            [TreeNode::new(
                save_row(page, "space").child("copy").child("space-help"),
                NodeKind::Note,
            )
            .with_text(TextRef::new(pro_ids::UI_WORKING_SPACE))],
            [],
        ));
    }
    group_card(
        page.child("save"),
        Some(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_HEADING)),
        rows,
    )
}

/// The row of a saved session (`.row`): its name over how many windows it holds and when it
/// was saved, then Restore, Rename and Delete; the rename field and the delete confirmation
/// join the end of the row while they are open.
fn row(
    page: &NodeId,
    session: &WindowSessionRow,
    pane: &WindowSessionsPaneModel,
    draft: &SessionsDraft,
    unlocked: bool,
) -> TreeNode {
    let id = row_id(page, &session.name);
    let copy = id.child("copy");
    let name = session.name.as_str();
    let entries = TextRef::new(pro_ids::UI_WINDOW_SESSIONS_ENTRIES).arg(
        "count",
        TextArg::Count(i64::try_from(session.entries).unwrap_or(i64::MAX)),
    );
    let details = TextRef::new(pro_ids::UI_WINDOW_SESSIONS_SAVED_AT)
        .arg("entries", TextArg::Text(entries))
        .arg("date", TextArg::Data(session.saved_at.clone()));
    let mut controls = vec![
        pro_only(
            TreeNode::new(restore_id(page, name), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_WORKING_OPEN))
                .with_prominent(),
            unlocked,
        ),
        pro_only(
            TreeNode::new(rename_id(page, name), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_WINDOW_SESSIONS_RENAME)),
            unlocked,
        ),
        TreeNode::new(delete_id(page, name), NodeKind::Button)
            .with_text(TextRef::new(ids::UI_WINDOW_SESSIONS_DELETE)),
    ];
    if unlocked {
        let keys = pane.shortcuts.get(name);
        let label = TextRef::new(if keys.is_some() {
            pro_ids::UI_WORKING_CHANGE
        } else {
            pro_ids::UI_WORKING_SET
        });
        controls.push(pro_only(
            TreeNode::new(key_id(page, name), NodeKind::ShortcutRecorder)
                .with_text(label.clone())
                .with_subject(TextRef::verbatim(name))
                .with_accessible_name(label)
                .with_state(NodeState::Text(keys.cloned().unwrap_or_default())),
            unlocked,
        ));
        if keys.is_some() {
            controls.push(pro_only(
                TreeNode::new(remove_id(page, name), NodeKind::Button)
                    .with_text(TextRef::new(pro_ids::UI_WORKING_REMOVE)),
                unlocked,
            ));
        }
        if pane.refused.iter().any(|n| n == name) {
            controls.push(
                TreeNode::new(id.child("controls").child("refused"), NodeKind::Note)
                    .with_text(TextRef::new(pro_ids::UI_WORKING_REFUSED))
                    .with_level(Level::Failure),
            );
        }
    }
    if let Some((_, typed)) = draft
        .renaming
        .as_ref()
        .filter(|(from, _)| from == name && unlocked)
    {
        controls.push(
            TreeNode::new(rename_field_id(page, name), NodeKind::TextField)
                .with_accessible_name(TextRef::new(ids::UI_WINDOW_SESSIONS_RENAME))
                .with_state(NodeState::Text(typed.clone())),
        );
        controls.push(
            TreeNode::new(rename_confirm_id(page, name), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_WINDOW_SESSIONS_RENAME)),
        );
    }
    if draft.deleting.as_deref() == Some(name) {
        controls.push(
            TreeNode::new(delete_confirm_id(page, name), NodeKind::Button)
                .with_text(
                    TextRef::new(pro_ids::UI_WINDOW_SESSIONS_DELETE_CONFIRM)
                        .arg("name", TextArg::Data(name.to_owned())),
                )
                .with_level(Level::Failure),
        );
    }
    let mut line = form_row(
        id.clone(),
        [
            TreeNode::new(copy.child("name"), NodeKind::Info).with_text(TextRef::verbatim(name)),
            row_help(copy.child("details"), details),
        ],
        [super::controls_line(id.child("controls"), controls)],
    );
    // The buttons are wider than the narrow window in several languages.
    line.layout.compact = Compact::Stack;
    if unlocked && pane.sessions.first() == Some(session) {
        line = line.with_anchor("window-sessions.shortcut");
    }
    line
}

fn outcome_text(outcome: &RestoreOutcome) -> Message {
    match outcome {
        RestoreOutcome::Placed => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_PLACED,
        RestoreOutcome::AlreadyPlaced => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_ALREADY_PLACED,
        RestoreOutcome::LaunchedAndPlaced => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_LAUNCHED,
        RestoreOutcome::NotRunning => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_NOT_RUNNING,
        RestoreOutcome::NotLaunchable => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_NOT_LAUNCHABLE,
        RestoreOutcome::Canceled => ids::UI_WORKING_CANCELED,
        RestoreOutcome::Unmanaged => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_UNMANAGED,
        RestoreOutcome::TimedOut => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_TIMED_OUT,
        RestoreOutcome::OutputMissing { .. } => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_OUTPUT_MISSING,
        RestoreOutcome::WorkspaceUnsupported => {
            pro_ids::UI_WINDOW_SESSIONS_OUTCOME_WORKSPACE_UNSUPPORTED
        }
        RestoreOutcome::Failed { .. } => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_FAILED,
    }
}

/// The card of the last restore (`Last restore: name`): one row per application with what
/// became of it.
fn report(page: &NodeId, report: &WindowSessionReport) -> TreeNode {
    let id = page.child("report");
    let rows = report
        .entries
        .iter()
        .enumerate()
        .map(|(index, (app, outcome))| {
            let entry = id.child("card").keyed("entry", index.to_string());
            form_row(
                entry.clone(),
                [
                    TreeNode::new(entry.child("copy").child("app"), NodeKind::Info)
                        .with_text(TextRef::verbatim(app.clone())),
                ],
                [TreeNode::new(entry.child("outcome"), NodeKind::Info)
                    .with_text(TextRef::new(outcome_text(outcome)))
                    .with_look(Look::Tag(TagTone::Muted))],
            )
        })
        .collect();
    group_card(
        id,
        Some(
            TextRef::new(pro_ids::UI_WINDOW_SESSIONS_REPORT)
                .arg("name", TextArg::Data(report.name.clone())),
        ),
        rows,
    )
}

/// The page, a group under `content`, in this order: the Pro gate while locked, save form, saved sessions,
/// the files that cannot be listed, last report.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel, draft: &SessionsDraft) -> TreeNode {
    let id = page_id(content);
    let unlocked = unlocked(model);
    let pane = state(model);
    let sessions = page_sessions(&id, &pane, draft, unlocked);
    let page = group(id.clone(), Spacing::Section)
        .with_children((!unlocked).then(|| {
            let mut gate = pro_gate(
                locked_id(&id),
                TextRef::new(ids::UI_FEATURE_GATE_REQUIRES_PRO),
                TextRef::new(pro_ids::UI_WINDOW_SESSIONS_REQUIRES_PRO),
                super::pro::SECTION,
            );
            // This page's prototype names the gate button "See Tessera Pro".
            if let Some(action) = gate.children.last_mut() {
                action.text = Some(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_SEE_PRO));
            }
            gate
        }))
        .with_child(save(
            &id,
            draft,
            model.general.window_sessions_launch,
            unlocked,
            &pane,
        ))
        .with_children(draft.failure.as_ref().map(|reason| {
            TreeNode::new(failure_id(&id), NodeKind::Note)
                .with_text(TextRef::verbatim(reason.clone()))
                .with_level(Level::Failure)
                .with_live(Live::Polite)
        }))
        .with_child(sessions)
        .with_children((!pane.misnamed_files.is_empty()).then(|| {
            TreeNode::new(id.child("misnamed"), NodeKind::Note)
                .with_text(
                    TextRef::new(pro_ids::UI_WINDOW_SESSIONS_MISNAMED)
                        .arg("files", TextArg::Data(pane.misnamed_files.join(", "))),
                )
                .with_level(Level::Warning)
        }))
        .with_children(pane.report.as_ref().map(|last| report(&id, last)));
    shell::headed(page, SECTION, model, None)
}

/// The card of the saved sessions, or its one row that says there is none.
fn page_sessions(
    page: &NodeId,
    pane: &WindowSessionsPaneModel,
    draft: &SessionsDraft,
    unlocked: bool,
) -> TreeNode {
    let id = page.child("sessions");
    let sessions = &pane.sessions;
    let rows = if sessions.is_empty() {
        let empty = id.child("card").keyed("row", "empty");
        vec![form_row(
            empty.clone(),
            [
                TreeNode::new(empty.child("copy").child("title"), NodeKind::Note)
                    .with_text(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_EMPTY)),
            ],
            [],
        )]
    } else {
        sessions
            .iter()
            .map(|session| row(page, session, pane, draft, unlocked))
            .collect()
    };
    group_card(
        id,
        Some(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_SAVED_HEADING)),
        rows,
    )
    .with_anchor("window-sessions.restore")
}
