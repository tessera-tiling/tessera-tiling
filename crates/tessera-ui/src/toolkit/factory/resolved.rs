// SPDX-License-Identifier: GPL-3.0-or-later
//! ResolvedNode: one node ready for a peer, with its position, options and ground.

use super::*;

/// Where a node goes, in the form its library places nodes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Position {
    /// The library's native container places the node; it gets the hint it needs.
    Container(ContainerHint),
    /// When the library has no container, the layout resolver supplies the node's frame.
    Frame(Rect),
}

/// One option of a choice, its text resolved by the localizer of the moment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedOption {
    pub key: String,
    pub text: String,
    /// The full name announced for an abbreviated option.
    pub accessible_name: Option<String>,
}

/// One node of a tree, ready for a peer: what the factory reads to create or update it.
#[derive(Clone, Debug)]
pub struct ResolvedNode {
    pub id: NodeId,
    /// The node above this one; `None` for the root.
    pub parent: Option<NodeId>,
    /// The place among its siblings.
    pub index: usize,
    pub kind: NodeKind,
    /// The text, resolved by the localizer of the moment.
    pub text: Option<String>,
    /// The name an assistive technology gives the node, resolved by the localizer of the
    /// moment. When set, a library hands it to the technology as the node's name and never
    /// draws it; `text` stays what the node shows. `None` leaves the name to what the library
    /// derives from the node, as before. A change of it reaches the existing peer.
    pub accessible_name: Option<String>,
    pub role: Role,
    /// The shortcut hint a menu entry shows, or the combination the Layouts cycle keys draw as
    /// key caps; a library draws it and never decides it. A change of it reaches the existing peer.
    pub accelerator: Option<TrayShortcut>,
    /// What the node reports; a provider draws a failure apart from information.
    pub level: Level,
    /// Whether a screen reader is told each change of the node's text, and how; the
    /// realizer asks the peer to tell it ([`Peer::announce`]).
    ///
    /// [`Peer::announce`]: super::super::peers::Peer::announce
    pub live: Option<Live>,
    /// Structure and semantic names; a library reads them through its translation table.
    pub layout: LayoutSpec,
    pub position: Position,
    /// The options of a choice, in display order; empty for any other kind.
    pub options: Vec<ResolvedOption>,
    /// The index in `options` of the option chosen; `None` while none is.
    pub selected: Option<usize>,
    /// Whether the user can act on the node; a library shows it and never decides it.
    pub enabled: bool,
    /// The text that says why the node is disabled, resolved by the localizer of the moment;
    /// `None` while the node is enabled or has no reason to give. A library shows it and never
    /// reads it back from its widget.
    pub disabled_reason: Option<String>,
    /// The value the node shows; a library draws it and never reads its widget back.
    pub state: NodeState,
    /// The text that says why the node asks for attention, resolved by the localizer of the
    /// moment; `None` for every node that asks for nothing.
    pub attention: Option<String>,
    /// The section a link opens; the core declares it, no library decides it.
    pub opens: Option<SectionId>,
    /// What a preview draws; `None` for every node that is not a preview.
    pub preview: Option<PreviewFrame>,
    /// What a monitor-topology selector draws; `None` for every node that is not a topology
    /// selector.
    pub monitor_topology: Option<MonitorTopology>,
    /// The grid and the strokes of a diagram; `None` for every node that is not a diagram.
    pub diagram: Option<DiagramGeometry>,
    /// What a drawn card shows; `None` for every node a native control realizes.
    pub miniature: Option<Miniature>,
    /// The symbol a button shows beside its text; `None` for every node without one.
    pub symbol: Option<Symbol>,
    /// The symbol's drawn ink, or the native default when absent.
    pub symbol_ink: Option<SymbolInk>,
    /// The level at which the node's text heads what follows it; `None` for a node that is no
    /// heading. A library hands it to its accessibility technology.
    pub heading: Option<HeadingLevel>,
    /// The note a fold shows beside its title, resolved by the localizer of the moment;
    /// `None` for every node that is not a fold.
    pub summary: Option<String>,
    /// Whether the user may select and copy the node's text while it stays read-only: a fact
    /// the session reported. A library hands the fact to its native text and never decides
    /// which text qualifies.
    pub selectable: bool,
    /// What activating the node does; `None` for a node that acts on nothing.
    pub action: Option<crate::tray::TrayAction>,
    /// The children that are the options of a single choice; empty when they are no choice.
    pub choices: Vec<NodeId>,
    /// The nodes whose text explains this one (a row's help line under its title): a reader
    /// announces them after the control's name, and they never name it. The tree declares
    /// the relation once; each library realizes it as its toolkit allows.
    pub described_by: Vec<NodeId>,
    /// The text of `described_by`: the notes' text joined, resolved by the localizer of the
    /// moment, whatever their order in the tree; `None` when the node has no note to say.
    /// A library hands it to its accessibility technology and never reads a widget back for
    /// it. A change of it reaches the existing peer.
    pub description: Option<String>,
    /// Whether `description` opens with the node's own text (a box's unit) before its notes'
    /// text: a toolkit that reads a description relation in place of the description itself
    /// relates no notes to the node, so a reader still hears that text.
    pub own_description: bool,
    /// The drawn text style of the node's text, read from `drawn`; `None` for text in a role
    /// of the text scale.
    pub drawn_text: Option<DrawnText>,
    /// The size class the library draws the control in.
    pub control_size: ControlSize,
    /// Whether the node only pictures what a node beside it names: a library keeps it out of
    /// the accessibility tree.
    pub decorative: bool,
    /// The class the part is drawn in, declared by the tree.
    pub look: Look,
    /// How a group is framed, declared by the tree ([`GroupFrame::Bare`] for every node that
    /// is no group). A library realizes it and never works it out again.
    pub frame: GroupFrame,
    /// How a question, a sheet or a dialog acts as a window; `None` for every other node. A
    /// library realizes it and decides none of it.
    pub dialog: Option<DialogBehavior>,
    /// The button Enter presses on a question, a sheet or a dialog
    /// ([`dialogs::default_button`]); `None` for every other node.
    pub default_button: Option<NodeId>,
    /// The button a destructive question draws as destructive: its prominent button when the
    /// node carries [`Level::Failure`]; `None` for every other node.
    pub destructive_button: Option<NodeId>,
    /// Whether the tree draws the node as the prominent action of its surface.
    pub prominent: bool,
    /// Whether the tree draws the node's words at the dimmed opacity (a rule that is off).
    pub dimmed: bool,
    /// The margin between the node's frame and the room its container gives it, outside the
    /// frame on every side: the drawn margin of a card or a failure strip, none for any other
    /// node. A library applies it and never works it out again.
    pub margin: u32,
    /// The drawn values of the realization, shared by every node of it.
    pub drawn: Rc<DrawnValues>,
    /// Whether the realization is in the compact form (the narrow window): [`ResolvedNode::of`]
    /// gives the wide form and the realizer sets the form it realizes. A library that sizes
    /// a control by the form reads it here.
    pub compact: bool,
    /// The identifier the accessibility technology and the UI tests find a control by: the
    /// control id of the row the control is in. `None` for a node that is no control of a row.
    pub automation_id: Option<String>,
    /// The identifier of the box beside the knob of a number; `None` for any other node.
    pub value_automation_id: Option<String>,
    /// The section a nav item opens; `None` for any other node. Its [`symbol`](Self::symbol)
    /// is [`Symbol::Section`] of it.
    pub section: Option<SectionId>,
    /// The text the box of a number shows ([`NumberState::shown_text`]); `None` for any other
    /// node. A library never formats the value nor reads the box back.
    pub shown_text: Option<String>,
    /// The node that groups a radio with the radios beside it: the node above it, or the one
    /// above its option when an option holds the radio and its help line. `None` for any other
    /// node. The realizer sets it.
    pub radio_group: Option<NodeId>,
    /// Whether the node is the title that opens a page: the line the window's own heading
    /// repeats. The realizer sets it; the title of a card is not one.
    pub page_title: bool,
    /// Whether a shortcut recorder listens for a combination now, as the core holds it; the
    /// library shows the prompt while it is set and keeps no copy.
    pub recording: bool,
    /// The idle recorder is an action button beside the current combination.
    pub shortcut_action: bool,
    /// Whether a number shows its box alone, with no knob beside it, as the core declares it.
    pub box_only: bool,
    /// The part of the text that is a command, set in the fixed-width font, as the core
    /// declares it.
    pub code: Option<String>,
    /// Whether a number is drawn as a minus button, its value and a plus button in place of a
    /// knob and a box: a small count.
    pub stepper: bool,
    /// The unit written after the value of a number, resolved by the localizer of the moment;
    /// `None` for every other node and for a number with no unit.
    pub unit: Option<String>,
    /// What an assistive technology says as the value of a slider with marks.
    pub value_text: Option<String>,
    /// The key caps of the combination a recorder holds, one title per cap; empty for any
    /// other node and for a recorder with no combination. A library draws them and splits
    /// nothing.
    pub keycaps: Vec<String>,
    /// The text a recorder shows while it holds no combination (and is not recording);
    /// `None` for any other node and while it holds one.
    pub off_text: Option<String>,
    /// The recorder's listening prompt, independent of its resting caption.
    pub shortcut_prompt: Option<String>,
    /// What a reader speaks for a recorder: the command and its combination as one element;
    /// `None` for any other node.
    pub spoken_label: Option<String>,
    /// The same message with explicit separators for readers of button descriptions.
    pub(super) spoken_combination: Option<String>,
    /// Whether the row that holds a switch, a number, a pop-up, a colour button or a text field
    /// draws its caption, however its group is framed: the control draws none of its own. `false` for any
    /// other node.
    pub row_captions: bool,
    /// The surface under the node's own text. A library paints the text over it and never
    /// reads the page's brush for it.
    pub ground: Ground,
}

impl ResolvedNode {
    /// The ink of the node's words: the one of its look, else the one its layout names.
    #[must_use]
    pub fn ink(&self) -> Option<crate::toolkit::names::Color> {
        self.look.ink().or(self.layout.ink)
    }
}

/// The surface a text lies on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Ground {
    /// The page or the card, the surface the library already paints under its controls.
    #[default]
    Plain,
    /// A surface the library tints (a verdict box, a pill): the text paints no ground of its
    /// own, so the tint shows through.
    Tinted,
}

/// Text exposed to an accessibility bridge for one control.
pub struct ReaderText {
    /// The control's accessible name or caption.
    pub name: String,
    /// A binding carried separately by the button, when supported.
    pub value: Option<String>,
    /// Help and any binding the reader needs to hear in the description.
    pub description: Option<String>,
}

impl ResolvedNode {
    /// A session action speaks its subject with the binding. Other recorders
    /// need the binding in the description only when the bridge drops the value.
    #[must_use]
    pub fn reader_text(&self, passes_button_value: bool) -> ReaderText {
        let mut read = ReaderText {
            name: self
                .accessible_name
                .as_ref()
                .or(self.text.as_ref())
                .cloned()
                .unwrap_or_default(),
            value: None,
            description: self.description.clone(),
        };
        if self.recording || self.keycaps.is_empty() {
            return read;
        }
        let keys = self.keycaps.join(crate::preferences::KEY_JOIN);
        let line = if let Some(spoken) = &self.spoken_combination {
            if let Some(caption) = &self.text {
                read.name.clone_from(caption);
            }
            spoken
        } else if passes_button_value {
            read.value = Some(keys);
            return read;
        } else {
            &keys
        };
        read.description = Some(match self.description.as_deref() {
            Some(help) if help != keys => {
                let notes = help
                    .strip_prefix(keys.as_str())
                    .and_then(|rest| rest.strip_prefix(' '))
                    .unwrap_or(help);
                format!("{notes} {line}")
            }
            _ => line.clone(),
        });
        read
    }
}

impl ResolvedNode {
    /// The weight the platform draws the node's heading in: the one the node asks for, else the
    /// page's own heading weight for the title of a page (`level` 1), else a group's. Every
    /// heading of one level reads in one weight, whether a group or a line carries it.
    #[must_use]
    pub fn heading_weight(&self, level: u8) -> crate::toolkit::layout::Weight {
        use crate::toolkit::layout::Weight;
        match self.layout.weight {
            Weight::Regular if level == 1 => self.drawn.page_heading_weight,
            Weight::Regular => self.drawn.group_heading_weight,
            asked => asked,
        }
    }

    /// The width of the plain number box of a row ([`crate::toolkit::layout::value_box_width`]);
    /// `None` for any other node.
    #[must_use]
    pub fn value_box_width(&self) -> Option<crate::toolkit::names::Measure> {
        crate::toolkit::layout::value_box_width(self.kind, &self.layout)
    }

    /// Builds the node a realizer hands a factory from a tree node, its place
    /// among its siblings and its position. The text, the accessible name and
    /// the options are resolved by `localizer`.
    ///
    /// Libraries and their tests build a `ResolvedNode` only through this
    /// constructor, never as a struct literal, so a field added later reaches
    /// them without breaking them.
    pub fn of(
        node: &TreeNode,
        parent: Option<NodeId>,
        index: usize,
        position: Position,
        localizer: &Localizer,
        drawn: Rc<DrawnValues>,
    ) -> ResolvedNode {
        let section = nav::section_of(&node.id).filter(|_| node.kind == NodeKind::NavItem);
        let automation_id = automation_id_of(node);
        let recorder_text = match &node.state {
            NodeState::Text(text) if node.kind == NodeKind::ShortcutRecorder => Some(text),
            _ => None,
        };
        let keycaps = recorder_text
            .map(|text| keycap_titles(text, localizer))
            .unwrap_or_default();
        let off_text = recorder_text
            .filter(|_| keycaps.is_empty())
            .map(|_| node.shortcut_empty_text(localizer));
        let spoken = |combination: String| {
            node.subject.as_ref().map(|subject| {
                localizer.text_with_pairs(
                    "ui-shortcut-row-spoken",
                    &[
                        ("action", subject.resolve(localizer)),
                        ("combination", combination),
                    ],
                )
            })
        };
        let spoken_label = recorder_text
            .and_then(|_| spoken(off_text.clone().unwrap_or_else(|| keycaps.concat())));
        // A fact that carries a value (a line, or a tag) draws the value; its own text then
        // names it. A note whose state is a raw text (a message the system gave) draws that
        // text and is named by it.
        let value = match (&node.kind, &node.state) {
            (NodeKind::Info | NodeKind::Note | NodeKind::Chip, NodeState::Text(value)) => {
                Some(value.clone())
            }
            _ => None,
        };
        let text = node.text.as_ref().map(|text| text.resolve(localizer));
        let accessible_name = node
            .accessible_name
            .as_ref()
            .map(|name| name.resolve(localizer))
            .or_else(|| value.as_ref().and(text.clone()))
            .or_else(|| value.clone().filter(|_| node.kind == NodeKind::Note));
        let spoken_combination =
            if !keycaps.is_empty() && (node.shortcut_action || text == accessible_name) {
                spoken(keycaps.join(crate::preferences::KEY_JOIN))
            } else {
                None
            };
        ResolvedNode {
            id: node.id.clone(),
            parent,
            index,
            kind: node.kind,
            text: value.or(text),
            accessible_name,
            role: node.role,
            accelerator: node.accelerator.clone(),
            level: node.level,
            live: node.live,
            layout: LayoutSpec {
                // A row with no title has none to keep at the lead of its line.
                anchor: node.layout.anchor.or_else(|| {
                    dialogs::behavior(node)
                        .is_some_and(|behavior| behavior.attached_to_owner)
                        .then_some(drawn.sheet_anchor)
                }),
                trail: node.layout.trail && node.text.is_some(),
                size: row_size(node),
                ..node.layout
            },
            position,
            options: node
                .options
                .iter()
                .map(|option| ResolvedOption {
                    key: option.key.clone(),
                    text: option.text.resolve(localizer),
                    accessible_name: option
                        .accessible_name
                        .as_ref()
                        .map(|name| name.resolve(localizer)),
                })
                .collect(),
            selected: node.selected,
            enabled: node.enabled,
            disabled_reason: node
                .disabled_reason
                .as_ref()
                .map(|reason| reason.resolve(localizer)),
            state: node.state.clone(),
            attention: node
                .attention
                .as_ref()
                .map(|attention| attention.resolve(localizer)),
            opens: node.opens,
            preview: node.preview,
            monitor_topology: node.monitor_topology.clone(),
            diagram: node.diagram.clone(),
            miniature: node.miniature.clone(),
            symbol: node
                .symbol
                .or(section.map(Symbol::Section))
                .or((node.kind == NodeKind::Fold).then_some(Symbol::Disclosure)),
            symbol_ink: node.symbol_ink,
            heading: node.heading,
            summary: node
                .summary
                .as_ref()
                .map(|summary| summary.resolve(localizer)),
            selectable: node.selectable,
            action: node.action.clone(),
            choices: node.choices.clone(),
            described_by: node.described_by.clone(),
            description: None,
            own_description: node.description.is_some(),
            drawn_text: node.drawn_text,
            control_size: node.control_size,
            decorative: node.decorative,
            look: node.look,
            frame: node.frame,
            dialog: dialogs::behavior(node),
            default_button: dialogs::default_button(node),
            destructive_button: node
                .children
                .iter()
                .find(|child| child.prominent)
                .filter(|_| node.kind == NodeKind::Question && node.level == Level::Failure)
                .map(|child| child.id.clone()),
            prominent: node.prominent,
            dimmed: node.dimmed,
            margin: margin_of(node, &drawn),
            drawn,
            compact: false,
            automation_id: automation_id.clone(),
            value_automation_id: automation_id
                .filter(|_| node.kind == NodeKind::Number)
                .map(|id| format!("{id}.value")),
            section,
            shown_text: match &node.state {
                NodeState::Number(number) if node.kind == NodeKind::Number => {
                    Some(number.shown_text())
                }
                _ => None,
            },
            radio_group: None,
            page_title: false,
            recording: node.recording,
            shortcut_action: node.shortcut_action,
            box_only: node.box_only,
            code: node.code.clone(),
            stepper: node.stepper,
            unit: node.unit.as_ref().map(|unit| unit.resolve(localizer)),
            value_text: node.value_text.as_ref().map(|text| text.resolve(localizer)),
            keycaps,
            off_text,
            shortcut_prompt: (node.kind == NodeKind::ShortcutRecorder)
                .then(|| node.shortcut_prompt(localizer)),
            spoken_label,
            spoken_combination,
            row_captions: false,
            ground: Ground::Plain,
        }
    }
}

/// The kinds of control a row holds: the ones an accessibility technology finds by the id of
/// the row.
pub(super) const fn is_row_control(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Switch
            | NodeKind::Choice
            | NodeKind::Radio
            | NodeKind::Number
            | NodeKind::Color
            | NodeKind::Entry
            | NodeKind::Button
            | NodeKind::Link
            | NodeKind::Table
    )
}

/// The control id of the row `node` is a control of.
pub(super) fn automation_id_of(node: &TreeNode) -> Option<String> {
    node.id
        .key("row")
        .filter(|_| is_row_control(node.kind))
        .map(str::to_owned)
}

/// The node's own description followed by the text of the notes `node` is described by,
/// joined: a note is found by its id in `tree` wherever it stands, so a help line after its
/// control is read as well as one before it, then [`unwritten_reason`]. `None` when `node` has
/// none of them.
pub fn described_text(tree: &Tree, node: &TreeNode, localizer: &Localizer) -> Option<String> {
    described_in(tree.root(), node, localizer)
}

/// [`described_text`] for a provider that draws the part of a tree under `root`.
pub fn described_in(root: &TreeNode, node: &TreeNode, localizer: &Localizer) -> Option<String> {
    joined(
        node.description
            .iter()
            .chain(notes(root, node))
            .chain(unwritten_reason(root, node)),
        localizer,
    )
}

/// The reason `node` is off that none of its own texts says, so a reader hears it once, also
/// where the page draws no line for it. A group says nothing: each control in it does.
pub(crate) fn unwritten_reason<'a>(
    root: &'a TreeNode,
    node: &'a TreeNode,
) -> Option<&'a crate::toolkit::component::TextRef> {
    let reason = node.disabled_reason.as_ref()?;
    let written = node.description.iter().chain(notes(root, node));
    (!node.enabled
        && node.kind != NodeKind::Group
        && !written.into_iter().any(|text| text == reason))
    .then_some(reason)
}

/// The text of the notes `node` is described by, joined, without the node's own description:
/// what a provider draws as the help line under the control. `None` when there is no note.
pub fn note_text(tree: &Tree, node: &TreeNode, localizer: &Localizer) -> Option<String> {
    joined(notes(tree.root(), node), localizer)
}

fn notes<'a>(
    root: &'a TreeNode,
    node: &'a TreeNode,
) -> impl Iterator<Item = &'a crate::toolkit::component::TextRef> {
    node.described_by
        .iter()
        .filter_map(|id| root.nodes().find(|note| note.id == *id)?.text.as_ref())
}

fn joined<'a>(
    texts: impl Iterator<Item = &'a crate::toolkit::component::TextRef>,
    localizer: &Localizer,
) -> Option<String> {
    let text: Vec<String> = texts.map(|text| text.resolve(localizer)).collect();
    (!text.is_empty()).then(|| text.join(" "))
}

#[cfg(test)]
mod shortcut_reader {
    use super::*;
    use crate::toolkit::{component::TextRef, id::Surface};

    #[test]
    fn a_shortcut_is_read_once_with_its_notes_and_its_button_name() {
        let words = Localizer::with_locale("en");
        for action in [false, true] {
            let mut tree = TreeNode::new(
                NodeId::root(Surface::Preferences),
                NodeKind::ShortcutRecorder,
            )
            .with_state(NodeState::Text("<Control>F9".into()))
            .with_subject(TextRef::verbatim("Pause"))
            .with_accessible_name(TextRef::verbatim("Record shortcut"));
            tree = if action {
                tree.with_shortcut_action(TextRef::verbatim("Change"))
            } else {
                tree.with_text(TextRef::verbatim("Press keys"))
            };
            let mut node = ResolvedNode::of(
                &tree,
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 24,
                }),
                &words,
                Rc::new(DrawnValues::DEFAULT),
            );
            let [modifier, key] = node.keycaps.as_slice() else {
                panic!("expected two keys")
            };
            let keys = format!("{modifier}+{key}");
            assert_eq!(
                node.spoken_label,
                Some(format!("Pause, shortcut {modifier}{key}"))
            );
            for passes_value in [false, true] {
                for help in [None, Some(keys.clone()), Some(format!("{keys} Help"))] {
                    node.description.clone_from(&help);
                    let read = node.reader_text(passes_value);
                    assert_eq!(read.name, if action { "Change" } else { "Record shortcut" });
                    let separate = passes_value && !action;
                    assert_eq!(read.value, separate.then(|| keys.clone()));
                    let notes = if help.as_ref().is_some_and(|s| s.ends_with("Help")) {
                        "Help "
                    } else {
                        ""
                    };
                    let expected = if action {
                        Some(format!("{notes}Pause, shortcut {keys}"))
                    } else if separate {
                        help
                    } else {
                        Some(format!("{notes}{keys}"))
                    };
                    assert_eq!(read.description, expected);
                }
            }
        }
    }
}
