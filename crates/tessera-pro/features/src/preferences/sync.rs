// SPDX-License-Identifier: Elastic-2.0
//! The Sync page of the Preferences window: the folder the shared settings go through, this
//! machine's label, the status of the last export and import, the machines seen and the keys
//! that changed on two machines at once.

use crate::i18n::ids as pro_ids;
use tessera_i18n::ids;

use tessera_ui::extension::page_state;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::notices::banner;
use tessera_ui::preferences::pages::rows::{form_row, group_card};
use tessera_ui::preferences::pages::shell;

use super::sync_pane::{SyncComputer, SyncPaneModel};
use tessera_core::sync::snapshot::FORMAT;
use tessera_core::text::{is_hostile, sanitize_text};
use tessera_ui::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, Symbol, TextArg, TextRef, TreeNode,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule};
use tessera_ui::toolkit::names::{Measure, Spacing};

/// The navigation row of the Sync section, in the Pro group.
pub static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "sync",
    title_id: pro_ids::UI_TAB_SYNC,
    header_description_id: pro_ids::UI_HEADER_DESC_SYNC,
    icon_name: "app.tesseratiling.Tessera-sync-symbolic",
    glyph: Some("⇅"),
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
    requires: Some(crate::access::ProFeature::ConfigSync.feature()),
    offered,
};

/// The Sync section.
pub const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// The Sync rows the search reaches while sync is offered.
const ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control("sync.folder", crate::i18n::ids::UI_SYNC_FOLDER, &[]).when_offered(),
    SearchAnchor::control("sync.now", crate::i18n::ids::UI_SYNC_NOW, &[]).when_offered(),
    // The conflicts list is drawn only while there is a conflict.
    SearchAnchor::control("sync.conflicts", crate::i18n::ids::UI_SYNC_CONFLICTS, &[])
        .when_offered()
        .shown_when(|model| !state(model).conflicts.is_empty()),
];

fn offered(model: &PreferencesModel) -> bool {
    model.pages.contains_key(SECTION.id())
}

/// The state of the page the session filled in `model`.
#[must_use]
pub fn state(model: &PreferencesModel) -> SyncPaneModel {
    page_state(model, SECTION)
}

/// The id of the page under `content`.
#[must_use]
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SECTION.id())
}

fn folder_row(page: &NodeId) -> NodeId {
    page.child("folder").child("card").keyed("row", "path")
}

/// The line of the two buttons, a level under the row: GTK flows a line the row itself holds,
/// so it would not stack in the compact form.
fn folder_buttons(page: &NodeId) -> NodeId {
    folder_row(page).child("controls").child("line")
}

fn status_row(page: &NodeId) -> NodeId {
    page.child("status").child("card").keyed("row", "machine")
}

fn conflict_row(page: &NodeId, key: &str) -> NodeId {
    page.child("conflicts").child("card").keyed("conflict", key)
}

/// The label that shows the confirmed folder.
#[must_use]
pub fn folder_path_id(page: &NodeId) -> NodeId {
    folder_row(page).child("copy").child("path")
}

/// The button that opens the native folder chooser.
#[must_use]
pub fn choose_id(page: &NodeId) -> NodeId {
    folder_buttons(page).child("choose")
}

/// The button that turns sync off.
#[must_use]
pub fn disable_id(page: &NodeId) -> NodeId {
    folder_buttons(page).child("disable-sync")
}

/// The button that exports and imports at once.
#[must_use]
pub fn now_id(page: &NodeId) -> NodeId {
    status_row(page).child("now")
}

/// The button that settles the conflict on `key` with the other machine's value when `remote`,
/// with this machine's otherwise.
#[must_use]
pub fn take_id(page: &NodeId, key: &str, remote: bool) -> NodeId {
    conflict_row(page, key)
        .child("controls")
        .child(if remote { "remote" } else { "local" })
}

/// The button that closes the notice about what came back.
#[must_use]
pub fn close_restored_id(page: &NodeId) -> NodeId {
    page.keyed("banner", "restored").child("action")
}

/// The conflict key the button `node` settles and whether it takes the remote value, `None` for
/// any other node.
#[must_use]
pub fn conflict_of(page: &NodeId, sync: &SyncPaneModel, node: &NodeId) -> Option<(String, bool)> {
    sync.conflicts.iter().find_map(|conflict| {
        let key = &conflict.key;
        [false, true]
            .into_iter()
            .find(|remote| take_id(page, key, *remote) == *node)
            .map(|remote| (key.clone(), remote))
    })
}

fn group(id: NodeId, gap: Spacing) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        gap: Some(gap),
        ..LayoutSpec::of(NodeKind::Group)
    })
}

fn note(id: NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(id, NodeKind::Note).with_text(text)
}

fn names(list: &[String]) -> TextArg {
    TextArg::Data(list.join(", "))
}

fn minutes(value: u64) -> TextArg {
    TextArg::Count(i64::try_from(value).unwrap_or(i64::MAX))
}

fn hero(page: &NodeId) -> TreeNode {
    let id = page.child("hero");
    group(id.clone(), Spacing::Heading)
        .with_child(
            TreeNode::new(id.child("heading"), NodeKind::Info)
                .with_text(TextRef::new(pro_ids::UI_SYNC_HEADING))
                .with_symbol(Symbol::Section(SECTION))
                .with_heading(HeadingLevel::Two),
        )
        .with_child(
            note(
                id.child("description"),
                TextRef::new(pro_ids::UI_SYNC_DESCRIPTION),
            )
            .with_layout(LayoutSpec {
                size: SizeRule::Fill,
                ..LayoutSpec::description()
            }),
        )
}

fn folder(page: &NodeId, sync: &SyncPaneModel) -> TreeNode {
    let text = sync.folder.as_ref().map_or_else(
        || TextRef::new(pro_ids::UI_SYNC_FOLDER_UNSET),
        |folder| TextRef::verbatim(folder.clone()),
    );
    let path = TreeNode::new(folder_path_id(page), NodeKind::Info)
        .with_text(text)
        .with_selectable(true);
    let choose = TreeNode::new(choose_id(page), NodeKind::Button)
        .with_text(TextRef::new(if sync.folder.is_some() {
            pro_ids::UI_SYNC_CHANGE
        } else {
            ids::UI_FOLDER_CHOOSER_TITLE
        }))
        .with_anchor("sync.folder")
        .with_prominent();
    let disable = sync.enabled.then(|| {
        TreeNode::new(disable_id(page), NodeKind::Button)
            .with_text(TextRef::new(pro_ids::UI_SYNC_DISABLE))
            .with_read_only()
            .with_look(Look::Borderless)
    });
    let row = folder_row(page);
    let buttons = TreeNode::new(folder_buttons(page), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Start,
            gap: Some(Spacing::Tight),
            compact: Compact::Stack,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(std::iter::once(choose).chain(disable));
    let controls = TreeNode::new(row.child("controls"), NodeKind::Group).with_child(buttons);
    // The prototype stacks this row (`.row.stack`): the path, then its buttons under it.
    let mut copy = vec![path];
    if sync.folder.is_none() {
        copy.push(note(
            row.child("copy").child("start"),
            TextRef::new(pro_ids::UI_SYNC_START),
        ));
    }
    let stacked = form_row(row, copy, [controls]).with_layout(LayoutSpec {
        axis: Axis::Vertical,
        align: Align::Start,
        gap: Some(Spacing::Stacked),
        ..LayoutSpec::of(NodeKind::ListRow)
    });
    group_card(
        page.child("folder"),
        Some(TextRef::new(crate::i18n::ids::UI_SYNC_FOLDER)),
        vec![stacked],
    )
}

/// `name`, which another computer chose, without a character that forges or reorders a line.
pub(crate) fn shown_name(name: &str) -> String {
    sanitize_text(name, usize::MAX)
}

/// The value of a conflict, which can be the text of a file with its lines, and whether a
/// character was taken out of it. The line ending of Windows is no such character.
pub(crate) fn shown_value(value: &serde_json::Value) -> (String, bool) {
    let text = value
        .as_str()
        .map_or_else(|| value.to_string(), |text| text.replace("\r\n", "\n"));
    let hidden = |c: char| !matches!(c, '\n' | '\t') && is_hostile(c);
    (text.replace(hidden, ""), text.contains(hidden))
}

pub(crate) fn computer_lines(
    computer: &SyncComputer,
    folder: &str,
    now: u64,
) -> (String, Vec<TextRef>) {
    let prefix: String = computer.machine.chars().take(8).collect();
    let mut name = if computer.label.trim().is_empty() {
        prefix.clone()
    } else {
        computer.label.clone()
    };
    if let Some(system) = &computer.system {
        name.push_str(&format!(" · {system}"));
    }
    let mut lines = Vec::new();
    if computer.format < FORMAT {
        if let Ok(seconds) = i64::try_from(computer.written_at_unix)
            && let Ok(time) = jiff::Timestamp::from_second(seconds)
        {
            lines.push(
                TextRef::new(pro_ids::UI_SYNC_SAVED)
                    .arg("date", TextArg::Data(time.strftime("%Y-%m-%d").to_string())),
            );
        }
        lines.push(TextRef::new(pro_ids::UI_SYNC_UPDATE_OTHER));
        let dir = std::path::Path::new(folder)
            .join("Tessera")
            .join("machines");
        lines.push(
            TextRef::new(pro_ids::UI_SYNC_RETIRE)
                .arg("id", TextArg::Data(prefix))
                .arg("path", TextArg::Data(dir.display().to_string())),
        );
    } else if computer.format > FORMAT {
        lines.push(TextRef::new(pro_ids::UI_SYNC_NEWER));
    } else if let Some(at) = computer.imported_at {
        lines.push(
            TextRef::new(pro_ids::UI_SYNC_RECEIVED)
                .arg("minutes", minutes(now.saturating_sub(at) / 60)),
        );
    }
    (name, lines)
}

fn status(page: &NodeId, sync: &SyncPaneModel) -> TreeNode {
    let row = status_row(page);
    let copy = row.child("copy");
    let state = if sync.unreachable {
        TextRef::new(pro_ids::UI_SYNC_UNREACHABLE)
    } else if sync.machines.iter().any(|m| m.format > FORMAT) {
        TextRef::new(pro_ids::UI_SYNC_UPDATE_HERE)
    } else if sync.machines.iter().any(|m| m.format < FORMAT) {
        TextRef::new(pro_ids::UI_SYNC_WAIT_UPDATE)
    } else if !sync.waiting.is_empty() {
        TextRef::new(pro_ids::UI_SYNC_STATUS_WAITING_CLIENT).arg("machines", names(&sync.waiting))
    } else if !sync.conflicts.is_empty() {
        TextRef::new(pro_ids::UI_SYNC_CONFLICTS)
    } else {
        TextRef::new(pro_ids::UI_SYNC_STATUS_IDLE)
    };
    let lines = sync
        .machine
        .as_ref()
        .map(|label| {
            TreeNode::new(copy.child("machine"), NodeKind::Info).with_text(
                TextRef::new(pro_ids::UI_SYNC_MACHINE_LABEL)
                    .arg("label", TextArg::Data(label.clone())),
            )
        })
        .into_iter()
        .chain([note(copy.child("state"), state).with_live(Live::Polite)])
        .chain(exchange(&copy, sync))
        .chain(sync.last_error.as_ref().map(|error| {
            note(copy.child("error"), TextRef::verbatim(shown_name(error)))
                .with_level(Level::Failure)
                .with_live(Live::Polite)
        }));
    let now = TreeNode::new(now_id(page), NodeKind::Button)
        .with_text(TextRef::new(crate::i18n::ids::UI_SYNC_NOW))
        .with_anchor("sync.now");
    let mut rows = vec![form_row(row, lines, [now])];
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for computer in &sync.machines {
        let (name, details) =
            computer_lines(computer, sync.folder.as_deref().unwrap_or_default(), now);
        let row = page
            .child("status")
            .child("card")
            .keyed("computer", &computer.machine);
        let title = TreeNode::new(row.child("copy").child("name"), NodeKind::Info)
            .with_text(TextRef::verbatim(name));
        let copy = std::iter::once(title).chain(
            details
                .into_iter()
                .enumerate()
                .map(|(i, t)| note(row.child("copy").keyed("line", i.to_string()), t)),
        );
        rows.push(form_row(row.clone(), copy, []));
    }
    if sync.machines.is_empty() && sync.enabled && !sync.unreachable {
        let row = page.child("status").child("card").child("alone");
        rows.push(form_row(
            row.clone(),
            [note(
                row.child("copy").child("text"),
                TextRef::new(pro_ids::UI_SYNC_ALONE),
            )],
            [],
        ));
    }
    super::list_card(
        page.child("status"),
        Some(TextRef::new(pro_ids::UI_SYNC_COMPUTERS)),
        rows,
    )
}

/// The last export and the last import, on one line when both are known.
fn exchange(copy: &NodeId, sync: &SyncPaneModel) -> Option<TreeNode> {
    let export = sync
        .last_export_minutes
        .map(|value| TextRef::new(pro_ids::UI_SYNC_LAST_EXPORT).arg("minutes", minutes(value)));
    let import = sync
        .last_import_minutes
        .map(|value| TextRef::new(pro_ids::UI_SYNC_LAST_IMPORT).arg("minutes", minutes(value)));
    let text = match (export, import) {
        (Some(export), Some(import)) => TextRef::new(pro_ids::UI_SYNC_LAST_EXCHANGE)
            .arg("export", TextArg::Text(export))
            .arg("import", TextArg::Text(import)),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => return None,
    };
    Some(note(copy.child("exchange"), text))
}

fn conflicts(page: &NodeId, sync: &SyncPaneModel) -> Option<TreeNode> {
    if sync.conflicts.is_empty() {
        return None;
    }
    let rows = sync
        .conflicts
        .iter()
        .map(|conflict| {
            let key = &conflict.key;
            let row = conflict_row(page, key);
            let name =
                TreeNode::new(row.child("copy").child("key"), NodeKind::Info).with_text(match key
                    .as_str()
                {
                    "window-margin-size" => TextRef::new(pro_ids::UI_SYNC_GAP),
                    "layouts" => TextRef::new(pro_ids::UI_SYNC_LAYOUTS),
                    _ => TextRef::verbatim(shown_name(key)),
                });
            let copy = row.child("copy");
            let mut lines = vec![name];
            for (side, below, text, value) in [
                (
                    "here",
                    "here-removed",
                    TextRef::new(pro_ids::UI_SYNC_HERE),
                    &conflict.local,
                ),
                (
                    "there",
                    "there-removed",
                    TextRef::new(pro_ids::UI_SYNC_THERE)
                        .arg("label", TextArg::Data(conflict.label.clone())),
                    &conflict.remote,
                ),
            ] {
                let (value, removed) = match value {
                    None => (TextArg::Text(TextRef::new(pro_ids::CLI_SYNC_ABSENT)), false),
                    Some(value) => {
                        let (text, removed) = shown_value(value);
                        (TextArg::Data(text), removed)
                    }
                };
                lines.push(note(copy.child(side), text.arg("value", value)));
                if removed {
                    lines.push(note(
                        copy.child(below),
                        TextRef::new(pro_ids::UI_SYNC_REMOVED),
                    ));
                }
            }
            let take = |remote: bool, text| {
                TreeNode::new(take_id(page, key, remote), NodeKind::Button).with_text(if remote {
                    TextRef::new(text).arg("label", TextArg::Data(conflict.label.clone()))
                } else {
                    TextRef::new(text)
                })
            };
            let mut line = form_row(
                row.clone(),
                lines,
                [super::controls_line(
                    row.child("controls"),
                    [
                        take(false, pro_ids::UI_SYNC_TAKE_LOCAL),
                        take(true, pro_ids::UI_SYNC_TAKE_REMOTE),
                    ],
                )],
            );
            // The buttons are wider than the narrow window in several languages.
            line.layout.compact = Compact::Stack;
            line
        })
        .collect();
    Some(
        super::list_card(
            page.child("conflicts"),
            Some(TextRef::new(crate::i18n::ids::UI_SYNC_CONFLICTS)),
            rows,
        )
        .with_anchor("sync.conflicts"),
    )
}

fn lists(page: &NodeId, model: &PreferencesModel) -> [TreeNode; 2] {
    use pro_ids::*;
    use tessera_ui::preferences::{ModifierNames, modifier_label};
    let localizer = model.localizer();
    let card = |id: &'static str, title, items: &[_]| {
        let id = page.child(id);
        let rows = items
            .iter()
            .enumerate()
            .map(|(i, key)| {
                let row = id.child("card").keyed("item", i.to_string());
                let mut lines = vec![
                    TreeNode::new(row.child("copy").child("label"), NodeKind::Info)
                        .with_text(TextRef::new(*key)),
                ];
                if *key == UI_SYNC_SHORTCUTS
                    && let Some(keys) = &model.shortcuts.modifier_groups[0]
                {
                    for (system, names) in [
                        ("macOS", ModifierNames::Glyphs),
                        ("Windows", ModifierNames::Win),
                        ("Linux", ModifierNames::Super),
                    ] {
                        let labels = keys
                            .iter()
                            .map(|k| modifier_label(k, names, &localizer))
                            .collect::<Vec<_>>()
                            .join(" + ");
                        lines.push(note(
                            row.child("copy").child(system),
                            TextRef::verbatim(format!("{system} · {labels}")),
                        ));
                    }
                }
                form_row(row, lines, [])
            })
            .collect();
        group_card(id, Some(TextRef::new(title)), rows)
    };
    [
        card(
            "shared",
            UI_SYNC_SHARED,
            &[
                UI_SYNC_LAYOUTS,
                UI_SYNC_RULES,
                UI_SYNC_GAP,
                UI_SYNC_SHORTCUTS,
                UI_SYNC_SESSIONS,
            ],
        ),
        card(
            "local",
            UI_SYNC_LOCAL,
            &[
                UI_SYNC_MONITORS,
                UI_SYNC_EDGES,
                UI_SYNC_STYLE,
                UI_SYNC_TILING,
                UI_SYNC_PATHS,
                UI_SYNC_PERMISSIONS,
            ],
        ),
    ]
}

/// The shared page tree for every provider.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel) -> TreeNode {
    let id = page_id(content);
    let sync = &state(model);
    let band = (!sync.conflicts.is_empty()).then(|| {
        note(
            id.child("conflict-notice"),
            TextRef::new(pro_ids::UI_SYNC_CONFLICT_NOTICE),
        )
        .with_level(Level::Warning)
        .with_live(Live::Polite)
    });
    let restored = (!sync.restored.is_empty()).then(|| {
        let lines = std::iter::once(TextRef::new(pro_ids::UI_SYNC_RESTORED)).chain(
            sync.restored
                .iter()
                .map(|path| TextRef::verbatim(shown_name(path))),
        );
        let close = TextRef::new(ids::UI_BUTTON_CLOSE);
        banner(&id, "restored", Level::Warning, lines, Some(close))
    });
    let privacy = note(
        id.child("privacy"),
        TextRef::new(pro_ids::UI_SYNC_PRIVACY_NOTE),
    )
    .with_layout(LayoutSpec {
        max_width: Some(Measure::ParagraphMaxWidth),
        ..LayoutSpec::of(NodeKind::Note)
    });
    let page = group(id.clone(), Spacing::Section)
        .with_child(hero(&id))
        .with_children(restored)
        .with_children(band)
        .with_children(conflicts(&id, sync))
        .with_child(folder(&id, sync))
        .with_child(status(&id, sync))
        .with_children(lists(&id, model))
        .with_child(privacy);
    shell::headed(page, SECTION, model, None)
}
