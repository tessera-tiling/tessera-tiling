// SPDX-License-Identifier: GPL-3.0-or-later
//! HudWindow: the GTK window of the HUD card, where it is placed and how it shows, fits and goes away.

use super::shape::XShape;
use super::*;

/// The window of the HUD and what it does with it: its stylesheet, its size, where it shows, the
/// announcement and the timer that hides it. The factory builds it with the HUD node; the card
/// inside is what the realization fills.
pub(crate) struct HudWindow {
    pub(super) press: RefCell<tessera_ui::hud::HudPress>,
    pub(super) window: gtk4::Window,
    input: Rc<Cell<Option<i32>>>,
    shape: Option<Rc<XShape>>,
    /// The card and, over its top edge, the badge: what enters and is shown as one.
    pub(super) root: gtk4::Overlay,
    pub(super) card: gtk4::Box,
    /// The card's size in application pixels, as of the last announcement.
    /// The surface still has the previous size when `show` returns: GTK
    /// applies a new default size on the next layout.
    pub(super) card_size: Cell<(i32, i32)>,
    /// The drawn card the stylesheet, the shadow margin and the first-frame colour come from.
    pub(super) style: Rc<Cell<HudCard>>,
    /// The work area the core named for the card ([`HudSurface::place_within`]); until then the
    /// card has no screen to be fitted to and `show` shows nothing.
    pub(super) work: Cell<Option<Rect>>,
    /// Whether the tree of the last announcement declares a thumbnail: the core says it, the
    /// widgets are not asked.
    pub(super) thumbnail: Cell<bool>,
    pub(super) comparison: Cell<bool>,
    generation: tessera_ui::hud::HudGeneration,
    pub(super) timeout: Cell<Duration>,
    /// Taken off the display by `destroy`.
    pub(super) display_style: RefCell<Option<DisplayStyle>>,
    /// Gives the window its first-frame colour before it maps; empty until the root sets it.
    pub(super) background: RefCell<BackgroundSlot>,
    /// Realizes the stacking the HUD declares on X11; empty until the root sets it.
    pub(super) stacking: RefCell<StackingSlot>,
    /// Localized log line for the background requested before the map.
    pub(super) background_log: String,
    /// An announcement waits to be mapped: the driver calls `show_at` on every frame of the
    /// entrance and the hold, and only the first call after `show` may withdraw and map the
    /// window; a map per frame flashed the bare window colour and kept the window off screen.
    pub(super) announced: Cell<bool>,
    pub(super) localizer: Rc<Localizer>,
}

impl HudWindow {
    /// Creates the window, hidden, with its card empty. Must run on the GTK main thread of a
    /// live session.
    ///
    /// An application that is not registered yet is registered first, so its `startup` runs
    /// before any HUD widget exists: GTK and the toolkit the provider initializes there
    /// (libadwaita loads its stylesheet) are ready, and the HUD's own stylesheet is added after
    /// theirs. Should registration fail, GTK refuses to build the widgets below, loudly.
    pub(crate) fn new(app: &gtk4::Application, style: HudCard, localizer: Rc<Localizer>) -> Self {
        assert!(
            gtk4::is_initialized(),
            "the HUD is created after the toolkit is initialised"
        );
        if !app.is_registered() {
            let _ = app.register(None::<&gtk4::gio::Cancellable>);
        }
        // The HUD is the only place the feedback of an action appears, so the card carries the
        // status role the tree declares for it: a screen reader announces the text that
        // appears there instead of staying silent (WCAG 4.1.3).
        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .accessible_role(gtk4::AccessibleRole::Status)
            .build();
        card.add_css_class("tessera-hud-card");

        let style = Rc::new(Cell::new(style));
        let root = gtk4::Overlay::builder().child(&card).build();
        let shape = XShape::open(&WidgetExt::display(&root));
        place_badge(&root, {
            let (style, display) = (Rc::clone(&style), WidgetExt::display(&root));
            let can_cut = shape.is_some();
            move || on_display(style.get(), display.is_composited(), can_cut)
        });

        let window = gtk4::Window::builder()
            .title(localizer.text("hud-window-title"))
            .decorated(false)
            .resizable(false)
            .build();
        window.set_can_focus(false);
        window.add_css_class("tessera-hud-window");
        window.set_child(Some(&root));

        // GTK names its own input region at every layout, so ours is named after it.
        // `Some` holds the room around a card that takes a press; a card without one takes none.
        let input = Rc::new(Cell::new(None));
        let named = Rc::clone(&input);
        let (cut, layout_style, layout_root) = (shape.clone(), Rc::clone(&style), root.downgrade());
        window.connect_realize(move |window| {
            if let Some(surface) = window.surface() {
                let named = Rc::clone(&named);
                let (cut, style, root) =
                    (cut.clone(), Rc::clone(&layout_style), layout_root.clone());
                surface.connect_layout(move |surface, width, height| {
                    surface.set_input_region(Some(&card_input(named.get(), width, height)));
                    if let (Some(cut), Some(root)) = (&cut, root.upgrade()) {
                        cut.set(
                            surface,
                            (width, height),
                            style.get().for_shaped_window(),
                            root.direction(),
                        );
                    }
                });
            }
        });

        // The card and its thumbnail read the theme through this window's style context:
        // install the stylesheet after it, so a fallback value is already themed.
        set_hud_context(&window);
        let display_style = DisplayStyle::install(style.get(), shape.is_some());

        if let Some(parent) = app.active_window() {
            window.set_transient_for(Some(&parent));
        }

        Self {
            window,
            input,
            shape,
            root,
            card,
            style,
            work: Cell::new(None),
            press: Default::default(),
            card_size: Cell::new((1, 1)),
            generation: Default::default(),
            timeout: Cell::new(HUD_TIMEOUT),
            display_style: RefCell::new(display_style),
            thumbnail: Cell::new(false),
            comparison: Cell::new(false),
            background: RefCell::default(),
            stacking: RefCell::default(),
            background_log: localizer.text("log-debug-hud-background-requested-before-map"),
            announced: Cell::new(false),
            localizer,
        }
    }

    /// The box the lines and the thumbnail of the notice are realized in.
    pub(crate) fn card(&self) -> &gtk4::Box {
        &self.card
    }

    pub(crate) fn window(&self) -> &gtk4::Window {
        &self.window
    }

    /// Draws the window with `style` from now on: the drawn values changed.
    pub(crate) fn restyle(&self, style: HudCard) {
        if self.style.replace(style) == style {
            return;
        }
        if let Some(old) = self
            .display_style
            .replace(DisplayStyle::install(style, self.shape.is_some()))
        {
            old.remove();
        }
    }

    /// Destroys the HUD window and takes its stylesheet and compositing
    /// listener off the display, so a HUD rebuilt on every language switch
    /// leaves nothing behind. Calling it again does nothing.
    pub(crate) fn destroy(&self) {
        self.window.destroy();
        if let Some(style) = self.display_style.take() {
            style.remove();
            clear_hud_context();
        }
    }

    /// Sizes the window to the card so an announcement is never clipped.
    ///
    /// GTK measures a toplevel once, when it is first shown: changing the card
    /// afterwards leaves the first frame in place, and the card overflows it.
    /// Every announcement therefore re-measures the card and asks for a new
    /// size.
    ///
    /// The core decides how wide the text may be and where the card sits ([`fit_card`]): the
    /// lines are measured against the room it leaves, wrap when they need more, and the window
    /// takes the card's size from it.
    pub(super) fn sync_window_size(&self, work: Rect) {
        let (width, height) = self.fitted_size(work);

        self.card_size.set((width.max(1), height.max(1)));
        self.card.queue_resize();
        self.window.set_default_size(width, height.max(1));
        self.window.queue_resize();
    }

    /// The card the display draws and the see-through room around it in the window.
    pub(super) fn look(&self) -> (HudCard, i32) {
        let composited = WidgetExt::display(&self.window).is_composited();
        let look = on_display(self.style.get(), composited, self.shape.is_some());
        let room = hud_shadow_margin(look);
        (look, px(room))
    }

    /// The window's size in application pixels: the card the core fits to the work area, plus
    /// the margin the shadow and the badge live in.
    pub(super) fn fitted_size(&self, work: Rect) -> (i32, i32) {
        let (look, margin) = self.look();
        // The window is the card plus the margin on every side, and stays inside the work
        // area: the core fits the card to what is left of it.
        let reserved = 2 * margin.unsigned_abs();
        let work = Rect::new(
            work.x() + margin,
            work.y() + margin,
            work.width().saturating_sub(reserved),
            work.height().saturating_sub(reserved),
        )
        .unwrap_or(work);
        let Some(lines) = self.card.last_child() else {
            return (1, 1);
        };
        let card = if self.comparison.get() {
            let room = tessera_ui::hud::fit_swap_card(&look, work, None).text_room;
            let (_, height, _, _) = lines.measure(
                gtk4::Orientation::Vertical,
                i32::try_from(room).unwrap_or(i32::MAX),
            );
            tessera_ui::hud::fit_swap_card(&look, work, Some(height.unsigned_abs())).card
        } else {
            let thumbnail = self.thumbnail.get();
            let room = fit_card(&look, work, thumbnail, None).text_room;
            let (_, widest, _, _) = lines.measure(gtk4::Orientation::Horizontal, -1);
            let text_width = widest.unsigned_abs().min(room);
            let (_, text_height, _, _) = lines.measure(
                gtk4::Orientation::Vertical,
                i32::try_from(text_width).unwrap_or(i32::MAX),
            );
            fit_card(
                &look,
                work,
                thumbnail,
                Some((text_width, text_height.unsigned_abs())),
            )
            .card
        }
        .unwrap_or(work);
        (
            i32::try_from(card.width())
                .unwrap_or(i32::MAX)
                .saturating_add(2 * margin),
            i32::try_from(card.height())
                .unwrap_or(i32::MAX)
                .saturating_add(2 * margin),
        )
    }

    /// Fits the next announcements to `area`, the work area of the output the core picked (the
    /// root hands it over with [`HudSurface::place_within`]). The library never picks a screen:
    /// until it is given one, `show` shows nothing.
    ///
    /// On X11 the area is cut to the work area the window manager reports for that monitor, so
    /// the card never fits under a panel the core did not subtract.
    pub(crate) fn place_within(&self, area: Rect) {
        self.work
            .set(Some(crate::platform::x11_work_area(area).unwrap_or(area)));
    }

    pub(crate) fn timeout(&self) -> Duration {
        self.timeout.get()
    }

    pub(crate) fn set_timeout(&self, timeout: Duration) {
        self.timeout.set(timeout);
    }

    pub(crate) fn set_background_slot(&self, slot: BackgroundSlot) {
        self.background.replace(slot);
    }

    /// Shares the slot the provider fills with the composition root's [`WindowStacking`], the
    /// counterpart of [`Self::set_background_slot`].
    pub(crate) fn set_stacking_slot(&self, slot: StackingSlot) {
        self.stacking.replace(slot);
    }

    fn speak_card(&self, spoken: &str) {
        self.card
            .update_property(&[gtk4::accessible::Property::Label(spoken)]);
        let text = spoken.to_owned();
        crate::platform::when_mapped(&self.card, move |card| {
            crate::platform::hear_anew();
            crate::platform::announce(card, &text);
        });
    }

    pub(super) fn announce_spoken(&self, spoken: &str) {
        self.speak_card(spoken);
        let expected = self.generation.restart();
        let parity = (expected % 2) as usize;
        self.root.remove_css_class(ENTRANCE[1 - parity]);
        self.root.add_css_class(ENTRANCE[parity]);
    }

    /// Shows the card the realization of `tree` filled, and schedules the auto-hide after the
    /// configured timeout. What a screen reader hears is the text of the root of `tree`. With no
    /// work area named, nothing is shown, and a card still up is withdrawn.
    #[allow(dead_code)]
    pub(crate) fn show(&self, tree: &Tree) {
        let Some(work) = self.work.get() else {
            self.window.set_visible(false);
            return;
        };
        self.thumbnail
            .set(HudParts::of(tree).is_some_and(|parts| parts.thumbnail.is_some()));
        self.present(&spoken_text(tree, &self.localizer), work);
    }

    /// Shows the HUD window, without taking the keyboard focus.
    ///
    /// The HUD is feedback, not a window the user works in: an announcement
    /// must leave the focus where the user left it, or the next keystroke
    /// lands in the HUD instead of the window the user was typing in
    /// (WCAG 3.2.1, 3.2.2).
    ///
    /// Xfwm4 honors a zero user time as a request not to focus a newly
    /// mapped window (xfwm4 4.20.0, `src/focus.c:164-174`). On that branch
    /// `prevented` stays FALSE, so the window is raised instead of lowered
    /// under the focused one (`src/focus.c:237-239`). `present` also requests
    /// activation, so avoid it on X11.
    ///
    /// Wayland maps the toplevel without requesting activation. Its
    /// application id tells the GNOME extension to keep focus elsewhere. An
    /// announcement over a HUD that is still up has a new size, and a mapped
    /// toplevel that resizes keeps its top-left corner, so the card would sit
    /// off-centre and visibly resize. It is withdrawn first, like on X11, and
    /// the compositor places the new map centred at the size it already has.
    pub(super) fn show_window(&self) {
        let window = &self.window;
        window.set_can_focus(false);
        // A window that is already on screen is withdrawn first, on both platforms (see above):
        // on X11 the manager then raises it and maps it on the workspace in use again, which
        // it does not for a window it already shows.
        if window.is_visible() {
            window.set_visible(false);
        }
        // The user time lives on the surface, and the window manager reads it
        // when the window is mapped, so the window is realized first.
        WidgetExt::realize(window);
        let surface = window.surface();
        // The transparent margin around the card holds the shadow and half of the
        // badge: a click there belongs to the window underneath.
        if let Some(surface) = &surface {
            let (_, margin) = self.look();
            let room = self.press.borrow().enabled().then_some(margin);
            self.input.set(room);
            let (width, height) = self.card_size.get();
            let composited = WidgetExt::display(window).is_composited();
            if let Some(mark) = self.root.last_child().and_downcast::<gtk4::Image>() {
                mark.set_visible(composited || self.shape.is_some());
            }
            surface.set_input_region(Some(&card_input(room, width, height)));
            // xfwm4 gives its frame the input shape of a window when that shape changes, not when
            // it maps the window: the shape is named again once the window is on the screen.
            let mapped = surface.downgrade();
            let cut = self.shape.clone();
            let direction = self.root.direction();
            let card = self.style.get().for_shaped_window();
            self.after_map(Box::new(move || {
                if let Some(surface) = mapped.upgrade() {
                    let (width, height) = (surface.width(), surface.height());
                    surface.set_input_region(Some(&gtk4::cairo::Region::create()));
                    surface.set_input_region(Some(&card_input(room, width, height)));
                    if let Some(cut) = cut {
                        cut.set(&surface, (width, height), card, direction);
                    }
                }
            }));
        }
        if let Some(x11) = surface
            .as_ref()
            .and_then(|surface| surface.downcast_ref::<gdk4_x11::X11Surface>())
        {
            x11.set_user_time(0);
            keep_unlisted(x11);
            let mut first_paint = None;
            // GDK creates the X window without a background, so a manager that frames it
            // shows black until the first paint. Without a compositor the card is opaque:
            // its colour fills the window from the map on. The backend does it, as this
            // crate speaks no X11 protocol; the window is realized and not yet mapped here.
            if !WidgetExt::display(window).is_composited() {
                let background = self.background.borrow().borrow().clone();
                if let Some(background) = background {
                    // The backend has its own connection: the server must have the window.
                    WidgetExt::display(window).sync();
                    let card = hud_color(self.style.get().background).opaque();
                    let outcome = background.set_opaque_background(
                        Some(tessera_core::layout::WindowId::new(x11.xid())),
                        [card.red, card.green, card.blue],
                    );
                    tracing::debug!(?outcome, "{}", self.background_log);
                    first_paint = Some(self.prepare_first_paint(x11, background));
                }
            }
            // The manager reads focus hints at map time. Publish the X window to
            // the backend's connection before asking it to set just those hints.
            let stacking = self.stacking.borrow().borrow().clone();
            let id = tessera_core::layout::WindowId::new(x11.xid());
            if let Some(stacking) = &stacking {
                WidgetExt::display(window).sync();
                stacking.prepare_no_focus(id);
            }
            // The manager raises a window it maps, and maps it on the
            // workspace in use; a window that is already on screen is left
            // where it is, hence the withdraw above, which is the path every
            // announcement already takes after the HUD hides itself.
            window.set_visible(true);
            if let Some(id) = first_paint {
                x11.disconnect(id);
            }
            // Sync orders requests on the server, but xfwm4 can still be placing the window.
            // The window is on the server: realize the stacking the surface declares. The port
            // answers `Unconfirmed` for a window the manager does not list yet, and the next
            // announcement, which withdraws and maps the window again, asks once more.
            if let Some(stacking) = stacking {
                WidgetExt::display(window).sync();
                stacking.apply(Surface::Hud, Some(id));
            }
            return;
        }
        window.set_visible(true);
        // A new window gets the focus from GNOME, and Wayland gives a client no way to refuse it.
        // The Shell extension keeps it from a window with this id, which is set before the first
        // frame and so before GNOME shows the window.
        if let Some(toplevel) = surface.and_downcast::<gdk4_wayland::WaylandToplevel>() {
            toplevel.set_application_id(tessera_core::shell::CARD_APPLICATION_ID);
        }
    }

    /// Shows the card as realized, `spoken` being what a screen reader hears, and schedules
    /// auto-hide after the timeout.
    ///
    /// Each call bumps a generation counter, so a later announcement cannot be
    /// hidden early by the timer of an earlier one.
    pub(super) fn present(&self, spoken: &str, work: Rect) {
        self.speak_card(spoken);

        let generation = self.generation.clone();
        let expected = generation.restart();
        // Every announcement fades in again.
        // The class goes on before the window maps, so the first frame already
        // starts the animation instead of showing the finished card first.
        let parity = (expected % 2) as usize;
        self.root.remove_css_class(ENTRANCE[1 - parity]);
        self.root.add_css_class(ENTRANCE[parity]);

        // The new text changes the card's height, so the window has to ask for
        // that size before it is presented.
        self.sync_window_size(work);
        self.show_window();

        let window = self.window.clone();
        glib::timeout_add_local_once(self.timeout.get(), move || {
            if generation.is_current(expected) {
                window.set_visible(false);
            }
        });
    }

    pub(crate) fn after_map(&self, place: Box<dyn FnOnce()>) {
        after_map(&self.window, place);
    }

    /// The size is the one the HUD is about to have, not the surface's, which lags one
    /// announcement behind (see `card_size`): a card centred with the stale size lands
    /// off-centre.
    pub(crate) fn placement(&self) -> HudPlacement {
        placement(&self.window, self.card_size.get())
    }
}

/// Takes a window that comes and goes by itself out of the taskbar, the pager and the window
/// switcher.
pub(crate) fn keep_unlisted(surface: &gdk4_x11::X11Surface) {
    surface.set_skip_taskbar_hint(true);
    surface.set_skip_pager_hint(true);
}

fn on_display(card: HudCard, composited: bool, can_cut: bool) -> HudCard {
    card.gtk_surface(composited, !composited && can_cut)
}

/// The X11 window the backend moves, at `size` in application pixels; off X11 nothing can place
/// a GTK toplevel.
pub(crate) fn placement(window: &gtk4::Window, size: (i32, i32)) -> HudPlacement {
    let Some(surface) = window.surface() else {
        return HudPlacement::Unsupported;
    };
    let Some(x11) = surface.downcast_ref::<gdk4_x11::X11Surface>() else {
        return HudPlacement::Unsupported;
    };
    HudPlacement::WindowManager(NativeWindow {
        id: x11.xid() as _,
        width: super::paint::device_px(size.0, surface.scale_factor()),
        height: super::paint::device_px(size.1, surface.scale_factor()),
    })
}

impl HudWindow {
    /// Without a compositor the card is opaque and shows at once: GTK would fade the content
    /// alone over the window's opaque background, the empty card before the text.
    pub(super) fn set_presentation(&self, opacity: f64, _scale: f64) {
        let opacity = if WidgetExt::display(&self.window).is_composited() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.window.set_opacity(opacity);
    }
}

/// The HUD window as the core's [`HudDriver`](tessera_ui::hud::HudDriver) drives it: it shows
/// only a card an announcement filled.
#[doc(hidden)]
pub struct RcHudWindow(pub(super) Rc<HudWindow>);

impl RcHudWindow {
    /// The opacity the native window shows, `None` while it is hidden.
    #[must_use]
    pub fn shown_opacity(&self) -> Option<f64> {
        self.0.window.is_visible().then(|| self.0.window.opacity())
    }
}

impl HudWindowLayer for RcHudWindow {
    fn show_at(&mut self, bounds: Rect) {
        if self.0.announced.take() {
            self.0.sync_window_size(bounds);
            self.0.show_window();
        }
    }

    fn set_presentation(&mut self, opacity: f64, scale: f64) {
        self.0.set_presentation(opacity, scale);
    }

    fn hide(&mut self) {
        self.0.window.set_visible(false);
    }

    fn destroy(&mut self) {
        HudWindow::destroy(&self.0);
    }
}

pub(super) struct GtkHudTimers;

impl Timers for GtkHudTimers {
    fn every(&self, interval: Duration, mut callback: Box<dyn FnMut() -> bool>) {
        glib::timeout_add_local(interval, move || {
            if callback() {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        glib::timeout_add_local_once(delay, callback);
    }
}

/// What takes the pointer in a window of `width` × `height`: the card, `room` inside every edge,
/// or nothing.
fn card_input(room: Option<i32>, width: i32, height: i32) -> gtk4::cairo::Region {
    match room {
        Some(room) => gtk4::cairo::Region::create_rectangle(&gtk4::cairo::RectangleInt::new(
            room,
            room,
            (width - 2 * room).max(1),
            (height - 2 * room).max(1),
        )),
        None => gtk4::cairo::Region::create(),
    }
}
