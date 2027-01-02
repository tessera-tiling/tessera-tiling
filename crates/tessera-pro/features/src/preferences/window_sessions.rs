// SPDX-License-Identifier: Elastic-2.0
//! Window sessions includes the save
//! form with the launch switch, the saved sessions with Restore, Rename and Delete, and the
//! report of the last restore.

use crate::i18n::ids as pro_ids;
use tessera_core::saved_session::RestoreOutcome;
use tessera_i18n::{Message, ids};

use tessera_ui::extension::page_state;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};

use tessera_ui::preferences::pages::rows::{KEY_CAPS, form_row, group_card, key_caps, row_help};
use tessera_ui::preferences::pages::shell;
use tessera_ui::preferences::pages::shortcuts::keycap_titles_on;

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
    heading_id: None,
    header_description_id: pro_ids::UI_HEADER_DESC_WINDOW_SESSIONS,
    icon_name: "app.tesseratiling.Tessera-window-sessions-symbolic",
    glyph: Some("❐"),
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
    requires: Some(crate::access::ProFeature::WindowSessions.feature()),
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
    pub recording: Option<String>,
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

fn group(id: NodeId, gap: Spacing) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        gap: Some(gap),
        ..LayoutSpec::of(NodeKind::Group)
    })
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

fn shortcut_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("copy").child("shortcut")
}

pub fn key_id(page: &NodeId, name: &str) -> NodeId {
    shortcut_id(page, name).child("recorder")
}

pub fn remove_id(page: &NodeId, name: &str) -> NodeId {
    shortcut_id(page, name).child("remove")
}

impl SessionsDraft {
    pub(super) fn selected<'a>(
        &'a self,
        pane: &'a WindowSessionsPaneModel,
    ) -> impl Iterator<Item = u64> + 'a {
        self.picks
            .iter()
            .flatten()
            .filter(|(key, _)| pane.windows.iter().any(|(id, _)| id == key))
            .map(|(key, _)| *key)
    }
}

fn save(
    page: &NodeId,
    draft: &SessionsDraft,
    launches: bool,
    pane: &WindowSessionsPaneModel,
) -> TreeNode {
    let name = save_row(page, "name");
    let name_help = name.child("copy").child("help");
    let launch = save_row(page, "launch");
    let launch_copy = launch.child("copy");
    let field = TreeNode::new(name_field_id(page), NodeKind::TextField)
        .with_accessible_name(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_NAME))
        .with_described_by([name_help.clone()])
        .with_state(NodeState::Text(draft.name.clone()))
        .with_layout(LayoutSpec {
            size: SizeRule::AtLeast(Measure::EntryMinWidth),
            ..LayoutSpec::of(NodeKind::TextField)
        });
    let count = draft.selected(pane).count();
    let caption = if count == 0 {
        TextRef::new(pro_ids::UI_WORKING_PICK)
    } else if count == 1 {
        TextRef::new(pro_ids::UI_WORKING_ONE)
    } else {
        TextRef::new(pro_ids::UI_WORKING_SAVE).arg(
            "count",
            TextArg::Count(i64::try_from(count).unwrap_or(i64::MAX)),
        )
    };
    let save = TreeNode::new(save_id(page), NodeKind::Button)
        .with_text(caption)
        .with_prominent()
        .with_enabled(count > 0 && !draft.name.trim().is_empty());
    let switch = TreeNode::new(launch_id(page), NodeKind::Switch)
        .with_accessible_name(TextRef::new(ids::UI_WINDOW_SESSIONS_LAUNCH_MISSING))
        .with_described_by([launch_copy.child("help")])
        .with_state(NodeState::Checked(launches));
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
    let open = save_row(page, "open-windows");
    let copy = open.child("copy");
    let help = copy.child("help");
    let mut rows = vec![form_row(
        open,
        [
            TreeNode::new(copy.child("available"), NodeKind::Info)
                .with_text(TextRef::new(pro_ids::UI_WORKING_WINDOWS)),
            row_help(
                help.clone(),
                TextRef::new(if pane.windows.is_empty() {
                    pro_ids::UI_WORKING_NONE
                } else {
                    pro_ids::UI_WORKING_WINDOWS_HELP
                }),
            ),
        ],
        [TreeNode::new(choose_id(page), NodeKind::Button)
            .with_anchor("window-sessions.save")
            .with_text(TextRef::new(pro_ids::UI_WORKING_CHOOSE))
            .with_described_by([help])
            .with_prominent()
            .with_enabled(!pane.windows.is_empty())],
    )];
    if let Some(picks) = &draft.picks {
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
    if pane.restoring {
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
    model: &PreferencesModel,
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
        TreeNode::new(restore_id(page, name), NodeKind::Button)
            .with_text(TextRef::new(pro_ids::UI_WORKING_OPEN))
            .with_prominent(),
        TreeNode::new(rename_id(page, name), NodeKind::Button)
            .with_text(TextRef::new(ids::UI_WINDOW_SESSIONS_RENAME)),
        TreeNode::new(delete_id(page, name), NodeKind::Button)
            .with_text(TextRef::new(ids::UI_WINDOW_SESSIONS_DELETE)),
    ];
    if let Some((_, typed)) = draft.renaming.as_ref().filter(|(from, _)| from == name) {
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
    // The refusal has a line of its own: beside the controls it would run on in a wide window.
    let refused = pane.refused.iter().any(|n| n == name).then(|| {
        TreeNode::new(copy.child("refused"), NodeKind::Note)
            .with_text(TextRef::new(pro_ids::UI_WORKING_REFUSED))
            .with_level(Level::Failure)
    });
    let mut line = form_row(
        id.clone(),
        [
            TreeNode::new(copy.child("name"), NodeKind::Info).with_text(TextRef::verbatim(name)),
            row_help(copy.child("details"), details),
            shortcut_line(page, name, pane, draft, model),
        ]
        .into_iter()
        .chain(refused),
        [super::controls_line(id.child("controls"), controls)],
    );
    // The controls wrap or stack under the text when the row has no room for both beside it.
    line.layout.compact = Compact::Stack;
    line.layout.wrap = true;
    if pane.sessions.first() == Some(session) {
        line = line.with_anchor("window-sessions.shortcut");
    }
    line
}

fn shortcut_line(
    page: &NodeId,
    name: &str,
    pane: &WindowSessionsPaneModel,
    draft: &SessionsDraft,
    model: &PreferencesModel,
) -> TreeNode {
    let id = shortcut_id(page, name);
    let keys = pane.shortcuts.get(name);
    let (action, spoken) = if keys.is_some() {
        (pro_ids::UI_WORKING_CHANGE, pro_ids::UI_WORKING_CHANGE_FOR)
    } else {
        (pro_ids::UI_WORKING_SET, pro_ids::UI_WORKING_SET_FOR)
    };
    let named = |key| TextRef::new(key).arg("name", TextArg::Data(name.to_owned()));
    let recording = draft.recording.as_deref() == Some(name);
    let mut controls = Vec::new();
    let caption = keys
        .map(|keys| TextRef::new(ids::UI_VERBATIM).arg("value", TextArg::Shortcut(keys.clone())));
    if let (Some(caption), Some(keys), false) = (&caption, keys, recording) {
        let group = id.child("keys");
        let titles = keycap_titles_on(model.general.terms.modifier_names, keys, &model.localizer());
        let caps = key_caps(&group, titles.into_iter().map(TextRef::verbatim));
        controls.push(
            TreeNode::new(group, NodeKind::Group)
                .with_layout(KEY_CAPS)
                .with_accessible_name(caption.clone())
                .with_children(caps.into_iter().map(|cap| cap.with_decorative(true))),
        );
    }
    let mut recorder = TreeNode::new(key_id(page, name), NodeKind::ShortcutRecorder)
        .with_shortcut_action(TextRef::new(action))
        .with_recording(recording)
        .with_subject(TextRef::verbatim(name))
        .with_accessible_name(named(spoken))
        .with_state(NodeState::Text(keys.cloned().unwrap_or_default()));
    recorder.description = caption;
    controls.push(recorder);
    if keys.is_some() {
        controls.push(
            TreeNode::new(remove_id(page, name), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_WORKING_REMOVE))
                .with_accessible_name(named(pro_ids::UI_WORKING_REMOVE_FOR)),
        );
    }
    super::controls_line(id, controls)
}

fn outcome_text(outcome: &RestoreOutcome) -> Message {
    match outcome {
        RestoreOutcome::Placed => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_PLACED,
        RestoreOutcome::AlreadyPlaced => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_ALREADY_PLACED,
        RestoreOutcome::LaunchedAndPlaced => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_LAUNCHED,
        RestoreOutcome::NotRunning => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_NOT_RUNNING,
        RestoreOutcome::NotLaunchable => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_NOT_LAUNCHABLE,
        RestoreOutcome::Canceled => ids::UI_WORKING_CANCELED,
        RestoreOutcome::MovedByUser => ids::UI_WORKING_MOVED_BY_USER,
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

/// The page, a group under `content`, in this order: save form, saved sessions,
/// the files that cannot be listed, last report.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel, draft: &SessionsDraft) -> TreeNode {
    let id = page_id(content);

    let pane = state(model);
    let sessions = page_sessions(&id, &pane, draft, model);
    let page = group(id.clone(), Spacing::Section)
        .with_child(save(
            &id,
            draft,
            model.general.window_sessions_launch,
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
    model: &PreferencesModel,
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
            .map(|session| row(page, session, pane, draft, model))
            .collect()
    };
    group_card(
        id,
        Some(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_SAVED_HEADING)),
        rows,
    )
    .with_anchor("window-sessions.restore")
}
