// SPDX-License-Identifier: GPL-3.0-or-later
use crate::preferences::{AreaCard, AreaMoveOutcome, AreaWindow, monitor_alternative, text};
use crate::preferences::{OpenWindowRow, OpenWindows, PlacementState, PreferencesModel};

/// The windows a provider lists, or the sentence that says why there are none.
pub fn listed_windows(
    windows: OpenWindows,
    localizer: &tessera_i18n::Localizer,
) -> (Vec<OpenWindowRow>, Option<String>) {
    match windows {
        OpenWindows::Listed(rows) => (rows, None),
        OpenWindows::Unsupported => (Vec::new(), Some(localizer.text("ui-areas-unsupported"))),
        OpenWindows::Failed(detail) => {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("detail", detail);
            (
                Vec::new(),
                Some(localizer.text_with("ui-window-picker-failed", &args)),
            )
        }
    }
}

/// The title over the list of `count` windows of the area (or monitor) `name`.
pub fn group_title(name: &str, count: usize, localizer: &tessera_i18n::Localizer) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("name", name.to_owned());
    args.set("count", count);
    localizer.text_with("ui-areas-group", &args)
}

/// The title over the list of the windows of the card `name`.
pub fn heading_text(name: &str, localizer: &tessera_i18n::Localizer) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("name", name.to_owned());
    localizer.text_with(text::HEADING.as_str(), &args)
}

/// The catalog id of the session page's supporting phrase: the monitors one
/// while the page moves windows between monitors.
pub fn session_description_id(model: &PreferencesModel) -> tessera_i18n::Message {
    if monitor_alternative(model).is_some() {
        tessera_i18n::ids::UI_HEADER_DESC_SESSION_MONITORS
    } else {
        tessera_i18n::ids::UI_HEADER_DESC_SESSION
    }
}

/// The sentence of a non-empty selection of `selected` windows, `hidden` of them
/// outside the list now shown.
pub fn selection_text(
    selected: usize,
    hidden: usize,
    localizer: &tessera_i18n::Localizer,
) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("count", selected);
    args.set("hidden", hidden);
    localizer.text_with(
        if hidden == 0 {
            "ui-areas-selected"
        } else {
            "ui-areas-selected-hidden"
        },
        &args,
    )
}

impl AreaWindow {
    /// The "create rule for this app" action of the row.
    pub fn create_rule_label(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text_with_pairs("ui-areas-create-rule-for", &[("app", self.app.clone())])
    }

    /// The accessible name of the row: app, title (when it has one) and the area `area`.
    pub fn label(&self, area: &str, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("app", self.app.clone());
        args.set("area", area.to_owned());
        match &self.title {
            Some(title) => {
                args.set("title", title.clone());
                localizer.text_with("ui-areas-window-label", &args)
            }
            None => localizer.text_with("ui-areas-window-label-untitled", &args),
        }
    }

    /// The accessible name of the "move to" control of the row.
    pub fn move_label(&self, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("app", self.app.clone());
        localizer.text_with(text::MOVE_TO_FOR.as_str(), &args)
    }

    /// How the row sits: floating or organized in the layout.
    pub fn state_text(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(match self.state {
            PlacementState::Tiled => "ui-areas-organized",
            PlacementState::Floating => "ui-areas-floating",
            PlacementState::FullScreen => "ui-areas-full-screen",
        })
    }
}

impl AreaCard {
    /// How many windows the card holds, as a sentence.
    pub fn counts(&self, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", self.tiled + self.floating);
        localizer.text_with("ui-areas-count", &args)
    }

    /// The mark of the card of the area the session is on; `None` on the others.
    pub fn here_text(&self, localizer: &tessera_i18n::Localizer) -> Option<String> {
        self.here.then(|| localizer.text(text::HERE.as_str()))
    }
}

/// The title of the empty list: no window matches the search, or the area
/// holds no window yet.
pub fn empty_list_text(searching: bool, localizer: &tessera_i18n::Localizer) -> String {
    localizer.text(if searching {
        "ui-areas-empty-search"
    } else {
        "ui-areas-empty-area"
    })
}

/// The hint under the empty title: what to do about it.
pub fn empty_list_hint(searching: bool, localizer: &tessera_i18n::Localizer) -> String {
    localizer.text(if searching {
        text::EMPTY_SEARCH_HINT.as_str()
    } else {
        text::EMPTY_HINT.as_str()
    })
}

impl AreaMoveOutcome {
    /// The report line; `area` is the display name of the destination.
    pub fn message(&self, area: &str, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("moved", self.moved);
        args.set("failed", self.failed);
        args.set("area", area.to_owned());
        args.set("app", self.app.clone().unwrap_or_default());
        localizer.text_with(self.message_id().as_str(), &args)
    }
}
