// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut recorder of a look, driven by real key events.

use super::super::{KeyboardInput, allow_shortcut_inhibition, find_typed, settle};
use super::*;

/// The shortcut recorder of a look, realized once from the core's reference tree in its own
/// window, recording: each press is a real key event of the session, which reaches the recorder
/// through its key controller.
pub struct LiveRecorder {
    look: Rc<dyn GtkLook>,
    app: gtk4::Application,
    shown: Option<ShownRecorder>,
}

/// The realized window that holds the recorder, the realizer that keeps its peers, and the
/// edits the recorder sent.
struct ShownRecorder {
    _realizer: Box<dyn tessera_ui_gtk_toolkit::preferences::TreeRealizer>,
    window: gtk4::Window,
    button: gtk4::Button,
    edits: Rc<std::cell::RefCell<Vec<tessera_ui::preferences::edit::Edit>>>,
}

impl LiveRecorder {
    #[must_use]
    pub fn new(look: Rc<dyn GtkLook>, app: &gtk4::Application) -> Self {
        Self {
            look,
            app: app.clone(),
            shown: None,
        }
    }

    /// Realizes the first reference tree that holds a recorder (the shortcuts the core
    /// declares) and shows its window, as the Preferences window shows the recorder.
    fn show(&self) -> ShownRecorder {
        use tessera_ui::toolkit::component::NodeKind;
        use tessera_ui::toolkit::event::UiEvent;
        use tessera_ui::toolkit::realize::Placement;

        let edits: Rc<std::cell::RefCell<Vec<tessera_ui::preferences::edit::Edit>>> = Rc::default();
        let sink = {
            let edits = Rc::clone(&edits);
            Rc::new(move |event| {
                if let UiEvent::Control { input, .. } = event {
                    edits.borrow_mut().push(input);
                }
            })
        };
        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut realizer = self.look.realizer(&self.app, Rc::clone(&localizer), sink);
        let tree = tessera_ui::toolkit::reference::reference_trees()
            .into_iter()
            .find(|tree| {
                tree.nodes()
                    .any(|node| node.kind == NodeKind::ShortcutRecorder)
            })
            .expect("a reference tree holds a shortcut recorder");
        realizer
            .realize(
                &tree,
                &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the reference tree realizes");
        let node = tree
            .nodes()
            .find(|node| node.kind == NodeKind::ShortcutRecorder)
            .expect("checked above");
        let button = realizer
            .control(&node.id)
            .or_else(|| realizer.native(&node.id))
            .and_then(|widget| find_typed::<gtk4::Button>(&widget).or(widget.downcast().ok()))
            .expect("the recorder is a button");
        let window = realizer
            .native(&tree.root().id)
            .and_then(|root| root.downcast::<gtk4::Window>().ok())
            .expect("the reference tree is a window");
        window.present();
        settle_layout();
        ShownRecorder {
            _realizer: realizer,
            window,
            button,
            edits,
        }
    }

    /// Closes the window of the recorder; the next press realizes a new one.
    fn hide(&mut self) {
        if let Some(shown) = self.shown.take() {
            shown.window.destroy();
            settle();
        }
    }
}

impl Drop for LiveRecorder {
    fn drop(&mut self) {
        self.hide();
    }
}

impl tessera_ui_test_support::conformance::NativeRecorder for LiveRecorder {
    fn record(
        &mut self,
        key: tessera_ui::preferences::chord::ChordKey,
        mods: tessera_ui::preferences::chord::ChordMods,
    ) -> tessera_ui_test_support::conformance::RecorderOutcome {
        use tessera_ui::preferences::edit::Edit;
        use tessera_ui_test_support::conformance::RecorderOutcome;

        if self.shown.is_none() {
            self.shown = Some(self.show());
        }
        let shown = self.shown.as_ref().expect("shown above");
        let button = shown.button.clone();
        // The recorder records inside its window: it announces the recording and asks its
        // toplevel to leave the keys to it.
        button.emit_clicked();
        settle();
        // GNOME asks the reader before a window may take the system shortcuts.
        allow_shortcut_inhibition(&shown.window);
        shown.edits.borrow_mut().clear();

        // The press is a real key event of the session (XTest on X11, Mutter's remote keyboard
        // on GNOME), so the recorder reads it as it reads a person's.
        let name = key.name().expect("a recorded press names its key");
        let held: Vec<&str> = [
            (mods.control, "ctrl"),
            (mods.alt, "alt"),
            (mods.shift, "shift"),
            (mods.super_key, "super"),
        ]
        .into_iter()
        .filter_map(|(held, modifier)| held.then_some(modifier))
        .collect();
        KeyboardInput::new(&shown.window).press_held(&held, &name);
        settle();

        let recording = button.has_css_class(tessera_ui_gtk_toolkit::peers::RECORDING_CLASS);
        let edits = shown.edits.borrow().clone();
        if recording {
            // A recorder still listening takes the next press too: the next one starts afresh.
            self.hide();
            return RecorderOutcome::StillRecording;
        }
        match edits.as_slice() {
            [Edit::Text(text)] => RecorderOutcome::Recorded(text.clone()),
            [Edit::Toggle(false)] => RecorderOutcome::Left,
            [] => RecorderOutcome::Cancelled,
            other => panic!("the recorder stopped after sending {other:?}"),
        }
    }
}
