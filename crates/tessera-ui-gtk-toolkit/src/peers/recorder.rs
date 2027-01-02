// SPDX-License-Identifier: GPL-3.0-or-later
//! The peer of a shortcut recorder: the one control whose state the tree cannot hold. The keys
//! of a recording stay here until they are a chord, and the chord leaves as one
//! [`Edit::Text`]; the core decides what it means. The tree gives the name (the accessible
//! name), the prompt (the node text) and the combination the session holds
//! ([`NodeState::Text`]); the peer shows the combination, or the prompt while it records.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gdk::Key;
use gtk4::glib;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::chord::{ChordKey, ChordMods, NamedKey, accelerator_of};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::component::NodeState;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::peers::{Peer, ShortcutRecorderPeer};
use tessera_ui::toolkit::recorder::{
    CaptureTransition, KeyCaptureTranslator, RawKeyStroke, ShortcutCaptureMachine,
};

use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Spacing;

use super::{Core, RECORDING_CLASS, px};
use tessera_ui_tables::gtk::GnomeHig;

mod keys;
use keys::*;
pub(crate) use keys::{mods_of, press_of};

/// Whether the system granted the request to leave every key to the window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Inhibit {
    Granted,
    /// Mutter answers the first request with a permission dialog that takes the focus off the
    /// window; that loss is not the reader leaving the recording.
    Pending,
}

/// What the recorder is doing with the keys. Whether the inhibition is pending only exists while
/// recording, so an idle recorder cannot keep a stale pending flag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Listening {
    Idle,
    Recording { inhibit: Inhibit },
}

impl Listening {
    const fn is_recording(self) -> bool {
        matches!(self, Self::Recording { .. })
    }

    /// Starts recording; `false` when it already records, so no second inhibition is asked.
    fn start(&mut self) -> bool {
        if self.is_recording() {
            return false;
        }
        *self = Self::Recording {
            inhibit: Inhibit::Granted,
        };
        true
    }

    /// Records the answer of the inhibit request made on start.
    // shortcut: pending ends on the next focus gain or stop, not on the grant; a window switch
    // right after a granted request is kept once.
    fn requested(&mut self, granted: bool) {
        if let Self::Recording { inhibit } = self {
            *inhibit = if granted {
                Inhibit::Granted
            } else {
                Inhibit::Pending
            };
        }
    }

    /// The button got the focus: the pending request is over.
    fn focus_gained(&mut self) {
        if let Self::Recording { inhibit } = self {
            *inhibit = Inhibit::Granted;
        }
    }

    /// Whether losing the focus ends the recording.
    fn focus_loss_ends(self) -> bool {
        self != Self::Recording {
            inhibit: Inhibit::Pending,
        }
    }

    /// Stops recording; `true` when it was recording.
    fn stop(&mut self) -> bool {
        std::mem::replace(self, Self::Idle).is_recording()
    }
}

/// What the keys of the recorder know: the combination the tree holds and whether the recorder
/// listens. The button is held weakly: its own signal
/// handlers own this.
pub(super) struct Recording {
    button: glib::WeakRef<gtk4::Button>,
    localizer: Rc<Localizer>,
    send: Rc<dyn Fn(Edit)>,
    /// The combination the tree holds, in GTK syntax; empty when the shortcut is off.
    accelerator: RefCell<String>,
    /// What the button asks for while it listens.
    prompt: RefCell<String>,
    off_text: RefCell<String>,
    /// What a reader hears after the name of the button, as the core words it.
    description: RefCell<Option<String>>,
    action: Cell<bool>,
    listening: Cell<Listening>,
    machine: RefCell<ShortcutCaptureMachine>,
    /// The last press or release that reached the button: the system shortcut inhibition names
    /// it as the reason of its request (X11 takes the time of the grab from it).
    last_input: RefCell<Option<gtk4::gdk::Event>>,
}

impl Recording {
    fn with_listening<R>(&self, change: impl FnOnce(&mut Listening) -> R) -> R {
        let mut listening = self.listening.get();
        let out = change(&mut listening);
        self.listening.set(listening);
        out
    }

    /// The readable combination or the idle caption supplied by the page.
    fn combination_text(&self) -> String {
        let accelerator = self.accelerator.borrow();
        if accelerator.is_empty() {
            return self.off_text.borrow().clone();
        }
        tessera_ui::combination_label(&accelerator, &self.localizer)
            .unwrap_or_else(|| accelerator.clone())
    }

    /// Refresh both captions when the page or locale changes.
    fn take(&self, node: &ResolvedNode) {
        if let NodeState::Text(accelerator) = &node.state {
            self.accelerator.replace(accelerator.clone());
        }
        self.prompt
            .replace(node.shortcut_prompt.clone().unwrap_or_default());
        self.action.set(node.shortcut_action);
        let idle = ShortcutCaptureMachine::idle_caption(
            node.shortcut_action,
            node.text.as_ref(),
            node.off_text.as_ref(),
        );
        self.off_text.replace(idle.cloned().unwrap_or_default());
        // GTK passes no value of a button: the core puts the keys in the description.
        self.description
            .replace(node.reader_text(false).description);
    }

    /// Shows what the button says now: the prompt (or the refusal) while it listens, else the
    /// combination, and gives a reader the description of the core.
    fn show(&self) {
        let Some(button) = self.button.upgrade() else {
            return;
        };
        let combination = self.combination_text();
        let mut changed = false;
        if self.listening.get().is_recording() {
            button.remove_css_class("flat");
            let prompt = self.prompt.borrow().clone();
            if button.label().as_deref() != Some(prompt.as_str()) {
                button.set_label(&prompt);
                changed = true;
            }
        } else if self.action.get() {
            button.remove_css_class("flat");
            let caption = self.off_text.borrow();
            if button.label().as_deref() != Some(caption.as_str()) {
                button.set_label(&caption);
                changed = true;
            }
        } else {
            button.add_css_class("flat");
            let accelerator = self.accelerator.borrow();
            let keys = ShortcutCaptureMachine::shows_keys(
                self.listening.get().is_recording(),
                self.action.get(),
                !accelerator.is_empty(),
            )
            .then(|| tessera_ui::combination_keys(&accelerator, &self.localizer))
            .flatten()
            .filter(|keys| !keys.is_empty());
            if let Some(keys) = keys {
                if !same_keycaps(&button, &keys) {
                    button.set_child(Some(&keycap_row(&keys)));
                    changed = true;
                }
            } else if button.label().as_deref() != Some(combination.as_str()) {
                button.set_label(&combination);
                changed = true;
            }
        }
        if changed {
            // The caption is the text of the button, not what names it: the name is the node's.
            button.reset_relation(gtk4::AccessibleRelation::LabelledBy);
        }
        match self.description.borrow().as_deref() {
            Some(text) => button.update_property(&[gtk4::accessible::Property::Description(text)]),
            None => button.reset_property(gtk4::AccessibleProperty::Description),
        }
    }

    fn start(&self) {
        let Some(button) = self.listen() else {
            return;
        };
        crate::platform::announce(
            &button,
            &self.localizer.text("ui-shortcuts-recording-started"),
        );
        // The page learns it, so its Escape is answered from the recording.
        (self.send)(Edit::Toggle(true));
    }

    /// Starts listening and tells no one: the button, when it was not listening yet. The tree
    /// starts a recording this way ("Change" on the row), and the core already knows it.
    fn listen(&self) -> Option<gtk4::Button> {
        let button = self.button.upgrade()?;
        if !self.with_listening(Listening::start) {
            return None;
        }
        self.machine.borrow_mut().begin();
        button.add_css_class(RECORDING_CLASS);
        button.grab_focus();
        self.inhibit_shortcuts(&button);
        self.show();
        Some(button)
    }

    /// Asks the system to leave every key to the window while it records: the global shortcuts
    /// (Tessera's own, the window manager's) are grabbed on the root window and would take the
    /// keys first, so a combination one of them holds could neither be recorded nor refused
    /// with the name of its owner.
    fn inhibit_shortcuts(&self, button: &gtk4::Button) {
        if let Some(toplevel) = toplevel_of(button) {
            toplevel.inhibit_system_shortcuts(self.last_input.borrow().as_ref());
            let granted = toplevel.is_shortcuts_inhibited();
            self.with_listening(|listening| listening.requested(granted));
        }
    }

    /// Stops listening and tells the core: the page no longer answers Escape with this recorder.
    /// The combination of the tree comes back.
    fn stop(&self) {
        if self.end() {
            (self.send)(Edit::Toggle(false));
        }
    }

    /// Stops listening and sends nothing: the recording ended with a combination the core
    /// reads, with Escape the core answers, or with the peer itself (a node the core disabled
    /// or removed). `false` when it was not recording.
    fn end(&self) -> bool {
        if !self.with_listening(Listening::stop) {
            return false;
        }
        self.machine.borrow_mut().reset();
        if let Some(button) = self.button.upgrade() {
            button.remove_css_class(RECORDING_CLASS);
            if let Some(toplevel) = toplevel_of(&button) {
                toplevel.restore_system_shortcuts();
            }
        }
        self.show();
        true
    }

    /// What the press of `keyval` means while the recorder listens, driven by
    /// [`ShortcutCaptureMachine`] over [`GtkKeyTranslator`].
    fn key_pressed(
        &self,
        keyval: Key,
        keycode: u32,
        state: gtk4::gdk::ModifierType,
    ) -> glib::Propagation {
        if !self.listening.get().is_recording() {
            return glib::Propagation::Proceed;
        }
        let event = GtkKeyEvent {
            keyval,
            keycode,
            state,
        };
        let transition = self
            .machine
            .borrow_mut()
            .handle_native(&GtkKeyTranslator, &event);
        match transition {
            CaptureTransition::Committed(text) => {
                self.end();
                (self.send)(Edit::Text(text));
                glib::Propagation::Stop
            }
            CaptureTransition::Cleared => {
                self.end();
                (self.send)(Edit::Text(String::new()));
                glib::Propagation::Stop
            }
            CaptureTransition::RejectedNeedsModifier => {
                if let Some(stroke) = GtkKeyTranslator.translate(&event)
                    && let Some(text) = accelerator_of(stroke.mods, stroke.key)
                {
                    (self.send)(Edit::Text(text));
                }
                glib::Propagation::Stop
            }
            CaptureTransition::Cancelled => {
                self.end();
                glib::Propagation::Proceed
            }
            CaptureTransition::Left => {
                self.stop();
                glib::Propagation::Proceed
            }
            CaptureTransition::PreviewModifiers(_) | CaptureTransition::Ignored => {
                glib::Propagation::Proceed
            }
        }
    }
}

/// The control that records a key chord.
pub struct GtkRecorder {
    core: Core,
    recording: Rc<Recording>,
}

impl GtkRecorder {
    /// A button that records the keys pressed on it once the reader starts it (a click, Space or
    /// Enter), and sends each chord through `send`. The caller puts it in the tree
    /// ([`Self::new`] takes the core made around it).
    pub(super) fn button(
        localizer: Rc<Localizer>,
        send: Rc<dyn Fn(Edit)>,
    ) -> (gtk4::Button, Rc<Recording>) {
        let button = gtk4::Button::new();
        button.set_hexpand(false);
        button.set_valign(gtk4::Align::Center);
        let recording = Rc::new(Recording {
            button: button.downgrade(),
            localizer,
            send,
            accelerator: RefCell::default(),
            prompt: RefCell::default(),
            off_text: RefCell::default(),
            description: RefCell::default(),
            action: Cell::new(false),
            listening: Cell::new(Listening::Idle),
            machine: RefCell::new(ShortcutCaptureMachine::new()),
            last_input: RefCell::default(),
        });
        button.connect_clicked({
            let recording = Rc::clone(&recording);
            move |_| recording.start()
        });
        // Moving the focus away, to another control or another window, is leaving the recording.
        button.connect_has_focus_notify({
            let recording = Rc::clone(&recording);
            move |button| {
                if button.has_focus() {
                    recording.with_listening(Listening::focus_gained);
                } else if recording.listening.get().focus_loss_ends() {
                    recording.stop();
                }
            }
        });
        let input = gtk4::EventControllerLegacy::new();
        input.set_propagation_phase(gtk4::PropagationPhase::Capture);
        input.connect_event({
            let recording = Rc::clone(&recording);
            move |_, event| {
                use gtk4::gdk::EventType::{ButtonPress, ButtonRelease, KeyPress, KeyRelease};
                if matches!(
                    event.event_type(),
                    ButtonPress | ButtonRelease | KeyPress | KeyRelease
                ) {
                    recording.last_input.replace(Some(event.clone()));
                }
                glib::Propagation::Proceed
            }
        });
        button.add_controller(input);
        let keys = gtk4::EventControllerKey::new();
        // Before the button's own bindings, so Space and Enter can be refused as bare keys.
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let recording = Rc::clone(&recording);
            move |_, keyval, keycode, state| recording.key_pressed(keyval, keycode, state)
        });
        button.add_controller(keys);
        (button, recording)
    }

    pub(super) const fn new(core: Core, recording: Rc<Recording>) -> Self {
        Self { core, recording }
    }
}

impl Peer for GtkRecorder {
    fn update(&mut self, node: &ResolvedNode) {
        self.core.update(node);
        if let Some(button) = self.recording.button.upgrade() {
            button.set_sensitive(node.enabled);
        }
        self.recording.take(node);
        // The tree says whether the recorder listens: "Change" and Cancel on the row, Escape and
        // a confirmed combination all end up here.
        if node.enabled && node.recording {
            self.recording.listen();
        } else {
            self.recording.end();
        }
        self.recording.show();
    }

    fn move_to(&mut self, index: usize) {
        self.core.move_to(index);
    }

    fn remove(&mut self) {
        self.recording.end();
        self.core.remove();
    }

    fn announce(&mut self, text: &str, live: tessera_ui::toolkit::component::Live) {
        super::announce(&self.core.widget, text, live);
    }
}

impl ShortcutRecorderPeer for GtkRecorder {
    fn cancel(&mut self) {
        self.recording.end();
    }
}

#[cfg(test)]
mod tests;
