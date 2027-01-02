// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral description of one preferences control: its kind, group, options and texts.

use tessera_i18n::Localizer;
use tessera_i18n::Message;

use crate::preferences::diagram::RowDiagram;
use crate::preferences::edit::{ControlId, WORKSPACE_ROW};
use crate::toolkit::component::{ChoiceOption, TextArg, TextRef};

/// Toolkit-neutral kind of a preferences control.
///
/// Every provider maps a kind to its own native class and accessibility role, so a
/// new kind fails to compile in each provider until it is mapped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ControlKind {
    /// One value picked from a list of options (combo box, pop-up button).
    Choice,
    /// One value picked from a few options that all stay in view (radio buttons).
    Radio,
    /// On/off switch (check box).
    Toggle,
    /// Number picked on a range (slider).
    Slider,
    /// A colour picked in the toolkit's native picker; its value is `#rrggbb`.
    Color,
    /// Single-line text or number entry.
    TextEntry,
    /// List of rows, summarized by the descriptor value (table, list view).
    Table,
    /// A line of text that explains the rows around it and acts on nothing (a
    /// banner, a refusal note, a status line). The descriptor's `label` is the text.
    Note,
    /// A button that asks for one action and saves nothing (it opens or shows
    /// something). The descriptor's `label_id` titles the row.
    Action,
}

/// Catalog id of the usable-area explanation the session `terms` name.
#[must_use]
pub const fn usable_area_tooltip_id_on(
    terms: crate::preferences::SessionTerms,
) -> tessera_i18n::Message {
    match terms.reserved_area {
        crate::preferences::ReservedArea::MenuBarAndDock => {
            tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR_MACOS
        }
        _ => tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR,
    }
}

/// Catalog id of the usable-area switch's title.
#[must_use]
pub const fn usable_area_label_id_on(
    copy: Option<crate::provider::UsableAreaCopy>,
    terms: crate::preferences::SessionTerms,
) -> tessera_i18n::Message {
    match (copy, terms.reserved_area) {
        (Some(copy), _) => copy.0,
        (None, crate::preferences::ReservedArea::Taskbar) => {
            tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR_WINDOWS
        }
        (None, _) => tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR,
    }
}

/// The catalog id of the Layouts page's "Where to use" group. The page draws that card itself:
/// the heading, the memory switch (`ControlId::PerWorkspaceLayouts`) and the area rows
/// ([`is_workspace_row`]), in every library (see [`drawn_by_page`]).
pub const LAYOUTS_WHERE_TITLE: tessera_i18n::Message = tessera_i18n::ids::UI_LAYOUTS_WHERE_TITLE;

/// Whether `id` names one of the per-workspace area rows of the "Where to use" table.
pub fn is_workspace_row(id: &str) -> bool {
    id.starts_with(WORKSPACE_ROW)
}

/// Whether the page draws `id` in a card of its own, so its generic rows leave it out: the
/// main pane pair and the arrangement of the Layouts page, and the "Where to use" card (the
/// memory switch and the area rows).
pub fn drawn_by_page(id: &str) -> bool {
    is_workspace_row(id)
        || matches!(
            ControlId::parse(id),
            Some(
                ControlId::MainPaneCount
                    | ControlId::MainPaneRatio
                    | ControlId::Arrangement
                    | ControlId::PerWorkspaceLayouts
            )
        )
}

/// Whether the window draws `id` outside the rows of a page: the organization switch of its
/// header.
pub fn is_header_control(id: &str) -> bool {
    ControlId::parse(id) == Some(ControlId::Tiling)
}

/// The titled group a control belongs to, as the toolkit frames the rows of a tab.
///
/// A page's controls that follow one another with the same group id are one
/// group; a native window shows `title` once above them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControlGroup {
    /// The catalog id of the plain title; also what tells two groups apart.
    pub id: tessera_i18n::Message,
    /// The localized title the window shows (it may name where the values end up).
    pub title: String,
}

/// One option of a radio control: the label of the option and the text that
/// explains it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControlOption {
    /// The catalog id of the label shown for the option.
    pub label_id: tessera_i18n::Message,
    pub label: String,
    /// The catalog id of the text that explains the option; `None` for an option that is
    /// self-explanatory (`description` is then empty).
    pub description_id: Option<tessera_i18n::Message>,
    /// The arguments `description_id` reads (the tools of a mode); empty for most.
    pub description_args: Vec<(&'static str, TextArg)>,
    pub description: String,
}

impl ControlOption {
    /// An option titled by a catalog entry alone.
    pub(crate) fn plain(localizer: &Localizer, label_id: tessera_i18n::Message) -> Self {
        Self {
            label_id,
            label: localizer.text(label_id.as_str()),
            description_id: None,
            description_args: Vec::new(),
            description: String::new(),
        }
    }

    /// An option titled and explained by two catalog entries.
    pub fn explained(localizer: &Localizer, ids: (Message, Message)) -> Self {
        Self::counted(localizer, ids, Vec::new())
    }

    /// An option whose explanation reads arguments (the tools of a mode).
    pub fn counted(
        localizer: &Localizer,
        ids: (Message, Message),
        args: Vec<(&'static str, TextArg)>,
    ) -> Self {
        let explanation = TextRef {
            args,
            ..TextRef::new(ids.1)
        };
        Self {
            label_id: ids.0,
            label: ids.0.text(localizer),
            description_id: Some(ids.1),
            description: explanation.resolve(localizer),
            description_args: explanation.args,
        }
    }

    /// The text that explains the option with its arguments; `None` when it explains nothing.
    pub fn description_text(&self) -> Option<TextRef> {
        explanation(self.description_id, &self.description_args)
    }
}

/// The catalog reference of an explanation: its id with the arguments it reads.
fn explanation(id: Option<Message>, args: &[(&'static str, TextArg)]) -> Option<TextRef> {
    id.map(|id| TextRef {
        args: args.to_vec(),
        ..TextRef::new(id)
    })
}

/// Localized control descriptor for one control of a preferences section.
///
/// `label`/`description` are the texts of the catalog entries `label_id` and
/// `description_id`; a widget factory words the same control from the ids.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SectionControlDescriptor {
    pub id: String,
    pub kind: ControlKind,
    pub enabled: bool,
    /// The sentence that says why the control is disabled; `None` while it is enabled or when
    /// the page has no reason to give.
    pub disabled_reason: Option<TextRef>,
    /// `None` when the title is not a catalog entry (a workspace's own name,
    /// the name of a command).
    pub label_id: Option<tessera_i18n::Message>,
    pub label: String,
    /// `None` when the control has no explanation of its own (`description`
    /// is then empty).
    pub description_id: Option<tessera_i18n::Message>,
    /// The arguments `description_id` reads (the exceptions a default flips); empty for most.
    pub description_args: Vec<(&'static str, TextArg)>,
    pub description: String,
    pub value: String,
    /// The group the control is shown in; `None` for a page that lists its
    /// controls without headings.
    pub group: Option<ControlGroup>,
    /// The picture of what the control does, for a provider that draws one beside the title.
    pub diagram: Option<RowDiagram>,
    /// Catalog id of the unit written after the field (`px`), for a provider
    /// that draws it; `None` when the control has no unit.
    pub unit_message: Option<tessera_i18n::Message>,
    /// The options of a radio control, each with the text that explains it, in
    /// the order [`crate::preferences::edit::choices`] indexes them. Empty for a
    /// control whose options carry no explanation of their own.
    pub options: Vec<ControlOption>,
    /// The options of a plain choice (a pop-up that lists names only), in the order
    /// [`crate::preferences::edit::choices`] indexes them; empty for the other controls.
    pub choices: Vec<ChoiceOption>,
    /// The index in `choices` of the one shown; `None` when none is.
    pub chosen: Option<usize>,
}

impl SectionControlDescriptor {
    /// A control titled and explained by two catalog entries.
    pub fn catalog(
        localizer: &Localizer,
        id: &str,
        kind: ControlKind,
        enabled: bool,
        (label_id, description_id): (Message, Message),
        value: String,
    ) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            enabled,
            disabled_reason: None,
            label_id: Some(label_id),
            label: label_id.text(localizer),
            description_id: Some(description_id),
            description_args: Vec::new(),
            description: description_id.text(localizer),
            value,
            group: None,
            diagram: None,
            unit_message: None,
            options: Vec::new(),
            choices: Vec::new(),
            chosen: None,
        }
    }

    /// A control titled by a catalog entry that has no explanation of its own.
    pub fn plain(
        localizer: &Localizer,
        id: &str,
        kind: ControlKind,
        enabled: bool,
        label_id: tessera_i18n::Message,
        value: String,
    ) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            enabled,
            disabled_reason: None,
            label_id: Some(label_id),
            label: localizer.text(label_id.as_str()),
            description_id: None,
            description_args: Vec::new(),
            description: String::new(),
            value,
            group: None,
            diagram: None,
            unit_message: None,
            options: Vec::new(),
            choices: Vec::new(),
            chosen: None,
        }
    }

    /// A note: `text` is the line shown; `label_id` is its catalog entry when it has one.
    pub(crate) fn note(id: &str, label_id: Option<tessera_i18n::Message>, text: String) -> Self {
        Self {
            id: id.to_owned(),
            kind: ControlKind::Note,
            enabled: true,
            disabled_reason: None,
            label_id,
            label: text,
            description_id: None,
            description_args: Vec::new(),
            description: String::new(),
            value: String::new(),
            group: None,
            diagram: None,
            unit_message: None,
            options: Vec::new(),
            choices: Vec::new(),
            chosen: None,
        }
    }

    /// The catalog title with the arguments supplied by the running build.
    pub fn label_text(&self) -> Option<TextRef> {
        let id = self.label_id?;
        if id == tessera_i18n::ids::UI_LABEL_RUNNING_VERSION {
            return Some(crate::preferences::updates::version_text(
                id,
                env!("CARGO_PKG_VERSION"),
            ));
        }
        Some(TextRef::new(id))
    }

    /// The text that explains the control with its arguments; `None` when it has none.
    pub fn description_text(&self) -> Option<TextRef> {
        explanation(self.description_id, &self.description_args)
    }

    /// The same control with the picture of what it does beside its title.
    pub(crate) fn with_diagram(mut self, diagram: RowDiagram) -> Self {
        self.diagram = Some(diagram);
        self
    }

    /// The same control with the unit written after its field.
    pub(crate) fn with_unit(mut self, unit: tessera_i18n::Message) -> Self {
        self.unit_message = Some(unit);
        self
    }

    /// The same control with the sentence that says why it is disabled; `None` keeps it bare.
    pub(crate) fn with_disabled_reason(mut self, reason: Option<TextRef>) -> Self {
        self.disabled_reason = reason;
        self
    }

    /// The same control with the options of its radio row, each explained.
    pub fn with_options(mut self, options: Vec<ControlOption>) -> Self {
        self.options = options;
        self
    }

    /// The same control with the options of its plain choice and the one shown
    /// ([`crate::preferences::edit::choice_options`]); a control that is not one keeps none.
    pub(crate) fn with_choices(
        mut self,
        choices: Option<(Vec<ChoiceOption>, Option<usize>)>,
    ) -> Self {
        (self.choices, self.chosen) = choices.unwrap_or_default();
        self
    }

    /// The same control, shown in `group`.
    pub fn in_group(mut self, group: &ControlGroup) -> Self {
        self.group = Some(group.clone());
        self
    }
}

/// A switch titled and explained by two catalog entries.
pub fn toggle_row(
    localizer: &Localizer,
    id: &str,
    labels: (Message, Message),
    on: bool,
) -> SectionControlDescriptor {
    SectionControlDescriptor::catalog(
        localizer,
        id,
        ControlKind::Toggle,
        true,
        labels,
        on.to_string(),
    )
}
