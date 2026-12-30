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
use tessera_ui_test_support::conformance::{RealizedAccent, RealizedCycleRow};

mod accent_overlays;
mod drop_edge;
pub use drop_edge::assert_cycle_drop_edge;

mod live_hud;
mod notice_press;
mod rapid_moves;
pub use rapid_moves::check as assert_rapid_moves;
mod session_recorder;
mod shown_reason;
pub use live_hud::{LiveHud, assert_hud_window_plays_timeline};
pub use notice_press::assert_notice_press;
pub use shown_reason::shown_reason;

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

pub fn assert_system_primary_pair(look: Rc<dyn GtkLook>) {
    use tessera_ui::accent::accent_fill;
    use tessera_ui::system_appearance::{
        follow_system_appearance, stop_following_system_appearance,
    };
    use tessera_ui_test_support::adapters::FakeSystemAppearance;

    let open = OpenPreferences::builder(look)
        .id("systemPrimaryPair")
        .model(|model| model.active_tab = SectionId::Rules)
        .open();
    let page = open.page(SectionId::Rules);
    let button = super::find_widget(&page, &|w| {
        w.is_mapped() && w.has_css_class("suggested-action")
    })
    .expect("the Rules page shows its primary button");
    let label =
        super::find_widget(&button, &|w| w.is::<gtk4::Label>()).expect("the primary caption");
    let platform = FakeSystemAppearance::watching(Some([205, 77, 32]));
    follow_system_appearance(platform.clone());
    tessera_ui::plugin::notify_accent(None);
    for chosen in [[205, 77, 32], [53, 132, 228]] {
        platform.change(Some(chosen));
        let (fill, ink) = accent_fill(chosen);
        assert!(
            super::wait_until(|| {
                let got = label.color();
                let channels =
                    [got.red(), got.green(), got.blue()].map(|v| (v * 255.0).round() as u8);
                channels == ink && paints(&button, fill)
            }),
            "the live primary button did not paint {ink:?} on {fill:?} for reported {chosen:?}"
        );
    }
    let _cleanup = std::mem::DropGuard::new((), |()| {
        tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(false);
        tessera_ui::plugin::notify_accent(None);
    });
    tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(true);
    pump_frames(&open.window, 3);
    let native = label.color();
    let forbidden = accent_fill([205, 77, 32]).0;
    assert!(!paints(&button, forbidden), "native high-contrast baseline");
    tessera_ui::plugin::notify_accent(Some([205, 77, 32]));
    pump_frames(&open.window, 3);
    assert_eq!(
        label.color(),
        native,
        "a free colour changed the high-contrast label"
    );
    assert!(
        !paints(&button, forbidden),
        "a free colour changed the high-contrast primary face"
    );
    stop_following_system_appearance();
    open.window.close();
}

/// The Preferences window of a look, opened on the page of the layout previews, as the accent
/// suite reads it: the colour each realized preview paints.
pub struct AccentWindow {
    look: Rc<dyn GtkLook>,
    open: Option<OpenPreferences>,
    runtime: tessera_ui_gtk_toolkit::GtkRuntimeAdapter,
}

impl AccentWindow {
    #[must_use]
    pub fn new(look: Rc<dyn GtkLook>) -> Self {
        use tessera_ui::AppLifecycle;
        let runtime = tessera_ui_gtk_toolkit::GtkRuntimeAdapter::new_isolated(Rc::clone(&look));
        runtime.register().expect("isolated GTK application");
        Self {
            look,
            open: None,
            runtime,
        }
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
            accent_overlays::check(&self.runtime, open);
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
            }),
            tessera_ui::accent::AccentPart::Number => {
                let slider = shown.into_iter().find(|widget| {
                    widget.is_drawable()
                        && widget
                            .downcast_ref::<gtk4::Scale>()
                            .is_some_and(|scale| scale.value() > scale.adjustment().lower())
                });
                if let Some(slider) = slider {
                    let highlight = descendants(&slider)
                        .into_iter()
                        .find(|widget| widget.css_name() == "highlight" && widget.width() > 0);
                    if highlight.is_none() {
                        eprintln!(
                            "Number: scale found, highlight missing; scale bounds {:?}, scale factor {}",
                            slider.compute_bounds(&open.window),
                            slider.scale_factor()
                        );
                    }
                    highlight
                } else {
                    eprintln!("Number: no drawable scale above its lower bound");
                    None
                }
            }
            _ => return None,
        };
        let Some(painted) = painted else {
            eprintln!("{part:?}: selected widget missing; expected {accent:?}");
            return None;
        };
        let matched = paints(&painted, accent);
        if !matched {
            let pixels = painted_pixels(&painted);
            let mut counts = std::collections::BTreeMap::new();
            for &[b, g, r, a] in pixels.as_chunks::<4>().0 {
                *counts.entry([r, g, b, a]).or_insert(0usize) += 1;
            }
            let mut colors: Vec<_> = counts.into_iter().collect();
            colors.sort_unstable_by_key(|(_, count)| std::cmp::Reverse(*count));
            colors.truncate(16);
            eprintln!(
                "{part:?}: widget {} bounds {:?}, scale {}, expected {accent:?}, most frequent RGBA pixels {colors:?}",
                painted.css_name(),
                painted.compute_bounds(&open.window),
                painted.scale_factor()
            );
        }
        matched.then_some(accent)
    }

    fn preview_paints(&self, rgb: [u8; 3]) -> bool {
        self.previews().iter().any(|preview| {
            let (width, height) = (preview.width().max(1), preview.height().max(1));
            // A picture is prepared off-thread and repainted after every accent change: the
            // read waits, bounded, for a painted frame holding the colour, the readiness rule
            // of the picture cases. A frame painted without it leaves the fault with the
            // product, and the dump below says what the picture did paint.
            let mut painted = false;
            let shown = super::wait_until_within(std::time::Duration::from_secs(5), || {
                let Some((data, _)) = super::painted_picture(
                    preview,
                    width,
                    height,
                    std::time::Duration::from_millis(100),
                ) else {
                    return false;
                };
                painted = true;
                data.as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] == 255 && [pixel[2], pixel[1], pixel[0]] == rgb)
            });
            if !shown {
                let (data, _) = super::painted_picture(
                    preview,
                    width,
                    height,
                    std::time::Duration::from_millis(200),
                )
                .unwrap_or((Vec::new(), 0));
                let mut counts = std::collections::BTreeMap::new();
                for pixel in data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|pixel| pixel[3] == 255)
                {
                    *counts
                        .entry([pixel[2], pixel[1], pixel[0]])
                        .or_insert(0usize) += 1;
                }
                let mut top: Vec<_> = counts.into_iter().collect();
                top.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
                top.truncate(8);
                eprintln!(
                    "{:?}: preview painted {painted}, missing {rgb:?}; top opaque colours {top:?}",
                    preview.css_name()
                );
            }
            shown
        })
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

/// The platform accent before the shared suite publishes its first change.
pub const FIRST_ACCENT: [u8; 3] = [0x1c, 0x71, 0xd8];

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
            // Every peer the realizer holds is a child of the window: the realizer goes before
            // the window is destroyed, and no event is pumped over the dead widgets after it.
            let ShownRecorder { window, .. } = shown;
            window.destroy();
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
