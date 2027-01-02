// SPDX-License-Identifier: GPL-3.0-or-later
//! TreeNode: one node of the declared tree and its builders.

use super::*;

/// One node: stable id, kind, text, role, layout, the options of a choice and children in
/// display order.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeNode {
    pub id: NodeId,
    pub kind: NodeKind,
    pub text: Option<TextRef>,
    /// The name an assistive technology gives the node. When set, a library hands it to the
    /// technology as the node's name and never draws it; `text` stays what the node shows.
    /// `None` leaves the name to what the library derives from the node, as before.
    pub accessible_name: Option<TextRef>,
    pub role: Role,
    /// What the node reports; [`Level::Info`] unless its builder says otherwise.
    pub level: Level,
    /// Whether a screen reader is told each change of the node's text, and how. `None` for a
    /// node whose change is not told. A library announces exactly these nodes, as the
    /// realizer asks, and never works out which nodes deserve it.
    pub live: Option<Live>,
    pub layout: LayoutSpec,
    /// The options of a [`NodeKind::Choice`] or the actions of a [`NodeKind::MenuButton`], in
    /// display order; empty for any other kind.
    pub options: Vec<ChoiceOption>,
    /// The index in `options` of the option chosen; `None` while none is.
    pub selected: Option<usize>,
    /// Whether the user can act on the node; the model decides, the peer only shows it.
    pub enabled: bool,
    /// The text that says why the node cannot be acted on while `enabled` is false: a library
    /// shows it beside or on the control and never reads it back from its widget. `None` for
    /// every node that is enabled or that has nothing to say.
    pub disabled_reason: Option<TextRef>,
    /// The value the node shows; [`NodeState::None`] unless its builder says otherwise.
    pub state: NodeState,
    /// What a drawn node shows; `None` for every node a native control realizes.
    pub miniature: Option<Miniature>,
    /// The shortcut hint a menu entry shows beside its text: node data, never a child (a child
    /// of a menu item is a submenu). It only decorates; the shortcut backend owns the binding.
    /// On the `Info` line of the Layouts cycle keys it is the combination to draw as key caps,
    /// where the peer's own mark for the `keys` argument falls in the resolved text.
    pub accelerator: Option<crate::tray::TrayShortcut>,
    /// The text that says why a node asks for the user's attention: a menu entry asks in place
    /// of its own action, a menu root when the item as a whole needs the user. Node data, never
    /// a child. `None` for every node that asks for nothing.
    pub attention: Option<TextRef>,
    /// The section a link opens when the reader activates it: `None` for every node that
    /// opens nothing. The core declares the request; no library decides the section.
    pub opens: Option<SectionId>,
    /// The search anchor the node answers to: the control id of the row it edits, or the name
    /// of the part of a page (a table, a gallery, a fold) a search result hands the reader to.
    /// `None` for every node a search never names; [`Tree::node_of_anchor`] reads it.
    pub anchor: Option<String>,
    /// What a preview draws; `None` for every node that is not a preview.
    pub preview: Option<PreviewFrame>,
    /// Proportional monitor topology for a monitor-topology preview; `None` otherwise.
    pub monitor_topology: Option<MonitorTopology>,
    /// The grid and the strokes of a diagram; `None` for every node that is not a diagram.
    pub diagram: Option<DiagramGeometry>,
    /// The symbol a button shows beside its text; `None` for every node without one.
    pub symbol: Option<Symbol>,
    /// The symbol's drawn ink, or the native default when absent.
    pub symbol_ink: Option<SymbolInk>,
    /// The level at which the node's text heads what follows it; `None` for a node that is no
    /// heading.
    pub heading: Option<HeadingLevel>,
    /// The note a fold shows beside its title: what the body holds. `None` for every other kind.
    pub summary: Option<TextRef>,
    /// Whether the user may select and copy the node's text while it stays read-only: a fact
    /// the session reported. The core declares it; a library hands the fact to its native text
    /// so the selection works, and never decides which text qualifies.
    pub selectable: bool,
    /// What activating the node does, for a tray menu entry that acts: `None` for the status
    /// line, a separator and a submenu that only opens. A library maps a click to it and keeps
    /// no table of ids.
    pub action: Option<crate::tray::TrayAction>,
    /// A notification needing the longer reading time, including when it has no buttons.
    pub notice_hold_longer: bool,
    /// The still picture carried by a native notification.
    pub notice_picture: Option<crate::notification::NoticePicture>,
    /// The children that are the options of a single choice, in order: exactly one is checked,
    /// or none when the value chosen is not among them, and choosing one replaces the earlier
    /// choice. Empty for a node whose children are no choice. The tree declares the members
    /// here, once: a library never works them out from the shape of the children (a separator,
    /// the entries after it).
    pub choices: Vec<NodeId>,
    /// The nodes whose text explains this one, in order: a help line under a row's title
    /// describes the row's control and never names it. The nodes are built before this one, so
    /// a library has realized them when it realizes this node.
    pub described_by: Vec<NodeId>,
    /// The text a reader says after the node's name, before the text of `described_by`: the
    /// unit drawn beside a number box that its row title names. `None` for every other node.
    pub description: Option<TextRef>,
    /// The drawn text style of the node's text, when it is one of [`DrawnValues::text`]
    /// rather than a role of the text scale.
    ///
    /// [`DrawnValues::text`]: super::super::drawn::DrawnValues::text
    pub drawn_text: Option<DrawnText>,
    /// The size class the library draws the control in. The layout solver never reads it:
    /// the node keeps the size its [`LayoutSpec`] gives.
    pub control_size: ControlSize,
    /// Whether the node is drawn dimmed, as a rule that is off is. The library draws it with
    /// the opacity of [`DrawnValues::dimmed_opacity`].
    ///
    /// [`DrawnValues::dimmed_opacity`]: super::super::drawn::DrawnValues::dimmed_opacity
    pub dimmed: bool,
    /// Whether the node is the button drawn as the call to action of its surface (the confirm
    /// button of a question). Which button Enter presses is declared apart, by the surface.
    pub prominent: bool,
    /// Whether the node only pictures what a node beside it names (a preview beside its
    /// layout's name): a library keeps it out of the accessibility tree. The tree decides it;
    /// a library never works it out from the neighbours.
    pub decorative: bool,
    /// Whether the node, a shortcut recorder, listens for a combination now: a fact the core
    /// holds. A library shows the prompt while it is set and keeps no copy of it.
    pub recording: bool,
    /// The recorder's text is an action when idle. Ordinary command rows use it as a prompt.
    pub shortcut_action: bool,
    /// Whether a [`NodeKind::Number`] shows its box alone, with no knob beside it: the plain
    /// number field drawn where the value has no travel to slide along. `false`
    /// for every number that has a knob and for every node that is no number.
    pub box_only: bool,
    /// Whether a [`NodeKind::List`] lets the reader drag a row onto another place; the drop
    /// goes back as a move of the row's place. `false` for every fixed list and every node
    /// that is no list.
    pub reorderable: bool,
    /// Whether the control writes no setting (a copy, a search, a folder it opens): it stays on
    /// while the configuration file is broken, when every other control is off.
    pub read_only: bool,
    /// The part of the node's text that is a command the user types (`tessera --debug-info`),
    /// which a library sets in its fixed-width font (`<code>`). `None` for a text with none.
    pub code: Option<String>,
    /// The name of what the node acts on (the command a recorder changes), for the label a
    /// reader speaks; `None` for a node that is spoken by its own name.
    pub subject: Option<TextRef>,
    /// How a group is framed; [`Tree::new`] sets it ([`GroupFrame::of`]). Only a
    /// [`NodeKind::Group`] has a frame: [`GroupFrame::Bare`] for every other kind.
    pub frame: GroupFrame,
    /// The class the part is drawn in; [`Look::Plain`] unless its builder says otherwise.
    pub look: Look,
    pub children: Vec<TreeNode>,
    /// Whether a number is drawn as a minus button, its value and a plus button in place of
    /// a knob and a box: a small count. `false` for every other node.
    pub stepper: bool,
    /// The unit written after the value of a number (`%`); `None` when it has none.
    pub unit: Option<TextRef>,
    /// What an assistive technology says as the value of a slider. `None` leaves the value to
    /// what the library derives from the control.
    pub value_text: Option<TextRef>,
}

impl TreeNode {
    /// Index of the first mark in a window row's description group.
    pub fn window_marks_start(&self) -> Option<usize> {
        if self.look != Look::WindowRow {
            return None;
        }
        let says = self
            .children
            .iter()
            .find(|child| child.id.name() == Some("says"))?;
        says.children
            .iter()
            .position(|child| child.id.name() == Some("mode"))
            .map(|index| index + 1)
    }

    /// Resolve the design's switch-row sizing before the provider places the row.
    pub fn resolve_switch_row_size(&mut self, drawn: &crate::toolkit::drawn::DrawnValues) {
        use crate::toolkit::layout::SizeRule;
        use crate::toolkit::names::Measure;

        if self.kind == NodeKind::ListRow
            && self.layout.size == SizeRule::AtLeast(Measure::MinRowHeight)
            && self
                .children
                .iter()
                .any(|child| child.kind == NodeKind::Switch)
        {
            self.layout.size = drawn.whole_list_row_size;
        }
    }

    /// Use the size of a native control that measures the whole node itself.
    pub fn measure_as_whole(&mut self, drawn: &crate::toolkit::drawn::DrawnValues) {
        use crate::toolkit::layout::SizeRule;
        use crate::toolkit::names::Measure;

        self.children.clear();
        if self.kind == NodeKind::ListRow
            && self.layout.size == SizeRule::AtLeast(Measure::MinRowHeight)
        {
            self.layout.size = drawn.whole_list_row_size;
        }
        self.layout.min_height = None;
    }

    pub fn new(id: NodeId, kind: NodeKind) -> Self {
        Self {
            id,
            kind,
            text: None,
            accessible_name: None,
            role: kind.role(),
            level: Level::Info,
            layout: LayoutSpec::of(kind),
            options: Vec::new(),
            selected: None,
            enabled: true,
            disabled_reason: None,
            state: NodeState::None,
            miniature: None,
            accelerator: None,
            attention: None,
            opens: None,
            anchor: None,
            preview: None,
            monitor_topology: None,
            diagram: None,
            symbol: None,
            symbol_ink: None,
            heading: None,
            summary: None,
            selectable: false,
            action: None,
            notice_hold_longer: false,
            notice_picture: None,
            choices: Vec::new(),
            described_by: Vec::new(),
            description: None,
            drawn_text: None,
            // Every switch is drawn at the dense size.
            control_size: if matches!(kind, NodeKind::Switch) {
                ControlSize::Compact
            } else {
                ControlSize::Regular
            },
            dimmed: false,
            prominent: false,
            decorative: false,
            frame: GroupFrame::Bare,
            recording: false,
            shortcut_action: false,
            box_only: false,
            reorderable: false,
            read_only: false,
            code: None,
            subject: None,
            look: Look::Plain,
            stepper: false,
            unit: None,
            value_text: None,
            live: None,
            children: Vec::new(),
        }
    }

    pub const fn with_layout(mut self, layout: LayoutSpec) -> Self {
        self.layout = layout;
        self
    }

    pub const fn with_level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// A screen reader is told each change of this node's text, as `live` asks.
    pub const fn with_live(mut self, live: Live) -> Self {
        self.live = Some(live);
        self
    }

    pub fn with_text(mut self, text: TextRef) -> Self {
        self.text = Some(text);
        self
    }

    /// The search anchor this node answers to.
    pub fn with_anchor(mut self, anchor: impl Into<String>) -> Self {
        self.anchor = Some(anchor.into());
        self
    }

    pub fn with_accessible_name(mut self, accessible_name: TextRef) -> Self {
        self.accessible_name = Some(accessible_name);
        self
    }

    pub fn with_accelerator(mut self, accelerator: crate::tray::TrayShortcut) -> Self {
        self.accelerator = Some(accelerator);
        self
    }

    pub fn with_attention(mut self, attention: TextRef) -> Self {
        self.attention = Some(attention);
        self
    }

    pub fn with_options(
        mut self,
        options: impl IntoIterator<Item = ChoiceOption>,
        selected: Option<usize>,
    ) -> Self {
        self.options.extend(options);
        self.selected = selected;
        self
    }

    pub fn with_child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children.extend(children);
        self
    }

    /// Lets the reader drag the list's rows onto another place.
    #[must_use]
    pub const fn with_reorderable(mut self, reorderable: bool) -> Self {
        self.reorderable = reorderable;
        self
    }

    /// This control as one that writes no setting ([`Self::read_only`]).
    pub const fn with_read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    pub const fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The reason shown while the node is disabled; `None` leaves the node without one.
    pub fn with_disabled_reason(mut self, reason: Option<TextRef>) -> Self {
        self.disabled_reason = reason;
        self
    }

    /// Whether the node is drawn dimmed, as a rule that is off is.
    pub const fn with_dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// This node as the call to action of its surface.
    pub const fn with_prominent(mut self) -> Self {
        self.prominent = true;
        self
    }

    pub fn with_state(mut self, state: NodeState) -> Self {
        self.state = state;
        self
    }

    pub fn with_miniature(mut self, miniature: Miniature) -> Self {
        self.miniature = Some(miniature);
        self
    }

    /// The section this node opens when the reader activates it.
    pub fn with_opens(mut self, section: SectionId) -> Self {
        self.opens = Some(section);
        self
    }

    /// What this preview draws.
    pub fn with_preview(mut self, preview: PreviewFrame) -> Self {
        self.preview = Some(preview);
        self
    }

    /// Proportional monitor topology for a monitor-topology preview.
    pub fn with_monitor_topology(mut self, topology: MonitorTopology) -> Self {
        self.monitor_topology = Some(topology);
        self
    }

    /// The grid and the strokes of this diagram.
    pub fn with_diagram(mut self, diagram: DiagramGeometry) -> Self {
        self.diagram = Some(diagram);
        self
    }

    /// The symbol this button shows beside its text.
    pub fn with_symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// The drawn ink of the symbol.
    pub const fn with_symbol_ink(mut self, ink: SymbolInk) -> Self {
        self.symbol_ink = Some(ink);
        self
    }

    /// What activating this entry does.
    pub fn with_action(mut self, action: crate::tray::TrayAction) -> Self {
        self.action = Some(action);
        self
    }

    /// This node and every node under it, parents before children, siblings in display order.
    pub fn nodes(&self) -> impl Iterator<Item = &Self> {
        let mut pending = vec![self];
        std::iter::from_fn(move || {
            let node = pending.pop()?;
            pending.extend(node.children.iter().rev());
            Some(node)
        })
    }

    /// Declares `notes` as the explanation of this node.
    pub fn with_described_by(mut self, notes: impl IntoIterator<Item = NodeId>) -> Self {
        self.described_by.extend(notes);
        self
    }

    /// Adds `options` as children and declares them the single choice of this node. The ids
    /// come from the nodes themselves, so the declaration cannot name a child that is not there.
    pub fn with_choices(mut self, options: impl IntoIterator<Item = Self>) -> Self {
        for option in options {
            self.choices.push(option.id.clone());
            self.children.push(option);
        }
        self
    }

    /// The drawn text style of this node's text.
    pub const fn with_drawn_text(mut self, style: DrawnText) -> Self {
        self.drawn_text = Some(style);
        self
    }

    /// The note a fold shows beside its title.
    pub fn with_summary(mut self, summary: TextRef) -> Self {
        self.summary = Some(summary);
        self
    }

    /// Give the idle recorder an action of its own, keeping the standard capture prompt.
    #[must_use]
    pub fn with_shortcut_action(mut self, action: TextRef) -> Self {
        self.shortcut_action = true;
        self.with_text(action)
    }

    /// Caption for a resting recorder without a key.
    #[must_use]
    pub fn shortcut_empty_text(&self, localizer: &Localizer) -> String {
        match &self.text {
            Some(action) if self.shortcut_action => action.resolve(localizer),
            _ => localizer.text("ui-shortcut-disabled"),
        }
    }

    /// Caption while listening, including any prompt supplied by the command page.
    #[must_use]
    pub fn shortcut_prompt(&self, localizer: &Localizer) -> String {
        if self.shortcut_action {
            localizer.text(tessera_i18n::ids::UI_SHORTCUTS_RECORDING_PROMPT)
        } else {
            self.text
                .as_ref()
                .map(|text| text.resolve(localizer))
                .unwrap_or_default()
        }
    }

    /// Whether this recorder listens for a combination now.
    pub const fn with_recording(mut self, recording: bool) -> Self {
        self.recording = recording;
        self
    }

    /// Whether this number shows its box alone, a plain number field, in place of the knob and
    /// the box that share one range.
    pub const fn with_box_only(mut self, box_only: bool) -> Self {
        self.box_only = box_only;
        self
    }

    /// The part of the text that is a command, set in the fixed-width font. The text names it
    /// through a [`TextArg::Data`] argument, so it is never translated.
    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// The name of what this node acts on, for the label a reader speaks.
    pub fn with_subject(mut self, subject: TextRef) -> Self {
        self.subject = Some(subject);
        self
    }

    /// The level at which this node's text heads what follows it.
    pub const fn with_heading(mut self, heading: HeadingLevel) -> Self {
        self.heading = Some(heading);
        self
    }

    /// This node's read-only text may be selected and copied.
    pub const fn with_selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// The class this node is drawn in.
    pub const fn with_look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// This node only pictures what a node beside it names.
    pub const fn with_decorative(mut self, decorative: bool) -> Self {
        self.decorative = decorative;
        self
    }

    /// This number is drawn as a stepper: minus, the box and plus, in this order. A button is on
    /// while [`NumberState::steps`](super::NumberState::steps) lets the number in the box go its way.
    pub const fn with_stepper(mut self) -> Self {
        self.stepper = true;
        self
    }

    /// The unit written after the value of this number.
    pub fn with_unit(mut self, unit: TextRef) -> Self {
        self.unit = Some(unit);
        self
    }

    /// The value of this slider is spoken as `text`.
    #[must_use]
    pub fn with_value_text(mut self, text: TextRef) -> Self {
        self.value_text = Some(text);
        self
    }

    /// The role an assistive technology reads in place of the one of its kind: a group that
    /// states a result is a [`Role::Status`].
    pub const fn with_role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

#[cfg(test)]
mod whole_measurement_tests {
    use super::*;
    use crate::provider::Design;
    use crate::toolkit::drawn::DrawnValues;
    use crate::toolkit::layout::SizeRule;
    use crate::toolkit::names::Measure;

    #[test]
    fn window_marks_follow_the_mode_in_declared_order() {
        let id = NodeId::root(crate::toolkit::id::Surface::Preferences).child("row");
        let says = id.child("says");
        let row = TreeNode::new(id, NodeKind::ListRow)
            .with_look(Look::WindowRow)
            .with_child(
                TreeNode::new(says.clone(), NodeKind::Group)
                    .with_child(TreeNode::new(says.child("copy"), NodeKind::Group))
                    .with_child(TreeNode::new(says.child("mode"), NodeKind::Info))
                    .with_child(TreeNode::new(says.child("zoomed"), NodeKind::Info))
                    .with_child(TreeNode::new(says.child("sticky"), NodeKind::Info)),
            );
        assert_eq!(row.window_marks_start(), Some(2));
        let marks = &row.children[0].children[row.window_marks_start().unwrap()..];
        assert_eq!(
            marks
                .iter()
                .map(|mark| mark.id.name().unwrap())
                .collect::<Vec<_>>(),
            ["zoomed", "sticky"]
        );
        assert_eq!(
            TreeNode::new(says, NodeKind::Group).window_marks_start(),
            None
        );
    }

    #[test]
    fn whole_row_uses_its_design_size_and_preserves_explicit_rules() {
        for design in Design::ALL {
            let drawn = DrawnValues::for_design(*design);
            let id = NodeId::root(crate::toolkit::id::Surface::Preferences);
            let mut row = TreeNode::new(id.clone(), NodeKind::ListRow)
                .with_child(TreeNode::new(id.child("switch"), NodeKind::Switch));
            row.measure_as_whole(&drawn);
            let expected = if *design == Design::Kde {
                SizeRule::Intrinsic
            } else {
                SizeRule::AtLeast(Measure::MinRowHeight)
            };
            assert_eq!(row.layout.size, expected, "{design:?}");
            assert!(row.children.is_empty());
            assert_eq!(row.layout.min_height, None);

            let mut explicit = TreeNode::new(id, NodeKind::ListRow);
            explicit.layout.size = SizeRule::AtLeast(Measure::DescribedRowHeight);
            explicit.measure_as_whole(&drawn);
            assert_eq!(
                explicit.layout.size,
                SizeRule::AtLeast(Measure::DescribedRowHeight)
            );
        }
    }
    #[test]
    fn non_whole_switch_rows_follow_their_design_without_changing_other_rows() {
        for design in Design::ALL {
            let drawn = DrawnValues::for_design(*design);
            let id = NodeId::root(crate::toolkit::id::Surface::Preferences);
            let mut row = TreeNode::new(id.clone(), NodeKind::ListRow)
                .with_child(TreeNode::new(id.child("switch"), NodeKind::Switch));
            row.resolve_switch_row_size(&drawn);
            assert_eq!(
                row.layout.size,
                if *design == Design::Kde {
                    SizeRule::Intrinsic
                } else {
                    SizeRule::AtLeast(Measure::MinRowHeight)
                },
                "{design:?}"
            );
            assert_eq!(row.children.len(), 1);
            let mut choice = TreeNode::new(id.clone(), NodeKind::ListRow)
                .with_child(TreeNode::new(id.child("choice"), NodeKind::Choice));
            choice.resolve_switch_row_size(&drawn);
            assert_eq!(choice.layout.size, SizeRule::AtLeast(Measure::MinRowHeight));
        }
    }
}
