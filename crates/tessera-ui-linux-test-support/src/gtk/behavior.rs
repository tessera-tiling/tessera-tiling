// SPDX-License-Identifier: GPL-3.0-or-later
//! The adapters both GTK providers bind the shared behavior suites of `tessera-ui-test-support`
//! with: the live Preferences window, HUD and shortcut recorder of a look, read back from their
//! native widgets. Each provider's `provider_core_values` test names only its look.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::PreferencesModel;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_tables::gtk::DARK_CLASS;
use tessera_ui_test_support::conformance::{
    RealizedAccent, RealizedCycleRow, ReasonRow, ShownReason,
};

mod notice_press;
pub use notice_press::assert_notice_press;

use super::{OpenPreferences, descendants, pump_frames, settle_layout, wait_until_within};

/// What `widget` paints, as the bytes of its texture (B, G, R, A per pixel, premultiplied).
/// Waits for the first drawn frame, which "mapped" does not promise.
pub fn painted_pixels(widget: &gtk4::Widget) -> Vec<u8> {
    use gtk4::gdk::prelude::PaintableExt;
    let (width, height) = (widget.width(), widget.height());
    let paintable = gtk4::WidgetPaintable::new(Some(widget));
    let mut node = None;
    wait_until_within(std::time::Duration::from_secs(5), || {
        let snapshot = gtk4::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
        node = snapshot.to_node();
        node.is_some()
    });
    let Some(node) = node else {
        return Vec::new();
    };
    let Some(renderer) = widget.native().and_then(|native| native.renderer()) else {
        return Vec::new();
    };
    let texture = renderer.render_texture(node, None);
    let stride = usize::try_from(texture.width()).expect("positive width") * 4;
    let mut bytes = vec![0; stride * usize::try_from(texture.height()).expect("positive height")];
    texture.download(&mut bytes, stride);
    bytes
}

/// Whether `widget` paints an opaque pixel of exactly `rgb`.
pub fn paints(widget: &gtk4::Widget, rgb: [u8; 3]) -> bool {
    painted_pixels(widget)
        .as_chunks::<4>()
        .0
        .iter()
        .any(|&[blue, green, red, alpha]| alpha == 255 && [red, green, blue] == rgb)
}

/// The Preferences window of a look, opened on the page of the layout previews, as the accent
/// suite reads it: the colour each realized preview paints.
pub struct AccentWindow {
    look: Rc<dyn GtkLook>,
    open: Option<OpenPreferences>,
}

impl AccentWindow {
    #[must_use]
    pub fn new(look: Rc<dyn GtkLook>) -> Self {
        Self { look, open: None }
    }

    /// The previews on screen: the drawing areas the factory makes for a preview node.
    fn previews(&self) -> Vec<gtk4::Widget> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        descendants(open.page(SectionId::Layouts).upcast_ref())
            .into_iter()
            .filter(|widget| {
                widget.is::<gtk4::DrawingArea>()
                    && widget.has_css_class("tessera-preview")
                    && widget.is_drawable()
            })
            .collect()
    }
}

impl RealizedAccent for AccentWindow {
    fn open(&mut self) {
        self.open = Some(
            OpenPreferences::builder(Rc::clone(&self.look))
                .id("accent")
                .model(|model| model.active_tab = SectionId::Layouts)
                .open(),
        );
        settle_layout();
        assert!(
            !self.previews().is_empty(),
            "the Layouts page shows layout previews"
        );
    }

    fn settle(&mut self) {
        settle_layout();
        if let Some(open) = &self.open {
            pump_frames(&open.window, 3);
        }
    }

    fn dark(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.window.has_css_class(DARK_CLASS))
    }

    /// The accent in force, when the first checked switch, or the fill of the first slider above
    /// the bottom of its range, on screen paints it; the other parts are left to the system
    /// accent and not read back.
    fn part_accent(&self, part: tessera_ui::accent::AccentPart) -> Option<[u8; 3]> {
        let open = self.open.as_ref()?;
        let accent = tessera_ui::accent::accent_in_force(self.dark())?;
        let shown = descendants(open.window.upcast_ref());
        let painted = match part {
            tessera_ui::accent::AccentPart::Switch => shown.into_iter().find(|widget| {
                widget.is_drawable()
                    && widget
                        .downcast_ref::<gtk4::Switch>()
                        .is_some_and(gtk4::Switch::is_active)
            })?,
            tessera_ui::accent::AccentPart::Number => {
                let slider = shown.into_iter().find(|widget| {
                    widget.is_drawable()
                        && widget
                            .downcast_ref::<gtk4::Scale>()
                            .is_some_and(|scale| scale.value() > scale.adjustment().lower())
                })?;
                descendants(&slider)
                    .into_iter()
                    .find(|widget| widget.css_name() == "highlight" && widget.width() > 0)?
            }
            _ => return None,
        };
        paints(&painted, accent).then_some(accent)
    }

    fn preview_paints(&self, rgb: [u8; 3]) -> bool {
        self.previews().iter().any(|preview| paints(preview, rgb))
    }

    fn close(&mut self) {
        self.open = None;
    }
}

/// Runs `scenario` on the GTK main thread with a display, or says the test did not run.
pub fn live(test: &'static str, scenario: impl FnOnce() + Send + std::panic::UnwindSafe + 'static) {
    super::synced(move || {
        if gtk4::init().is_err() {
            tessera_ui_test_support::test_support::test_env::skip(
                test,
                "GTK display is unavailable",
            );
            return;
        }
        let _exclusive = super::exclusive();
        scenario();
    });
}

/// What a look shows of `row`, whose nodes `native` finds: the text of the line while the page
/// draws one, and the description a screen reader hears. GTK reads a `DescribedBy` relation in
/// place of the `Description` property, so a relation is read first.
pub fn shown_reason(
    row: &ReasonRow,
    native: impl Fn(&tessera_ui::toolkit::id::NodeId) -> Option<gtk4::Widget>,
) -> ShownReason {
    use super::{accessible_property_text, accessible_relation_targets};
    let line = native(&row.line).filter(|widget| {
        widget.root().is_some()
            && std::iter::successors(Some(widget.clone()), gtk4::Widget::parent)
                // The note, its column and the holder of the texts: what a row hides with a note.
                .take(3)
                .all(|holder| holder.get_visible())
    });
    let text = |widget: &gtk4::Widget| {
        super::conformance::text_of(widget, tessera_ui::toolkit::component::NodeKind::Note)
    };
    let control = native(&row.control).expect("the control stays");
    // A stepper is read as the box of its buttons: the field in it is hidden.
    let control = control
        .parent()
        .filter(|parent| parent.has_css_class("tessera-stepper"))
        .unwrap_or(control);
    let window = control
        .root()
        .and_downcast::<gtk4::Window>()
        .expect("the control is in a window");
    let shown = super::audit::widgets_by_address(&window);
    let description =
        match accessible_relation_targets(&control, gtk4::AccessibleRelation::DescribedBy) {
            Some(targets) => targets
                .iter()
                .map(|target| {
                    shown.get(target).map_or_else(
                        || "a widget the window does not hold".to_owned(),
                        super::audit::text_of_target,
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
            None => accessible_property_text(&control, gtk4::AccessibleProperty::Description)
                .unwrap_or_default(),
        };
    // A libadwaita row draws its note as its own subtitle.
    let subtitle = || {
        control
            .find_property("subtitle")
            .map(|_| control.property::<String>("subtitle"))
            .filter(|subtitle| !subtitle.is_empty())
    };
    ShownReason {
        line: line.as_ref().map(text).or_else(subtitle),
        description,
    }
}

/// Two platform accents the accent suite switches between: legible in both schemes and far
/// from the brand teal and from each other.
pub const FIRST_ACCENT: [u8; 3] = [0x1c, 0x71, 0xd8];
pub const SECOND_ACCENT: [u8; 3] = [0xc6, 0x46, 0x00];

/// The live HUD both GTK providers show, as the HUD suite reads it back: the texts its card's
/// labels draw and the accessible label of the card, the line a screen reader hears.
pub struct LiveHud {
    pub hud: tessera_ui_gtk_toolkit::GtkHud,
}

impl LiveHud {
    /// A HUD of `app` in English with the core's card and timeout, placed in a work area of the
    /// screen so a notice is shown.
    #[must_use]
    pub fn new(app: &gtk4::Application) -> Self {
        use tessera_ui::HudSurface;
        let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
            app,
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            tessera_ui::hud::HUD_TIMEOUT,
            &tessera_i18n::Localizer::with_locale("en"),
        );
        hud.place_within(
            tessera_core::geometry::Rect::new(0, 0, 1280, 800).expect("a screen has room"),
        );
        Self { hud }
    }

    fn card(&self) -> Option<gtk4::Widget> {
        self.hud.window().child()
    }
}

impl tessera_ui_test_support::conformance::RealizedHud for LiveHud {
    fn show(&mut self, tree: &tessera_ui::toolkit::component::Tree) {
        use tessera_ui::HudSurface;
        self.hud.show(tree);
        settle_layout();
    }

    fn drawn_texts(&self) -> Vec<String> {
        let Some(card) = self.card() else {
            return Vec::new();
        };
        descendants(&card)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
            .filter(|label| super::is_shown(label.upcast_ref()) && !label.label().is_empty())
            .map(|label| label.label().to_string())
            .collect()
    }

    fn accessible_text(&self) -> String {
        self.card()
            .and_then(|card| {
                super::accessible_property_text(&card, gtk4::AccessibleProperty::Label)
            })
            .unwrap_or_default()
    }
}

/// Plays the core timeline on the HUD window of `hud` and reads the opacity back from the
/// native window. GTK fades a window only on a compositing display. On a non-compositing
/// display the test reports `UNRUN` and exits with code 3.
pub fn assert_hud_window_plays_timeline(test: &str, hud: &LiveHud) {
    use tessera_ui::HudSurface;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui_test_support::test_support::test_env;
    if !WidgetExt::display(hud.hud.window()).is_composited() {
        test_env::unrun(
            test,
            "compositor",
            "GTK fades a window only on a compositing display (x11-xfwm4-compositor)",
        );
        return;
    }
    // The layer shows a card an announcement filled: announce one first. The announcement plays
    // on the real clock; a hold longer than any settle keeps it from hiding the window before the
    // timeline below takes over.
    // Puts the real hold back even when the settle panics, so no later test inherits the long one.
    struct RestoreHold<'a, S: HudSurface>(&'a S);
    impl<S: HudSurface> Drop for RestoreHold<'_, S> {
        fn drop(&mut self) {
            self.0.set_timeout(tessera_ui::hud::HUD_TIMEOUT);
        }
    }
    hud.hud.set_timeout(std::time::Duration::from_secs(3600));
    let hold = RestoreHold(&hud.hud);
    hud.hud
        .show(&Hud::tree(&HudNotice::from("Tall".to_owned())));
    settle_layout();
    drop(hold);
    tessera_ui_test_support::conformance::assert_hud_plays_timeline(
        hud.hud.driver(),
        tessera_ui::hud::HUD_CARD,
        tessera_ui::hud::HUD_TIMEOUT,
        tessera_ui_gtk_toolkit::hud::RcHudWindow::shown_opacity,
    );
}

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
            .and_then(|widget| {
                super::find_typed::<gtk4::Button>(&widget).or(widget.downcast().ok())
            })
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
            super::settle();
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
        super::settle();
        // GNOME asks the reader before a window may take the system shortcuts.
        super::allow_shortcut_inhibition(&shown.window);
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
        super::KeyboardInput::new(&shown.window).press_held(&held, &name);
        super::settle();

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

/// The Preferences window of a look under its own production controller, as the keyboard suite
/// drives it: real X key events (`xdotool`) to the window that holds the keyboard focus, and
/// the sidebar rows read back as GTK's accessible objects (the widget: its type, its label,
/// whether it accepts input).
pub struct KeyboardWindow {
    native: tessera_ui_gtk_toolkit::preferences::NativeWindow,
}

impl KeyboardWindow {
    #[must_use]
    pub fn new(app: &gtk4::Application, look: Rc<dyn GtkLook>) -> Self {
        let model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        let services = tessera_ui_gtk_toolkit::preferences::PreferencesServices::new(
            Rc::new(move || model.clone()),
            Rc::new(|_| Ok(())),
        );
        Self {
            native: tessera_ui_gtk_toolkit::preferences::NativeWindow::new(app, look, &services),
        }
    }

    /// The question over the Preferences window, when the look shows it as a window of its own:
    /// a modal transient that takes the keys while it is on screen. Whether the window manager
    /// marked it active is its own business: the question holds the keys either way, so the
    /// window's own focus is not the keyboard focus while it is up.
    fn question_over(&self) -> Option<gtk4::Window> {
        let main = self.native.window()?;
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .find(|window| {
                window.is_visible() && window.transient_for().as_ref() == Some(main.upcast_ref())
            })
    }
}

impl tessera_ui_test_support::conformance::NativeKeyboard for KeyboardWindow {
    type Role = Option<&'static str>;

    fn open(&mut self) {
        self.native.open(None);
        settle_layout();
        if let Some(window) = self.native.window() {
            pump_frames(&window, 2);
        }
    }

    fn visible(&self) -> bool {
        self.native.visible()
    }

    fn focused(&self) -> Option<tessera_ui::toolkit::id::NodeId> {
        // While the question is on screen it holds the keys: the window's own focus is not the
        // keyboard focus, as on the sheet of the macOS adapter and the prompt of the Qt one.
        if self.question_over().is_some() {
            return None;
        }
        self.native.focused()
    }

    fn question_open(&self) -> bool {
        self.native.question_open()
    }

    fn ask(
        &mut self,
        request: tessera_ui::preferences::pages::dialogs::DialogRequest,
        focus_return: Option<tessera_ui::toolkit::id::NodeId>,
    ) {
        self.native.post(
            tessera_ui::preferences::window_controller::WindowInput::Ask {
                request,
                focus_return,
            },
        );
        settle_layout();
        super::wait_until(|| self.question_over().is_some() || self.native.focused().is_none());
    }

    fn press(&mut self, key: tessera_ui::preferences::chord::NamedKey) {
        let name = tessera_ui::preferences::chord::ChordKey::Named(key)
            .name()
            .expect("a named key has a name");
        let target = self
            .question_over()
            .or_else(|| self.native.window().map(gtk4::prelude::Cast::upcast));
        let Some(target) = target else {
            return;
        };
        super::KeyboardInput::new(&target).press(&name);
        settle_layout();
    }

    fn accessible(
        &self,
        id: &tessera_ui::toolkit::id::NodeId,
    ) -> Option<tessera_ui_test_support::conformance::AccessibleFacts<Option<&'static str>>> {
        let section = SectionId::all()
            .iter()
            .copied()
            .find(|section| tessera_ui::preferences::pages::shell::nav_item_id(*section) == *id)?;
        let row = self.native.sidebar_row(section)?;
        let name = super::accessible_property_text(&row, gtk4::AccessibleProperty::Label)
            .or_else(|| {
                descendants(&row)
                    .into_iter()
                    .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                    .find(|label| super::is_shown(label.upcast_ref()))
                    .map(|label| label.label().to_string())
            })
            .unwrap_or_default();
        Some(tessera_ui_test_support::conformance::AccessibleFacts {
            role: Some(row.type_().name()),
            name,
            enabled: row.is_sensitive(),
        })
    }

    fn close(&mut self) {
        if let Some(window) = self.native.window() {
            window.close();
        }
        settle_layout();
    }
}

/// The cycle rows of the Layouts page of a window drawn with `look`, three layouts in the cycle
/// and the second selected, read back from their widgets, with the model the window opened with.
pub fn cycle_rows(look: Rc<dyn GtkLook>) -> (PreferencesModel, Vec<RealizedCycleRow>) {
    let open = OpenPreferences::builder(look)
        .id("cycleRows")
        .model(|model| {
            let ids: Vec<_> = model
                .layouts
                .available()
                .iter()
                .map(|entry| entry.id)
                .collect();
            model.layouts.active_cycle = ids[..3].to_vec();
            model.selected_layout = ids[1];
            model.active_tab = SectionId::Layouts;
        })
        .open();
    let page = open.page(SectionId::Layouts);
    settle_layout();
    let rows = descendants(&page)
        .into_iter()
        .filter(|widget| widget.has_css_class("tessera-cycle-row"))
        .map(|row| {
            let inside = descendants(&row);
            let picture = inside
                .iter()
                .find(|widget| widget.has_css_class("tessera-preview"))
                .expect("a row draws its layout's picture");
            RealizedCycleRow {
                picture: [f64::from(picture.width()), f64::from(picture.height())],
                shown: inside
                    .iter()
                    .filter(|widget| widget.is_drawable())
                    .filter_map(|widget| widget.downcast_ref::<gtk4::Label>())
                    .map(|label| label.text().to_string())
                    .filter(|text| !text.is_empty())
                    .collect(),
            }
        })
        .collect();
    (open.model.clone(), rows)
}
