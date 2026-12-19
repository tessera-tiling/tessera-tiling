// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use std::cell::RefCell;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};
use tessera_ui_qt::platform::shim::Root;

pub(super) const PANEL_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/AreasPanel.qml";

/// The name of the switch of the follow control `control` in the page.
pub(super) fn follow(control: ControlId) -> String {
    format!("areas-follow-{}", control.id())
}

pub(super) type Changes = Rc<RefCell<Vec<PreferencesChange>>>;

pub(super) fn placed(
    app: &str,
    title: Option<&str>,
    window: u64,
    area: u32,
    floating: bool,
) -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: title.map(str::to_owned),
        placement: Some(WindowPlacement {
            output: None,
            state: if floating {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// A model with three workspaces, the session on the first.
pub(super) fn model() -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model
}

/// Firefox and Mail on the first workspace, a floating Calc on the second; the fourth
/// window has no known area and is not listed.
pub(super) fn windows() -> OpenWindows {
    OpenWindows::Listed(vec![
        placed("Firefox", Some("Docs"), 1, 0, false),
        placed("Mail", Some("Inbox"), 2, 0, false),
        placed("Calc", None, 3, 1, true),
        OpenWindowRow {
            identity: tessera_core::model::ApplicationIdentity::from_wm_class("Ghost"),
            app_name: None,
            size: None,
            app: "Ghost".into(),
            instance: "ghost".into(),
            title: None,
            placement: None,
            workspace: None,
        },
    ])
}

pub(super) fn on_output(app: &str, window: u64, output: u32) -> OpenWindowRow {
    let mut row = placed(app, None, window, 0, false);
    if let Some(placement) = row.placement.as_mut() {
        placement.output = Some(output);
    }
    row
}

/// Opens the page as the window does: state first, then the QML file. A move of a window
/// in `refused` is refused, the follow switch is not saved; every change is recorded.
pub(super) fn open_at(
    url: &str,
    build: fn() -> PreferencesModel,
    open_windows: OpenWindows,
    refused: &[u64],
) -> (Root, Changes) {
    open_in(
        &tessera_i18n::Localizer::with_locale("en"),
        url,
        build,
        open_windows,
        refused,
    )
}

/// `open_at` with the window speaking the language of `localizer`.
pub(super) fn open_in(
    localizer: &Localizer,
    url: &str,
    build: fn() -> PreferencesModel,
    open_windows: OpenWindows,
    refused: &[u64],
) -> (Root, Changes) {
    let refused = refused.to_vec();
    let window = OpenWindow::builder()
        .locale(localizer.locale())
        .model(build())
        .windows(open_windows)
        .judge(move |change, _| {
            let refuse = matches!(
                change,
                PreferencesChange::MoveWindowToArea { window, .. } if refused.contains(&window.raw())
            );
            let unsaved = matches!(
                change,
                PreferencesChange::SetFollowSpaceThrownWindows(_)
                    | PreferencesChange::SetWorkspaceLayout { .. }
            );
            if unsaved {
                Err(ChangeFailure::NotSaved {
                    message: "could not save".to_owned(),
                    detail: "disk full".to_owned(),
                })
            } else if refuse {
                Err(ChangeFailure::Rejected("no such window".to_owned()))
            } else {
                Ok(())
            }
        })
        .open_at(url);
    (window.root, window.sent)
}

pub(super) fn open(open_windows: OpenWindows, refused: &[u64]) -> (Root, Changes) {
    open_at(PANEL_URL, model, open_windows, refused)
}

/// `text` without the Unicode isolation marks Fluent puts around placeables.
pub(super) fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

pub(super) fn data(root: Root) -> serde_json::Value {
    serde_json::from_str(&root.text("areas-controller", "data")).expect("the page data")
}

pub(super) fn click(root: Root, object: &str) {
    assert!(root.emit(object, "clicked"), "no control named {object}");
    support::settle();
}

pub(super) fn select(root: Root, window: u64) {
    assert!(
        root.emit(&format!("areas-window-{window}"), "toggled"),
        "window {window} is not listed"
    );
    support::settle();
}

/// The node of the page tree whose id ends with `suffix` (`/board/card:0`), `None` when the tree has none.
pub(super) fn find(root: Root, suffix: &str) -> Option<serde_json::Value> {
    fn walk(node: &serde_json::Value, suffix: &str) -> Option<serde_json::Value> {
        if node["id"].as_str().is_some_and(|id| id.ends_with(suffix)) {
            return Some(node.clone());
        }
        node["children"]
            .as_array()?
            .iter()
            .find_map(|child| walk(child, suffix))
    }
    walk(&data(root)["tree"], suffix)
}

/// The text of the node ending `suffix`, as the peer realized it.
pub(super) fn node_text(root: Root, suffix: &str) -> String {
    let node = find(root, suffix).unwrap_or_else(|| panic!("no node {suffix}"));
    plain(node["text"].as_str().unwrap_or_default())
}

/// The parts of the one-line caption of the card `card` (`a · b · c`), in order.
pub(super) fn lines(root: Root, card: &str) -> Vec<String> {
    let caption = find(root, &format!("/board/card:{card}/caption")).expect("the caption");
    plain(caption["text"].as_str().unwrap())
        .split(" · ")
        .map(str::to_owned)
        .collect()
}

/// The texts of the options of the pop-up node ending `suffix`, and the one chosen.
pub(super) fn options(root: Root, suffix: &str) -> (Vec<String>, Option<u64>) {
    let node = find(root, suffix).unwrap_or_else(|| panic!("no node {suffix}"));
    let texts = node["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|option| option["text"].as_str().unwrap().to_owned())
        .collect();
    (texts, node["selected"].as_u64())
}

/// The initials on the miniature of the card `card`, of its `tiled` or `floating` pieces.
pub(super) fn letters(root: Root, card: &str, group: &str) -> Vec<String> {
    let thumbnail = find(root, &format!("/board/card:{card}/thumbnail")).unwrap();
    thumbnail["miniature"][group]
        .as_array()
        .unwrap()
        .iter()
        .map(|piece| piece["letter"].as_str().unwrap().to_owned())
        .collect()
}

/// The windows the list shows now: the rows of the `windows` node of the tree.
pub(super) fn listed(root: Root) -> Vec<u64> {
    find(root, "/windows")
        .map(|list| {
            list["children"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["name"] == "row")
                .map(|row| row["key"].as_str().unwrap().parse().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

/// Firefox on the left monitor, Mail on the right one.
pub(super) fn on_monitors() -> OpenWindows {
    OpenWindows::Listed(vec![on_output("Firefox", 1, 7), on_output("Mail", 2, 9)])
}
