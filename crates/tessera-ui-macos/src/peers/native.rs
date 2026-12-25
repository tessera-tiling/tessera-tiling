// SPDX-License-Identifier: GPL-3.0-or-later
//! What a peer holds (`Native`), where its children go (`Slot`) and the record of what was made (`Scene`).

use std::any::Any;
use std::collections::HashMap;

use objc2::Message;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSControl, NSLayoutConstraint, NSMenuItem, NSMutableParagraphStyle,
    NSPopUpButton, NSScrollView, NSSlider, NSStackView, NSStepper, NSSwitch, NSTableCellView,
    NSTableView, NSTextField, NSTextView, NSView,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{LayoutSpec, Region};
use tessera_ui::toolkit::names::{Measure, Text};

use super::add_row::AddRowButton;
use super::board::WrapBoard;
use super::chip::ChipButton;
use super::recorder::Recorder;
use super::sidebar::NavSource;
use super::text::show_text;
use crate::preferences::widgets::Window;
use crate::profile::AppKitRole;
use tessera_ui_tables::macos::AppKitTable;

/// Where the children of a node attach.
#[derive(Clone)]
pub(super) enum Slot {
    /// An arranged subview of a stack.
    Stack(Retained<NSStackView>),
    /// The body of a fold: the header stands above the stack, so even its first child has a
    /// part above it, and keeps its line (`LayoutSpec::divider`, `.fold>.row`).
    Headed(Retained<NSStackView>),
    /// The window of the shell: the children of the sidebar region go to the sidebar column,
    /// those of the header region to the strip across the window, every other child to the
    /// detail column.
    Split {
        sidebar: Retained<NSStackView>,
        detail: Retained<NSStackView>,
        header: Retained<NSStackView>,
    },
    /// A stack whose first arranged subview is the peer's own label: the children of the node
    /// start after it.
    Titled(Retained<NSStackView>),
    /// A row of the sidebar list: its children are the rows of the table.
    Rows {
        source: Retained<NavSource>,
        table: Retained<NSTableView>,
    },
    /// A flow of cards that wraps: the cards are its subviews, in the order of the tree, and
    /// it lays them out in lines itself.
    Board(Retained<WrapBoard>),
    /// A group whose children wrap: the title stands above the board that lays them out.
    Wrapped { board: Retained<WrapBoard> },
    /// A list whose rows scroll: the children are rows of the document `rows`, but for those
    /// that stay at its foot while the rows scroll, which go to `sticky` under the scroll view.
    Scrolled {
        rows: Retained<NSStackView>,
        sticky: Retained<NSStackView>,
    },
}

impl Slot {
    /// The stack that takes a child of `region`.
    pub(super) fn stack(&self, region: Region) -> Option<&NSStackView> {
        match self {
            Self::Stack(stack) | Self::Titled(stack) | Self::Headed(stack) => Some(stack),
            Self::Split {
                sidebar,
                detail,
                header,
            } => Some(match region {
                Region::Sidebar => sidebar,
                Region::Header => header,
                _ => detail,
            }),
            Self::Scrolled { rows, .. } => Some(rows),
            // The board places its cards itself, with no stack between.
            Self::Rows { .. } | Self::Board(_) | Self::Wrapped { .. } => None,
        }
    }
}

/// What the factory knows about the peers it made, shared with every peer.
#[derive(Default)]
pub(super) struct Scene {
    pub(super) slots: HashMap<NodeId, Slot>,
    /// The outermost native view of each node, to scroll it into view.
    pub(super) views: HashMap<NodeId, Retained<NSView>>,
    pub(super) made: Vec<PeerRecord>,
    /// The stacks that give each child their whole extent across their axis (`Align::Stretch`):
    /// the children that stretch (not the controls) are pinned to it when they are placed.
    pub(super) fills: std::collections::HashSet<NodeId>,
    /// The nodes that take a part of the room their siblings leave (`SizeRule::Fill` or
    /// `SizeRule::Fraction`), with their margin and optional fraction: a part is the frame
    /// and the margin on both sides.
    pub(super) shares: HashMap<NodeId, (u32, Option<(u16, std::num::NonZeroU16)>)>,
    /// The containers whose parts share their main extent, as the core declares it
    /// (`ContainerHint::shares`).
    pub(super) sharing: std::collections::HashSet<NodeId>,
    /// The children that stay at the foot of a list whose rows scroll.
    pub(super) sticky: std::collections::HashSet<NodeId>,
    /// The dialogs whose buttons stand on the line of their title, at its end (`LayoutSpec::
    /// buttons_beside`).
    pub(super) title_lines: std::collections::HashSet<NodeId>,
    /// Dialogs whose core-declared footer follows a flexible spacer.
    pub(super) footer_spacers: std::collections::HashSet<NodeId>,
    /// The containers that put their buttons at one end of their line (`LayoutSpec::buttons`):
    /// the end each names.
    pub(super) button_ends: HashMap<NodeId, tessera_ui::toolkit::layout::Align>,
    /// The titled rows whose description column takes the slack (`Fill`), so the parts after
    /// it trail; an update of the row keeps it (`configure_stack` resets the distribution).
    pub(super) described: std::collections::HashSet<NodeId>,
    /// The headers whose parts trail at the end of the line (`LayoutSpec::trail`).
    pub(super) trailing: std::collections::HashSet<NodeId>,
    /// Button lines of titled windows whose layout declares a button end.
    pub(super) button_lines: HashMap<NodeId, Retained<NSStackView>>,
    /// The node above each node, to find the group a radio belongs to.
    pub(super) parents: HashMap<NodeId, NodeId>,
    /// The margin that stands outside the frame of each node, as the core declares it.
    pub(super) margins: HashMap<NodeId, u32>,
    /// The rows whose container is vertical because the window is compact: their wrapped
    /// controls take the width of the row.
    pub(super) stacked: std::collections::HashSet<NodeId>,
    /// The buttons Escape presses, the ones a dialog's node names as its escape, each with the
    /// content view of its dialog that answers Escape.
    pub(super) escapes: HashMap<NodeId, Retained<crate::preferences::widgets::DialogContent>>,
    /// The button Return presses when it is not the prominent one (a question's cancel), with
    /// the content view of its dialog that answers Return.
    pub(super) enters: HashMap<NodeId, Retained<crate::preferences::widgets::DialogContent>>,
    /// The role a dialog's node names for each of its buttons (default, destructive).
    pub(super) dialog_buttons: HashMap<NodeId, super::window::DialogButton>,
    /// The inset the line under the title of a node stands in by, as the node declares it: a
    /// line beside such a node (the note of a radio) starts that far in.
    pub(super) note_insets: HashMap<NodeId, Measure>,
    /// The room the line above the first child of each fold takes under its header
    /// (`Slot::Headed`): the top of the body, past the padding `configure_stack` gives it.
    pub(super) heads: HashMap<NodeId, f64>,
    /// The nodes that float over a pane and not in the flow of their page, as their node
    /// anchors them.
    pub(super) floating: HashMap<NodeId, Float>,
    /// The cards whose first child, the badge, stands outside the stack of the others.
    pub(super) badged: std::collections::HashSet<NodeId>,
    /// The pane the toasts float over, once the window has made it.
    pub(super) host: Option<Retained<NSView>>,
    /// A chip and the note that describes it, so the note stands under the chip.
    pub(super) chip_columns: HashMap<NodeId, Retained<NSStackView>>,
    /// A note that joins the column of the chip that names it, instead of sitting beside it.
    pub(super) chip_notes: HashMap<NodeId, NodeId>,
    /// The parts that share a height, as the last tree declared them (`LayoutSpec::shared_extent`).
    pub(super) shared: Vec<Retained<NSLayoutConstraint>>,
}

/// How a peer floats over the window that holds it, as the anchor of its node says.
#[derive(Clone, Copy)]
pub(crate) enum Float {
    /// Centred over the window, in both directions.
    Center {
        /// The widest it grows, in points, as its node declares.
        cap: Option<f64>,
    },
    /// Centred across the window, hung from its top edge.
    TopCenter {
        /// The widest it grows, in points, as its node declares.
        cap: Option<f64>,
    },
    /// Centred across the window, the distance above its bottom edge, which the window keeps
    /// from its sides too.
    BottomCenter {
        /// The distance from the bottom edge, in points.
        gap: f64,
        /// The widest it grows, in points, as its node declares.
        cap: Option<f64>,
    },
}

/// One peer the factory made: the node, the component its kind should be, and the native
/// object that realizes it (the table for a sidebar row; none for the HUD, the status item
/// and the notifier, which are the backends of this crate).
#[derive(Clone)]
pub struct PeerRecord {
    pub id: NodeId,
    pub kind: NodeKind,
    pub role: AppKitRole,
    pub object: Option<Retained<AnyObject>>,
    /// The `AXRole` the native object reports now.
    pub ax_role: Option<String>,
}

/// The native object of a peer.
pub(super) enum Native {
    View(Retained<NSView>),
    /// A window of its own, or a sheet when `sheet`.
    Window {
        window: Window,
        sheet: bool,
        /// The structure the dialog node declares (its width and least height, as names); `None`
        /// for a window. The size is taken from it when the dialog opens, over its owner.
        declared: Option<LayoutSpec>,
        /// The title a sheet shows over its content, for a question: a sheet has no title bar.
        title: Option<Retained<NSTextField>>,
    },
    Item(Retained<NSMenuItem>),
    /// A row of the sidebar table.
    Row {
        cell: Retained<NSTableCellView>,
        source: Retained<NavSource>,
        table: Retained<NSTableView>,
    },
    /// A number: the knob and the box beside it, in one stack, or the box alone where the core
    /// declares the number box only. The knob, else the box, is the object the accessibility
    /// tree and the profile name.
    Number {
        outer: Retained<NSStackView>,
        knob: Option<Knob>,
        field: Retained<NSTextField>,
        /// The arrows beside the box of a number the core declares a stepper.
        stepper: Option<Retained<NSStepper>>,
        /// The title of the number, when no row of the page draws it.
        caption: Option<Retained<NSTextField>>,
        /// How hard the title holds its width against the title of the number above.
        hold: f32,
    },
    /// A switch no row titles: the switch and the caption that says what it turns, side by
    /// side. The switch is the object; the stack arranges both.
    Captioned {
        outer: Retained<NSStackView>,
        switch: Retained<NSSwitch>,
        caption: Retained<NSTextField>,
    },
    /// A row of a page: the stack of its parts, led by the label that shows the node's own
    /// text. The stack is the object the accessibility tree and the profile name; the label is
    /// hidden while the node carries no text.
    Titled {
        outer: Retained<NSStackView>,
        label: Retained<NSTextField>,
        /// Whether the node is a text (a note): its object is the label, the profile's text
        /// class, and the stack around it only arranges the parts it holds.
        text: bool,
        /// The card the stack sits in when the tree declares the row boxed; the parent
        /// arranges it instead of the stack.
        card: Option<Retained<NSView>>,
    },
    /// The sidebar's list: the scrolled table of the nav items.
    SourceList {
        scroll: Retained<NSScrollView>,
        table: Retained<NSTableView>,
    },
}

/// The knob of a number: the slider and its width, which follows the form of the row it sits
/// in.
pub(super) struct Knob {
    pub(super) slider: Retained<NSSlider>,
    pub(super) width: Retained<NSLayoutConstraint>,
}

/// The object of a number: its knob, else its box.
pub(super) fn number_object<'a>(knob: Option<&'a Knob>, field: &'a NSTextField) -> &'a NSControl {
    knob.map_or(field, |knob| &knob.slider)
}

impl Native {
    /// The controls of a number that carry its name, its help and the reason it is off: the
    /// knob, when it has one, and the box. None for any other object.
    pub(super) fn number_controls(&self) -> Vec<&NSControl> {
        match self {
            Self::Number {
                knob,
                field,
                stepper,
                ..
            } => knob
                .iter()
                .map(|knob| -> &NSControl { &knob.slider })
                .chain([&**field as &NSControl])
                .chain(stepper.iter().map(|stepper| -> &NSControl { stepper }))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn object(&self) -> &AnyObject {
        match self {
            Self::View(view) => view,
            Self::Window { window, .. } => window.native(),
            Self::Item(item) => item,
            Self::Number { knob, field, .. } => number_object(knob.as_ref(), field),
            Self::Captioned { switch, .. } => switch,
            Self::Titled {
                label, text: true, ..
            } => label,
            Self::Titled { outer, .. } => outer,
            Self::Row { table, .. } | Self::SourceList { table, .. } => table,
        }
    }

    pub(super) fn ax_role(&self) -> Option<String> {
        let role = match self {
            Self::View(view) => view.accessibilityRole(),
            Self::Window { window, .. } => window.native().accessibilityRole(),
            Self::Item(item) => item.accessibilityRole(),
            Self::Row { cell, .. } => cell.accessibilityRole(),
            Self::Number { knob, field, .. } => {
                number_object(knob.as_ref(), field).accessibilityRole()
            }
            Self::Captioned { switch, .. } => switch.accessibilityRole(),
            Self::Titled {
                label, text: true, ..
            } => label.accessibilityRole(),
            Self::Titled { outer, .. } => outer.accessibilityRole(),
            Self::SourceList { table, .. } => table.accessibilityRole(),
        };
        role.map(|role| role.to_string())
    }

    pub(super) fn view(&self) -> Option<&NSView> {
        match self {
            Self::View(view) => Some(view),
            _ => None,
        }
    }

    /// The outermost view of the object, the one its parent arranges.
    pub(super) fn outer(&self) -> Option<&NSView> {
        match self {
            Self::View(view) => Some(view),
            Self::Titled {
                card: Some(card), ..
            } => Some(card),
            Self::Number { outer, .. }
            | Self::Captioned { outer, .. }
            | Self::Titled { outer, .. } => Some(outer),
            Self::SourceList { scroll, .. } => Some(scroll),
            _ => None,
        }
    }

    /// Gives the native object the text of its node: the value of a label, the title of a
    /// button, window or item, the prompt of an editable field and the caption of a switch.
    /// The name the accessibility tree reads is [`Self::name`]'s.
    pub(super) fn set_text(&self, text: &str) {
        let text = NSString::from_str(text);
        match self {
            Self::View(view) => {
                if let Some(text_view) = view.downcast_ref::<NSTextView>() {
                    text_view.setString(&text);
                    text_view.setNeedsLayout(true);
                    return;
                }
                if let Some(field) = view.downcast_ref::<NSTextField>()
                    && !field.isEditable()
                {
                    show_text(field, &text);
                    // A board of lines places a card by what its text needs: a new text asks it again.
                    // SAFETY: a plain getter of a view of the window, on the main thread.
                    let mut up = unsafe { field.superview() };
                    while let Some(view) = up {
                        if let Some(board) = view.downcast_ref::<WrapBoard>() {
                            board.setNeedsLayout(true);
                        }
                        // SAFETY: as above.
                        up = unsafe { view.superview() };
                    }
                } else if let Some(button) = view.downcast_ref::<NSButton>()
                    && view.downcast_ref::<NSPopUpButton>().is_none()
                    && view.downcast_ref::<Recorder>().is_none()
                    && view.downcast_ref::<ChipButton>().is_none()
                    && view.downcast_ref::<AddRowButton>().is_none()
                {
                    // Button text draws the line height the core declares for
                    // the body (13 x 1.45 = 18.85); the system title line is shorter, and
                    // the row that measures its text stands on it.
                    let line = AppKitTable.text(Text::Body);
                    let paragraph = NSMutableParagraphStyle::new();
                    paragraph.setMinimumLineHeight(line);
                    paragraph.setMaximumLineHeight(line);
                    paragraph.setAlignment(button.alignment());
                    let style: Retained<AnyObject> = paragraph.into();
                    let attributes = NSDictionary::from_retained_objects(
                        &[&*NSString::from_str("NSParagraphStyle")],
                        &[style],
                    );
                    // SAFETY: the paragraph style is the value the key names.
                    let title =
                        unsafe { NSAttributedString::new_with_attributes(&text, &attributes) };
                    button.setAttributedTitle(&title);
                    // A title the line cuts is whole in the tooltip.
                    button.setToolTip(Some(&text));
                } else if let Some(chip) = view.downcast_ref::<ChipButton>() {
                    chip.show(&text);
                } else if let Some(row) = view.downcast_ref::<AddRowButton>() {
                    row.show(&text);
                } else if let Some(field) = view.downcast_ref::<NSTextField>() {
                    // The text of an editable field is what it asks for.
                    field.setPlaceholderString(Some(&text));
                }
            }
            Self::Window { window, title, .. } => {
                window.set_title(&text.to_string());
                if let Some(title) = title {
                    title.setStringValue(&text);
                }
            }
            Self::Item(item) => item.setTitle(&text),
            Self::Row { cell, table, .. } => {
                // SAFETY: reading the text field of a cell is always valid.
                if let Some(name) = unsafe { cell.textField() } {
                    name.setStringValue(&text);
                }
                table.reloadData();
            }
            Self::Captioned { caption, .. } => show_text(caption, &text),
            Self::Number { caption, .. } => {
                if let Some(caption) = caption {
                    caption.setStringValue(&text);
                }
                for control in self.number_controls() {
                    control.setAccessibilityLabel(Some(&text));
                }
            }
            Self::Titled { label, .. } => {
                show_text(label, &text);
                // A text the line cuts is whole in the tooltip.
                label.setToolTip(Some(&text));
                label.setHidden(text.is_empty());
            }
            Self::SourceList { .. } => {}
        }
    }

    /// Names the object the accessibility tree reads for the node: the switch of a captioned
    /// switch, the label of a text, the stack of a row or a group, the cell of a sidebar row,
    /// the table of the sidebar. A number names its knob and its box from its own node.
    pub(super) fn name(&self, name: &str) {
        let name = NSString::from_str(name);
        let name = Some(&*name);
        match self {
            Self::View(view) => view.setAccessibilityLabel(name),
            Self::Window { window, .. } => window.native().setAccessibilityLabel(name),
            Self::Item(item) => item.setAccessibilityLabel(name),
            Self::Row { cell, .. } => cell.setAccessibilityLabel(name),
            Self::Captioned { switch, .. } => switch.setAccessibilityLabel(name),
            Self::Titled {
                label, text: true, ..
            } => label.setAccessibilityLabel(name),
            Self::Titled { outer, .. } => outer.setAccessibilityLabel(name),
            Self::SourceList { table, .. } => table.setAccessibilityLabel(name),
            Self::Number { .. } => {}
        }
    }
}

/// What a factory method makes before the peer is registered.
pub(super) struct Built {
    pub(super) native: Native,
    pub(super) slot: Option<Slot>,
    /// The target or delegate the native control holds weakly.
    pub(super) owner: Option<Box<dyn Any>>,
}

impl Built {
    pub(super) fn view(view: Retained<impl AsRef<NSView> + objc2::Message>) -> Self {
        Self {
            native: Native::View(view.as_ref().retain()),
            slot: None,
            owner: None,
        }
    }

    pub(super) fn with_slot(mut self, slot: Slot) -> Self {
        self.slot = Some(slot);
        self
    }
}
