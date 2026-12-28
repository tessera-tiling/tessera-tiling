// SPDX-License-Identifier: GPL-3.0-or-later
//! TextRef, the state of a node and of a number field.

use super::*;

pub struct InfoHeading {
    pub level: u8,
    pub visible: bool,
    pub ellipsize_end: bool,
}

pub const fn gtk_info_heading(
    heading: Option<HeadingLevel>,
    text: Option<crate::toolkit::names::Text>,
    pill: bool,
    page_title: bool,
) -> Option<InfoHeading> {
    use crate::toolkit::names::Text;
    if pill {
        return None;
    }
    let level = match (heading, text) {
        (Some(HeadingLevel::One), _) => 1,
        (Some(HeadingLevel::Two), _) | (None, Some(Text::Title | Text::Brand | Text::Heading)) => 2,
        (Some(HeadingLevel::Three), _) => 3,
        (None, Some(Text::CardTitle | Text::SheetTitle)) => 4,
        _ => return None,
    };
    Some(InfoHeading {
        level,
        visible: !page_title,
        ellipsize_end: true,
    })
}

pub const fn qt_read_only_command(kind: NodeKind, look: Look, enabled: bool) -> bool {
    match kind {
        NodeKind::Entry | NodeKind::TextField => !enabled,
        _ => qt_is_command_content(look),
    }
}

/// Whether the Qt row projection treats this look as command content.
pub const fn qt_is_command_content(look: Look) -> bool {
    matches!(look, Look::Command)
}

/// Editability in Qt's row metadata, separate from the text-field delegate.
pub const fn qt_row_control_enabled(node: &TreeNode) -> bool {
    node.enabled && !qt_is_command_content(node.look)
}

pub fn fact_text(kind: NodeKind, state: &NodeState) -> Option<&str> {
    match (kind, state) {
        (NodeKind::Info | NodeKind::Note | NodeKind::Chip, NodeState::Text(value)) => Some(value),
        _ => None,
    }
}

pub const fn note_ink(node: &TreeNode) -> Color {
    if matches!(node.level, Level::Success) {
        Color::Success
    } else if matches!(node.look, Look::Help) {
        Color::SecondaryText
    } else {
        Color::Text
    }
}

pub fn preferred_font<'a>(
    preferred: &'a str,
    fallback: &'a str,
    installed: impl FnOnce(&str) -> bool,
) -> &'a str {
    if installed(preferred) {
        preferred
    } else {
        fallback
    }
}

#[derive(Clone, Copy)]
pub enum PillPlacement {
    Start,
    End,
    Fill,
}

pub const fn pill_text_layout(look: Look, wraps: bool) -> (PillPlacement, bool) {
    match look {
        Look::Here => (PillPlacement::End, false),
        Look::Command => (PillPlacement::Fill, wraps),
        _ => (PillPlacement::Start, false),
    }
}

pub fn pill_tooltip(node: &super::super::factory::ResolvedNode) -> Option<&str> {
    if matches!(node.state, NodeState::Text(_)) {
        node.text.as_deref()
    } else {
        node.accessible_name.as_deref()
    }
}

pub fn is_permission_level(id: &NodeId) -> bool {
    id.key("level").is_some()
}

pub fn iced_text_style(
    node: &super::super::factory::ResolvedNode,
) -> (Option<Color>, bool, Option<Color>) {
    use super::super::drawn::{DrawnValues, NavBadgeValues};
    let ink = if node.dimmed {
        Some(Color::DisabledText)
    } else if DrawnValues::iced_backdrop(node) == Some(Color::Selection) {
        Some(Color::OnSelection)
    } else if let Look::NavBadge(level) = node.look {
        Some(NavBadgeValues::ink(level))
    } else {
        node.ink()
    };
    (
        ink,
        node.look == Look::Command,
        node.prominent.then_some(Color::Accent),
    )
}

pub enum IcedTextRole {
    SidebarCaption,
    Keycap,
    SidebarKeycap,
    Ordinary,
}

pub fn iced_text_role(
    node: &super::super::factory::ResolvedNode,
    above: [Option<NodeKind>; 2],
) -> IcedTextRole {
    match (node.kind, above) {
        (NodeKind::Info, [Some(NodeKind::List), Some(NodeKind::Sidebar)]) => {
            IcedTextRole::SidebarCaption
        }
        (NodeKind::Info, _) if node.look == Look::Keycap => IcedTextRole::Keycap,
        (NodeKind::Info, [Some(NodeKind::Search), _]) if node.accelerator.is_some() => {
            IcedTextRole::SidebarKeycap
        }
        _ => IcedTextRole::Ordinary,
    }
}

pub const fn draws_tag_pill(tone: TagTone) -> bool {
    matches!(tone, TagTone::Brand)
}

pub const fn rule_pill_radius(height: f64) -> f64 {
    height / 2.0
}

pub const fn rule_pill_border(tinted: bool, has_glyph: bool, width: f64) -> f64 {
    if tinted || has_glyph { 0.0 } else { width }
}

pub fn chip_radius(kind: NodeKind, segmented: bool, radius: u32, height: u32) -> Option<f64> {
    (kind == NodeKind::Chip && !segmented).then(|| f64::from(radius).min(f64::from(height) / 2.0))
}

/// Text as a catalog id plus the arguments that fill it; the realizer resolves it with
/// the localizer of the moment, so a language switch needs no new tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextRef {
    pub id: String,
    pub args: Vec<(&'static str, TextArg)>,
}

impl TextRef {
    /// Text named by a validated catalog [`Message`]; a bare string id is rejected at compile time.
    ///
    /// ```compile_fail
    /// use tessera_ui::toolkit::TextRef;
    /// let _ = TextRef::new("ui-button-close");
    /// ```
    pub fn new(id: Message) -> Self {
        Self {
            id: id.as_str().to_owned(),
            args: Vec::new(),
        }
    }

    /// Text whose id no catalog defines: the empty text of a node that draws none, or a fixture
    /// that measures its own words. Never a user-facing string.
    #[doc(hidden)]
    #[cfg(test)]
    pub fn unchecked(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, name: &'static str, value: TextArg) -> Self {
        self.args.push((name, value));
        self
    }

    /// A text that is already a finished string (the name of a tool, a place the user
    /// named, an error): it rides in the tree as the data of the one catalog message that
    /// carries that data and nothing else.
    pub fn verbatim(value: impl Into<String>) -> Self {
        Self::new(tessera_i18n::ids::UI_VERBATIM).arg("value", TextArg::Data(value.into()))
    }

    /// The given lines joined with a newline: the one accessible name of a container whose
    /// rows draw their own text.
    pub fn lines(items: impl IntoIterator<Item = TextRef>) -> Self {
        Self::new(tessera_i18n::ids::UI_VERBATIM)
            .arg("value", TextArg::Lines(items.into_iter().collect()))
    }

    /// The text in the localizer's language, nested messages resolved first.
    pub fn resolve(&self, localizer: &Localizer) -> String {
        if self.args.is_empty() {
            return localizer.text(&self.id);
        }
        let mut args = FluentArgs::new();
        for (name, arg) in &self.args {
            match arg {
                TextArg::Count(count) => args.set(*name, *count),
                TextArg::Text(nested) => args.set(*name, nested.resolve(localizer)),
                TextArg::Data(data) => args.set(*name, data.as_str()),
                TextArg::Shortcut(data) => args.set(
                    *name,
                    crate::preferences::combination_label(data, localizer)
                        .unwrap_or_else(|| data.clone()),
                ),
                TextArg::Lines(lines) => args.set(
                    *name,
                    lines
                        .iter()
                        .map(|line| line.resolve(localizer))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            }
        }
        localizer.text_with(&self.id, &args)
    }

    /// Whether the text shows nothing: no catalog id, a verbatim text that is empty, or
    /// lines that all resolve blank.
    pub(crate) fn is_blank(&self) -> bool {
        self.id.is_empty()
            || matches!(self.args.as_slice(), [(_, TextArg::Data(data))] if self.id == "ui-verbatim" && data.is_empty())
            || matches!(self.args.as_slice(), [(_, TextArg::Lines(lines))] if self.id == "ui-verbatim" && lines.iter().all(TextRef::is_blank))
    }
}

/// The value a control shows, owned by the state object of its surface in `tessera-ui`; a
/// peer draws it and sends a neutral event back, it never reads its widget to learn it.
/// A [`NodeKind::Choice`] keeps its value in [`TreeNode::options`] and [`TreeNode::selected`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum NodeState {
    /// A node with no value of its own.
    #[default]
    None,
    /// A switch, a radio, a chip or a card: on or off, selected or not.
    Checked(bool),
    /// A number control.
    Number(NumberState),
    /// An entry or a text field: the user's own text, not catalog copy.
    Text(String),
}

/// A number row: the value, the range it accepts and the step the knob moves by. The peer
/// draws a knob over `low..=high` and a box beside it, both showing `value`; the box refuses a
/// typed value outside the range (see [`control_change`](super::super::input::control_change)). A
/// value read from the configuration past `high` shows as it is, the knob resting at the end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumberState {
    pub value: u32,
    pub low: u32,
    pub high: u32,
    pub step: u32,
    /// The text the reader typed into the box that the page did not take: the box shows it in
    /// place of `value` until the reader corrects it or leaves with Escape. The knob stays at
    /// `value`. `None`: the box shows `value`.
    pub draft: Option<String>,
}

impl NumberState {
    pub const PAGE_STEPS: u32 = 10;
    pub const BOX_HIGH: u32 = u32::MAX;

    /// The number of the range that `typed` reads as; `None` for any other text.
    #[must_use]
    pub fn read(&self, typed: &str) -> Option<u32> {
        typed
            .trim()
            .parse()
            .ok()
            .filter(|value| (self.low..=self.high).contains(value))
    }

    /// Whether minus and plus are on while the box reads `typed`: each until the limit it steps
    /// to, counted from the number in the box, confirmed or not.
    #[must_use]
    pub fn steps(&self, typed: &str) -> (bool, bool) {
        let from = self.read(typed).unwrap_or_else(|| self.knob_value());
        (from > self.low, from < self.high)
    }

    /// How many line steps ([`step`](Self::step)) of the knob one page moves it by: a click on
    /// the track, Page Up, Page Down. The core decides it; a library sets its page size from it.
    #[must_use]
    pub const fn page_steps(&self) -> u32 {
        Self::PAGE_STEPS
    }

    /// The value the knob rests at: `value` kept within `low..=high`. A value read from the
    /// configuration past the range shows at the end of the knob and as it is in the box.
    #[must_use]
    pub fn knob_value(&self) -> u32 {
        self.value.clamp(self.low, self.high)
    }

    /// The step the slider goes to when a library asks for `asked`. A key adds one or a whole step
    /// to the value, so it may ask for a place between two steps: it goes to the next step that
    /// way, 60 from 57 and from 50. A place farther away is a click, and goes to the nearest step.
    #[must_use]
    pub fn step_toward(&self, asked: u32) -> u32 {
        let step = self.step.max(1);
        let asked = asked.clamp(self.low, self.high);
        let over = (asked - self.low) % step;
        let (below, above) = (asked - over, (asked - over + step).min(self.high));
        if over == 0 {
            asked
        } else if asked.abs_diff(self.value) > step {
            self.nearest_step(asked)
        } else if asked > self.value {
            if below > self.value { below } else { above }
        } else if above < self.value {
            above
        } else {
            below
        }
    }

    /// The step nearest to `asked`, the lower one from halfway.
    #[must_use]
    pub fn nearest_step(&self, asked: u32) -> u32 {
        let step = self.step.max(1);
        let asked = asked.clamp(self.low, self.high);
        let over = (asked - self.low) % step;
        let below = asked - over;
        if over * 2 > step {
            (below + step).min(self.high)
        } else {
            below
        }
    }

    /// The value an arrow key asks for: one step from where the knob rests, so the key acts also
    /// when the value lies past the track.
    #[must_use]
    pub fn key_step(&self, backwards: bool) -> u32 {
        let rests = self.knob_value();
        let next = if backwards {
            rests.saturating_sub(self.step)
        } else {
            rests.saturating_add(self.step)
        };
        next.clamp(self.low, self.high)
    }

    /// The least value the box beside the knob holds: a stored one can lie before the track.
    #[must_use]
    pub fn box_low(&self) -> u32 {
        self.low.min(self.value)
    }

    /// The text the box beside the knob shows: what the reader typed and the page did not
    /// take, else the value as it is.
    #[must_use]
    pub fn shown_text(&self) -> String {
        self.draft.clone().unwrap_or_else(|| self.value.to_string())
    }

    /// The width of the knob in the form (`compact` or wide): what it asks for in a row of its
    /// own line, the narrow column's in the compact form.
    #[must_use]
    pub const fn knob_width(&self, compact: bool) -> Measure {
        if compact {
            Measure::SliderNarrowWidth
        } else {
            Measure::SliderWidth
        }
    }

    /// The width of the box beside the knob: a minimum. The box takes what its native control
    /// needs, never less than the measure.
    #[must_use]
    pub const fn value_width(&self) -> SizeRule {
        SizeRule::AtLeast(Measure::ValueWidth)
    }

    /// The width a number that draws its own title asks to keep the title, the knob and the
    /// box on one line in the wide form: the least width of the title, the knob, the least box
    /// and the gaps between them. A row in a [`NodeKind::ListRow`] has its title from the row,
    /// which wraps its parts instead.
    #[must_use]
    pub fn side_by_side_width(&self, table: &impl TranslationTable) -> u32 {
        let gap = table.spacing(Spacing::Related);
        let value = match self.value_width() {
            SizeRule::AtLeast(least) | SizeRule::Metric(least) => table.metric(least),
            _ => 0,
        };
        table.metric(Measure::MinTextWidth)
            + gap
            + table.metric(self.knob_width(false))
            + gap
            + value
    }

    /// Whether a number that draws its own title puts the title over the knob and the box:
    /// always in the compact form, in the wide form when `width`, the room of the row, is under
    /// [`side_by_side_width`](Self::side_by_side_width). A library obeys it and decides no
    /// width of its own.
    #[must_use]
    pub fn stacks(&self, table: &impl TranslationTable, width: u32, compact: bool) -> bool {
        compact || width < self.side_by_side_width(table)
    }
}
