// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout table and the localized names the window and the actions show:
//! layouts, output scopes and workspaces.

use crate::toolkit::component::TextRef;
use tessera_core::layout::LayoutId;
use tessera_i18n::FluentArgs;
use tessera_i18n::Localizer;

/// One row of the layout table.
///
/// `action` is the suffix of the named application action (`layout-tall`),
/// `message_id` is the catalog id with the localized display name and
/// `description_id` the one with the sentence that says what the layout does.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct LayoutEntry {
    pub id: LayoutId,
    pub action: &'static str,
    pub message: tessera_i18n::Message,
    pub description: tessera_i18n::Message,
}

impl<'de> serde::Deserialize<'de> for LayoutEntry {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Fields {
            id: LayoutId,
            action: String,
            message: tessera_i18n::Message,
            description: tessera_i18n::Message,
        }
        let fields = Fields::deserialize(reader)?;
        Ok(Self {
            id: fields.id,
            action: crate::preferences::wire::interned::text(
                serde::de::value::StringDeserializer::<D::Error>::new(fields.action),
            )?,
            message: fields.message,
            description: fields.description,
        })
    }
}

const fn make_layout_entry(
    id: LayoutId,
    action: &'static str,
    message: tessera_i18n::Message,
    description: tessera_i18n::Message,
) -> LayoutEntry {
    LayoutEntry {
        id,
        action,
        message,
        description,
    }
}

macro_rules! layout_entry {
    ($id:ident, $slug:literal, $message:expr, $description:expr) => {
        make_layout_entry(
            LayoutId::$id,
            concat!("layout-", $slug),
            $message,
            $description,
        )
    };
}

/// Returns the table row for `layout`.
pub const fn layout_entry(layout: LayoutId) -> &'static LayoutEntry {
    &LAYOUT_ENTRIES[layout as usize]
}

/// The layouts the preferences window lists, in display order.
///
/// The order matches [`LayoutId::ALL`] and [`tessera_core::layout::LAYOUT_META`],
/// allowing $O(1)$ indexing by discriminant.
pub const LAYOUT_ENTRIES: [LayoutEntry; 20] = [
    layout_entry!(
        Tall,
        "tall",
        tessera_i18n::ids::UI_LAYOUT_TALL,
        tessera_i18n::ids::UI_LAYOUT_TALL_DESCRIPTION
    ),
    layout_entry!(
        TallRight,
        "tall-right",
        tessera_i18n::ids::UI_LAYOUT_TALL_RIGHT,
        tessera_i18n::ids::UI_LAYOUT_TALL_RIGHT_DESCRIPTION
    ),
    layout_entry!(
        Wide,
        "wide",
        tessera_i18n::ids::UI_LAYOUT_WIDE,
        tessera_i18n::ids::UI_LAYOUT_WIDE_DESCRIPTION
    ),
    layout_entry!(
        TwoPane,
        "two-pane",
        tessera_i18n::ids::UI_LAYOUT_TWO_PANE,
        tessera_i18n::ids::UI_LAYOUT_TWO_PANE_DESCRIPTION
    ),
    layout_entry!(
        TwoPaneRight,
        "two-pane-right",
        tessera_i18n::ids::UI_LAYOUT_TWO_PANE_RIGHT,
        tessera_i18n::ids::UI_LAYOUT_TWO_PANE_RIGHT_DESCRIPTION
    ),
    layout_entry!(
        ThreeColumnLeft,
        "three-column-left",
        tessera_i18n::ids::UI_LAYOUT_THREE_COLUMN_LEFT,
        tessera_i18n::ids::UI_LAYOUT_THREE_COLUMN_LEFT_DESCRIPTION
    ),
    layout_entry!(
        MiddleWide,
        "middle-wide",
        tessera_i18n::ids::UI_LAYOUT_MIDDLE_WIDE,
        tessera_i18n::ids::UI_LAYOUT_MIDDLE_WIDE_DESCRIPTION
    ),
    layout_entry!(
        ThreeColumnRight,
        "three-column-right",
        tessera_i18n::ids::UI_LAYOUT_THREE_COLUMN_RIGHT,
        tessera_i18n::ids::UI_LAYOUT_THREE_COLUMN_RIGHT_DESCRIPTION
    ),
    layout_entry!(
        FourColumnLeft,
        "four-column-left",
        tessera_i18n::ids::UI_LAYOUT_FOUR_COLUMN_LEFT,
        tessera_i18n::ids::UI_LAYOUT_FOUR_COLUMN_LEFT_DESCRIPTION
    ),
    layout_entry!(
        FourColumnRight,
        "four-column-right",
        tessera_i18n::ids::UI_LAYOUT_FOUR_COLUMN_RIGHT,
        tessera_i18n::ids::UI_LAYOUT_FOUR_COLUMN_RIGHT_DESCRIPTION
    ),
    layout_entry!(
        Maximized,
        "maximized",
        tessera_i18n::ids::UI_LAYOUT_MAXIMIZED,
        tessera_i18n::ids::UI_LAYOUT_MAXIMIZED_DESCRIPTION
    ),
    layout_entry!(
        Column,
        "column",
        tessera_i18n::ids::UI_LAYOUT_COLUMN,
        tessera_i18n::ids::UI_LAYOUT_COLUMN_DESCRIPTION
    ),
    layout_entry!(
        Row,
        "row",
        tessera_i18n::ids::UI_LAYOUT_ROW,
        tessera_i18n::ids::UI_LAYOUT_ROW_DESCRIPTION
    ),
    layout_entry!(
        Floating,
        "floating",
        tessera_i18n::ids::UI_LAYOUT_FLOATING,
        tessera_i18n::ids::UI_LAYOUT_FLOATING_DESCRIPTION
    ),
    layout_entry!(
        WidescreenTall,
        "widescreen-tall",
        tessera_i18n::ids::UI_LAYOUT_WIDESCREEN_TALL,
        tessera_i18n::ids::UI_LAYOUT_WIDESCREEN_TALL_DESCRIPTION
    ),
    layout_entry!(
        WidescreenTallRight,
        "widescreen-tall-right",
        tessera_i18n::ids::UI_LAYOUT_WIDESCREEN_TALL_RIGHT,
        tessera_i18n::ids::UI_LAYOUT_WIDESCREEN_TALL_RIGHT_DESCRIPTION
    ),
    layout_entry!(
        Bsp,
        "bsp",
        tessera_i18n::ids::UI_LAYOUT_BSP,
        tessera_i18n::ids::UI_LAYOUT_BSP_DESCRIPTION
    ),
    layout_entry!(
        Grid,
        "grid",
        tessera_i18n::ids::UI_LAYOUT_GRID,
        tessera_i18n::ids::UI_LAYOUT_GRID_DESCRIPTION
    ),
    layout_entry!(
        Centered,
        "centered",
        tessera_i18n::ids::UI_LAYOUT_CENTERED,
        tessera_i18n::ids::UI_LAYOUT_CENTERED_DESCRIPTION
    ),
    layout_entry!(
        AdaptiveColumns,
        "adaptive-columns",
        tessera_i18n::ids::UI_LAYOUT_ADAPTIVE_COLUMNS,
        tessera_i18n::ids::UI_LAYOUT_ADAPTIVE_COLUMNS_DESCRIPTION
    ),
];

/// Fluent catalog id for one layout (`ui-layout-<preview slug>`).
pub const fn layout_message(layout: LayoutId) -> tessera_i18n::Message {
    layout_entry(layout).message
}

/// Localized display name for one layout.
pub fn layout_label(layout: LayoutId, localizer: &Localizer) -> String {
    localizer.text(layout_message(layout).as_str())
}

/// Localized sentence that says what one layout does.
pub fn layout_description(layout: LayoutId, localizer: &Localizer) -> String {
    localizer.text(layout_entry(layout).description.as_str())
}

/// Localized layout list, paired with the core identifiers.
pub fn layout_display_names(localizer: &Localizer) -> Vec<(LayoutId, String)> {
    LAYOUT_ENTRIES
        .iter()
        .map(|entry| (entry.id, localizer.text(entry.message.as_str())))
        .collect()
}

/// Localized label for one output in the scope selector.
pub fn scope_output_label(localizer: &Localizer, output: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("name", output);

    localizer.text_with("ui-action-scope-output-named", &args)
}

/// The name a monitor is listed by: `name`, as the adapter read it, or the localized
/// numbered fallback built from the raw output `id` when the name is missing or blank.
pub fn monitor_display_name(localizer: &Localizer, id: u64, name: &str) -> String {
    if !name.trim().is_empty() {
        return name.to_owned();
    }
    let mut args = FluentArgs::new();
    args.set("number", id.to_string());

    localizer.text_with("ui-monitor-fallback-name", &args)
}

/// The 1-based display ordinal of a 0-based index.
pub(crate) fn display_ordinal(index: impl TryInto<u64>) -> i64 {
    let index = index.try_into().unwrap_or(u64::MAX);
    i64::try_from(index).map_or(i64::MAX, |index| index.saturating_add(1))
}

/// The name a workspace is listed by: `name`, the one the window manager gave
/// the 0-based `workspace`, as given, or the localized numbered fallback when
/// that name is missing or blank.
///
/// The one fallback of the controller, which fills
/// [`super::WorkspaceLayoutRow::name`], and of the window, which takes rows from
/// whoever builds the model.
pub fn workspace_display_name(localizer: &Localizer, workspace: u32, name: Option<&str>) -> String {
    match name {
        Some(name) if !name.trim().is_empty() => name.to_owned(),
        _ => tessera_i18n::workspace_name(
            localizer,
            u32::try_from(display_ordinal(workspace)).unwrap_or(u32::MAX),
        ),
    }
}

/// What a rule's condition reads as in the list.
pub fn rule_condition_label(localizer: &Localizer, condition: &super::RuleCondition) -> String {
    use super::RuleCondition;
    let mut args = FluentArgs::new();
    match condition {
        RuleCondition::App => localizer.text("ui-rules-condition-app"),
        RuleCondition::TitleContains(title) => {
            args.set("title", title.as_str());
            localizer.text_with("ui-rules-condition-title-contains", &args)
        }
        RuleCondition::TitleExact(title) => {
            args.set("title", title.as_str());
            localizer.text_with("ui-rules-condition-title-exact", &args)
        }
        RuleCondition::Regex(pattern) => {
            args.set("pattern", pattern.as_str());
            localizer.text_with("ui-rules-condition-regex", &args)
        }
    }
}

/// The accessible name of the switch of a rule: it says which state the rule is in.
pub fn rule_switch_label(localizer: &Localizer, row: &super::RuleRow) -> String {
    let mut args = FluentArgs::new();
    args.set("app", row.app.as_str());
    localizer.text_with(
        if row.enabled {
            "ui-rules-enabled-for"
        } else {
            "ui-rules-disabled-for"
        },
        &args,
    )
}

/// The catalog id of the button that adds a rule: the rules page node and its search anchor
/// both read it here.
pub const RULES_NEW_ID: tessera_i18n::Message = tessera_i18n::ids::UI_RULES_NEW;

/// What an exception does to a window: the catalog id follows the default for the others
/// (floating the rest makes the float effect read "Float", else "Organize").
pub fn rule_exception_text(is_blacklist: bool) -> TextRef {
    TextRef::new(if is_blacklist {
        tessera_i18n::ids::UI_RULES_EFFECT_FLOAT
    } else {
        tessera_i18n::ids::UI_RULES_EFFECT_TILE
    })
}

/// What a rule does, as the list reads it. `workspace_name` names the 0-based
/// workspace a rule sends windows to, as the window manager calls it. When the default is to
/// leave the other windows floating (`is_blacklist` false), a listed window joins the layout,
/// so the float effect reads "Organize".
pub fn rule_effect_label(
    localizer: &Localizer,
    effect: super::RuleEffect,
    is_blacklist: bool,
    workspace_name: impl Fn(u32) -> String,
) -> String {
    use super::RuleEffect;
    use tessera_core::rules::{DestinationMonitor, DestinationWorkspace};

    let destination_label = |destination: &tessera_core::rules::RuleDestination,
                             effect_id: &str| {
        let mut args = FluentArgs::new();
        let workspace = match destination.workspace {
            DestinationWorkspace::Current => localizer.text("ui-rule-editor-current-workspace"),
            DestinationWorkspace::Named(workspace) => workspace_name(workspace.raw()),
        };
        args.set("workspace", workspace);
        let base = localizer.text_with(effect_id, &args);
        match &destination.monitor {
            DestinationMonitor::Any => base,
            DestinationMonitor::Stable(monitor) => {
                let mut args = FluentArgs::new();
                args.set("effect", base);
                args.set("monitor", monitor.name());
                localizer.text_with("ui-rules-effect-on-monitor", &args)
            }
        }
    };

    match effect {
        RuleEffect::Float => rule_exception_text(is_blacklist).resolve(localizer),
        RuleEffect::Workspace(destination) => {
            destination_label(&destination, "ui-rules-effect-workspace")
        }
        RuleEffect::Both(destination) => destination_label(&destination, "ui-rules-effect-both"),
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn display_ordinal_is_one_based_and_saturates_at_i64_max() {
        assert_eq!(super::display_ordinal(0u32), 1);
        assert_eq!(super::display_ordinal(42usize), 43);
        assert_eq!(super::display_ordinal(u32::MAX), i64::from(u32::MAX) + 1);
        assert_eq!(super::display_ordinal(usize::MAX), i64::MAX);
    }
}
