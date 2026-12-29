// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK realizer of the neutral node tree: [`GtkFactory`] makes one native peer per node, and
//! the peers keep what the tree cannot hold (focus, scroll, an open dialog, a chord in progress).
//!
//! The structure of a node arrives as names. A container takes the axis, the alignment, the gap
//! and the padding of its [`ContainerHint`], and the table of [`GnomeHig`] turns each name into
//! its native value; a child takes its alignment and its size rule from the layout of its node.
//! No number of design lives here.

pub(crate) mod factory;
pub(crate) mod hud;
pub(crate) use inline_flow::INLINE_RUN;
pub(crate) mod card_box;
mod inline_flow;
mod least_width;
mod recorder;
mod row_columns;

use flow_widget::FlowWidget;

pub use factory::{GroupFrame, GtkFactory, PeerRecord};
pub use hud::GtkHudWindow;
pub(crate) use recorder::press_of;
pub use recorder::GtkRecorder;
pub use tessera_ui_tables::gtk::XfceGreybird;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::component::{Level, Look, NodeKind, NodeState, NumberState, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::ScreenReaderAnnouncer;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    allocate_row, child_form, child_hints, container_form, peer_cross_alignment, Align, Axis,
    ChildHint, Compact, ContainerHint, Inset, LayoutSpec, Region, ShellFrame, SizeRule, Span,
    TranslationTable,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text, AREA_SEGMENT_STYLE};
use tessera_ui::toolkit::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, Peer, SearchPeer, ToastPeer, WindowPeer,
};
use tessera_ui::Design;
pub use tessera_ui_platform_freedesktop::{SniTrayBackend, SystemNotificationBackend};

use crate::preferences::pictures::picture::Picture;
use crate::preferences::widgets::name_control;
use tessera_ui_tables::gtk::{GnomeHig, TOAST_CLASS, UNSET_SIZE};

mod host;
mod look;
mod peer_core;
mod slots;
mod text_sink;
use host::*;
pub use look::*;
use peer_core::*;
use slots::*;
use text_sink::*;

/// The class a shortcut recorder carries while it waits for a chord.
pub const RECORDING_CLASS: &str = "recording";

/// The class of the row GTK wraps around a widget of a list: it takes the theme's own padding
/// away (`factory.rs`), so the row is as high and as wide as what it holds.
const ROW_CLASS: &str = "tessera-row";

/// A group-frame row that holds a flush card: the card pads its own rows, so the row adds none.
const FLUSH_ROW_CLASS: &str = "tessera-flush-row";

/// The class of the window while it is in the compact form: a framed group pads its rows only
/// there, where the wide form's resolver expects the control to span the row.
pub const COMPACT_CLASS: &str = "tessera-compact";

/// The class of the body of a banner, whose strip carries the padding.
pub(crate) const BANNER_BODY_CLASS: &str = "tessera-banner-body";

/// Zero spacing on a `GtkBox` whose per-child margins carry the declared gaps.
const NO_GAP: i32 = 0;

/// The icon of a launcher whose own icon the theme does not have.
const GENERIC_LAUNCHER_ICON: &str = "application-x-executable-symbolic";
/// Speaks `text` from the window holding `widget` (falling back to `widget` when detached):
/// newly inserted live widgets have an unrealized AT context that GTK would drop.
pub(crate) fn announce(
    widget: &gtk4::Widget,
    text: &str,
    live: tessera_ui::toolkit::component::Live,
) {
    let target: gtk4::Accessible = widget
        .root()
        .map_or_else(|| widget.clone().upcast(), |root| root.upcast());
    ScreenReaderAnnouncer::announce(
        &crate::platform::GtkScreenReaderAnnouncer::new(&target),
        text,
        live,
    );
}

/// Gives a peer the methods every peer has, through its core.
macro_rules! peer_through_core {
    ($($peer:ty),* $(,)?) => {$(
        impl Peer for $peer {
            fn update(&mut self, node: &ResolvedNode) {
                self.core.update(node);
            }

            fn move_to(&mut self, index: usize) {
                self.core.move_to(index);
            }

            fn remove(&mut self) {
                self.core.remove();
            }

            fn announce(&mut self, text: &str, live: tessera_ui::toolkit::component::Live) {
                announce(&self.core.widget, text, live);
            }
        }
    )*};
}

/// A row, a control, a group or a piece of chrome with no behaviour of its own.
pub struct GtkControl {
    core: Core,
}

/// The Preferences window.
pub struct GtkWindow {
    core: Core,
    window: gtk4::Window,
}

/// A list of rows.
pub struct GtkList {
    core: Core,
}

/// A card, drawn with the card values of the realization: no native list inside (OWNER
///
pub struct GtkCard {
    core: Core,
}

/// The area board.
pub struct GtkBoard {
    core: Core,
}

/// A modal dialog, a question, a sheet or a secondary window.
pub struct GtkDialog {
    core: Core,
    /// What `present` and `close` act on; a question acts on the surface that holds it.
    surface: Option<Surface>,
}

/// The transient message at the foot of the window.
pub struct GtkToast {
    core: Core,
}

/// The search field, or its popup of results.
pub struct GtkSearch {
    core: Core,
    /// Where the focus goes: the field.
    field: gtk4::Widget,
}

/// A diagram or a preview, sized by the drawn values of the realization.
pub struct GtkDiagram {
    core: Core,
    area: gtk4::DrawingArea,
    size: fn(&DrawnValues) -> (i32, i32),
    /// What the area paints from its node; the HUD thumbnail paints its own.
    picture: Option<Picture>,
    symbol_node: Option<Rc<RefCell<ResolvedNode>>>,
}

#[cfg(feature = "test-support")]
impl GtkDiagram {
    /// Drives the neutral picture player at an explicit elapsed time in conformance tests.
    pub fn set_picture_time_for_test(&self, now: u64) {
        if let Some(picture) = &self.picture {
            picture.set_test_time(now);
        }
    }
}

peer_through_core!(GtkWindow, GtkList, GtkBoard, GtkDialog, GtkSearch);

/// The class of the shortcut row that records: the accent tints its fill (`.sc-row.rec`).
const RECORDING_ROW_CLASS: &str = "tessera-recording-row";

impl Peer for GtkControl {
    fn update(&mut self, node: &ResolvedNode) {
        self.core.update(node);
        if node.look == Look::ShortcutRow {
            if matches!(node.state, NodeState::Checked(true)) {
                self.core.widget.add_css_class(RECORDING_ROW_CLASS);
            } else {
                self.core.widget.remove_css_class(RECORDING_ROW_CLASS);
            }
        }
        if node.look == Look::Verdict {
            set_verdict_role_class(&self.core.widget, node);
        }
    }

    fn move_to(&mut self, index: usize) {
        self.core.move_to(index);
    }

    fn remove(&mut self) {
        self.core.remove();
    }
    fn announce(&mut self, text: &str, live: tessera_ui::toolkit::component::Live) {
        announce(&self.core.widget, text, live);
    }
}

/// The class of the card whose windows the page shows.
const CURRENT_CLASS: &str = "tessera-area-current";

/// The class a failure toast carries beside the toast class.
const FAILURE_TOAST_CLASS: &str = "error";

impl Peer for GtkCard {
    fn update(&mut self, node: &ResolvedNode) {
        self.core.update(node);
        let shown = matches!(node.state, NodeState::Checked(true));
        if shown {
            self.core.widget.add_css_class(CURRENT_CLASS);
        } else {
            self.core.widget.remove_css_class(CURRENT_CLASS);
        }
        if self.core.widget.accessible_role() == gtk4::AccessibleRole::ToggleButton {
            self.core
                .widget
                .update_state(&[gtk4::accessible::State::Pressed(if shown {
                    gtk4::AccessibleTristate::True
                } else {
                    gtk4::AccessibleTristate::False
                })]);
        }
    }

    fn move_to(&mut self, index: usize) {
        self.core.move_to(index);
    }

    fn remove(&mut self) {
        self.core.remove();
    }
    fn announce(&mut self, text: &str, live: tessera_ui::toolkit::component::Live) {
        announce(&self.core.widget, text, live);
    }
}

impl Peer for GtkToast {
    fn update(&mut self, node: &ResolvedNode) {
        self.core.update(node);
        if node.level == Level::Failure {
            self.core.widget.add_css_class(FAILURE_TOAST_CLASS);
        } else {
            self.core.widget.remove_css_class(FAILURE_TOAST_CLASS);
        }
    }

    fn move_to(&mut self, index: usize) {
        self.core.move_to(index);
    }

    fn remove(&mut self) {
        self.core.remove();
    }
    fn announce(&mut self, text: &str, live: tessera_ui::toolkit::component::Live) {
        announce(&self.core.widget, text, live);
    }
}

impl Peer for GtkDiagram {
    fn update(&mut self, node: &ResolvedNode) {
        self.core.update(node);
        if let Some(current) = &self.symbol_node {
            current.replace(node.clone());
        }
        let (width, height) = (self.size)(&node.drawn);
        // A miniature fills the width of its card, so two cards share a line of a narrow window;
        // the drawn width is only the width a diagram asks for.
        self.area
            .set_content_width(if self.area.hexpands() { 0 } else { width });
        self.area.set_content_height(height);
        if let Some(picture) = &self.picture {
            picture.update(node);
        }
        self.area.queue_draw();
    }

    fn move_to(&mut self, index: usize) {
        self.core.move_to(index);
    }

    fn remove(&mut self) {
        self.core.remove();
    }
    fn announce(&mut self, text: &str, live: tessera_ui::toolkit::component::Live) {
        announce(&self.core.widget, text, live);
    }
}

impl WindowPeer for GtkWindow {
    fn present(&mut self) {
        self.window.present();
    }

    fn close(&mut self) {
        self.window.close();
    }
}

impl ListPeer for GtkList {
    fn scroll_to(&mut self, row: &NodeId) {
        if let Some(own) = &self.core.own {
            own.reveal(row);
        }
    }
}

impl CardPeer for GtkCard {}

impl BoardPeer for GtkBoard {}

impl DiagramPeer for GtkDiagram {}

impl DialogPeer for GtkDialog {
    fn present(&mut self) {
        if let Some(surface) = &self.surface {
            surface.present();
        }
    }

    fn close(&mut self) {
        if let Some(surface) = &self.surface {
            surface.close();
        }
    }

    fn is_open(&self) -> bool {
        self.surface.as_ref().is_some_and(Surface::is_open)
    }
}

impl ToastPeer for GtkToast {
    fn dismiss(&mut self) {
        self.core.widget.set_visible(false);
    }
}

impl SearchPeer for GtkSearch {
    fn focus(&mut self) {
        self.field.grab_focus();
    }
}

/// Whether the model of `dropdown` already lists `texts`, in this order.
fn lists(dropdown: &gtk4::DropDown, texts: &[&str]) -> bool {
    let Some(model) = dropdown.model() else {
        return texts.is_empty();
    };
    usize::try_from(model.n_items()).is_ok_and(|count| count == texts.len())
        && texts.iter().enumerate().all(|(at, text)| {
            u32::try_from(at)
                .ok()
                .and_then(|at| model.item(at))
                .and_downcast::<gtk4::StringObject>()
                .is_some_and(|item| item.string() == *text)
        })
}

/// Puts the value, the range and the step of a number node on the knob and the box.
///
/// The knob travels `low..=high`. The box takes any value from `low` up, so a number typed
/// past `high` reaches the tree, which refuses it with the reason of the control; GTK would
/// otherwise clamp it silently. A value the configuration holds past `high` shows as it is in
/// the box, and the knob rests at the end. The box shows the text the reader typed while the
/// tree holds it as the draft of the row; the knob stays at the confirmed value.
fn show_number(knob: Option<&gtk4::Adjustment>, box_: &gtk4::SpinButton, number: &NumberState) {
    let step = f64::from(number.step);
    // The box holds a stored value that lies outside the track of the knob.
    box_.adjustment().configure(
        f64::from(number.value),
        f64::from(number.box_low()),
        f64::from(NumberState::BOX_HIGH),
        step,
        step,
        0.0,
    );
    if let Some(knob) = knob {
        knob.configure(
            f64::from(number.value),
            f64::from(number.low),
            f64::from(number.high),
            step,
            step,
            0.0,
        );
    }
    // The box shows the draft the reader typed, or the value the tree confirmed.
    let text = number
        .draft
        .clone()
        .unwrap_or_else(|| number.value.to_string());
    if box_.text() != text {
        box_.set_text(&text);
    }
}

/// The spacing between a title and its control, in a row: the gap the core's rows declare.
fn row_gap() -> i32 {
    LayoutSpec::of(NodeKind::ListRow)
        .gap
        .map_or(0, |gap| px(GnomeHig.spacing(gap)))
}

mod flow_widget;

/// Orients `line` when it still has its box layout; a box laid out by `InlineFlow` has no
/// orientation to set (GTK asserts on it), its layout follows the classes instead.
fn box_orientation(line: &gtk4::Box, orientation: gtk4::Orientation) -> bool {
    let boxed = line
        .layout_manager()
        .is_some_and(|manager| manager.is::<gtk4::BoxLayout>());
    if boxed {
        line.set_orientation(orientation);
    }
    boxed
}

#[cfg(test)]
mod tests;
