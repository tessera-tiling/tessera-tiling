// SPDX-License-Identifier: Elastic-2.0
//! Display values of a conflict without changing either saved side.

use super::{pro_ids, shown_name, shown_value};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::toolkit::component::{TextArg, TextRef};

/// A script is identified by its manifest id. Never load code to name a conflict.
fn cycle(model: &PreferencesModel, value: &serde_json::Value) -> (TextArg, bool) {
    let localizer = model.localizer();
    let mut removed = false;
    let mut names = Vec::new();
    for item in value
        .as_array()
        .map_or(std::slice::from_ref(value), Vec::as_slice)
    {
        let raw = item.as_str().unwrap_or_default();
        let name = if let Some(id) = tessera_core::layout::LayoutId::from_key(raw) {
            tessera_ui::preferences::layout_label(id, &localizer)
        } else {
            let script = model
                .layouts
                .custom_layouts
                .iter()
                .find(|row| row.id == raw);
            let label = script.map_or(raw, |row| row.name.as_str());
            let clean = shown_name(label);
            removed |= clean != label;
            if clean.trim().is_empty() {
                localizer.text(pro_ids::UI_SYNC_UNKNOWN.as_str())
            } else if script.is_some() {
                clean
            } else {
                TextRef::new(pro_ids::UI_SYNC_UNKNOWN_ID)
                    .arg("id", TextArg::Data(clean))
                    .resolve(&localizer)
            }
        };
        names.push(name);
    }
    if names.is_empty() {
        return (
            TextArg::Text(TextRef::new(pro_ids::UI_SYNC_EMPTY_CYCLE)),
            false,
        );
    }
    (TextArg::Data(names.join(", ")), removed)
}

pub(super) fn conflict_value(
    model: &PreferencesModel,
    key: &str,
    value: Option<&serde_json::Value>,
) -> (TextArg, bool) {
    let Some(value) = value else {
        return (TextArg::Text(TextRef::new(pro_ids::CLI_SYNC_ABSENT)), false);
    };
    match key {
        "layouts" => cycle(model, value),
        "window-margin-size" if value.is_number() => {
            let unit = tessera_ui::preferences::length_unit_message_on(model.general.terms);
            let size = TextRef::new(pro_ids::UI_SYNC_SIZE)
                .arg("value", TextArg::Data(value.to_string()))
                .arg("unit", TextArg::Text(TextRef::new(unit)));
            (TextArg::Text(size), false)
        }
        _ => {
            let (text, removed) = shown_value(value);
            (TextArg::Data(text), removed)
        }
    }
}
