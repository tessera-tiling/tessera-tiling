// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared GTK test support used by the GTK toolkit, libadwaita and app test binaries.
//! Each binary imports the subset it needs from this crate.
//!
// shortcut: one shared module cannot know the subset each binary uses, so dead code is allowed
// here once for the whole tree; upgrade by splitting it into per-need modules that each test
// file includes only when it uses them.
#![allow(dead_code)]

use std::time::{Duration, Instant};

pub mod accessible;
#[allow(unused_imports)]
pub use accessible::*;
pub mod appearance;
mod areas;
#[allow(unused_imports)]
pub use areas::*;
pub mod atspi;
pub mod audit;
pub mod badge_contrast;
pub mod behavior;
pub mod conformance;
pub mod contributed;
mod drawn_text;
#[allow(unused_imports)]
pub use drawn_text::*;
mod empty_list;
pub mod error_banner;
#[allow(unused_imports)]
pub use empty_list::*;
mod fakes;
#[allow(unused_imports)]
pub use fakes::*;
mod input;
#[allow(unused_imports)]
pub use input::*;
mod line_sizes;
mod looks;
pub mod swap_playback;
#[allow(unused_imports)]
pub use looks::*;
mod notice_parts;
mod other_application;
#[allow(unused_imports)]
pub use other_application::*;
mod pages;
#[allow(unused_imports)]
pub use pages::*;
mod restore_foot;
#[allow(unused_imports)]
pub use restore_foot::*;
mod row_padding;
#[allow(unused_imports)]
pub use row_padding::*;
mod search_field;
#[allow(unused_imports)]
pub use search_field::*;
pub mod symbol_cases;
mod tree;
#[allow(unused_imports)]
pub use tree::*;
pub mod x11;
#[allow(unused_imports)]
pub use x11::*;

use gtk4::glib;
use gtk4::prelude::{Cast, IsA, NativeExt, WidgetExt, WidgetExtManual};

/// Adds the preferences actions to `app`, its windows drawn with `look` and built from a fresh
/// `snapshot` each time; `on_change` takes every edit (the rule editors offer no open windows).
pub fn configure_with_snapshot(
    app: &gtk4::Application,
    look: std::rc::Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>,
    model: tessera_ui::PreferencesModel,
    snapshot: impl Fn() -> tessera_ui::PreferencesModel + 'static,
    on_change: impl Fn(tessera_ui::PreferencesChange) -> Result<(), tessera_ui::ChangeFailure> + 'static,
) {
    tessera_ui_gtk_toolkit::configure_application_with_look(
        app,
        look,
        model,
        tessera_ui_gtk_toolkit::PreferencesServices::new(
            std::rc::Rc::new(snapshot),
            std::rc::Rc::new(on_change),
        ),
    );
}

/// `gtk4::test_synced`, then the windows the test left open are destroyed. GTK keeps every
/// toplevel alive until it is destroyed, so a leaked window stays mapped and every later test
/// pumps its frame clock and layout again: a binary of many tests slows down test by test.
pub fn synced<F, R>(function: F) -> R
where
    F: FnOnce() -> R + Send + std::panic::UnwindSafe + 'static,
    R: Send + 'static,
{
    struct Reap;
    impl Drop for Reap {
        fn drop(&mut self) {
            use gtk4::prelude::GtkWindowExt;
            for window in gtk4::Window::list_toplevels() {
                if let Some(window) = window.downcast_ref::<gtk4::Window>() {
                    window.destroy();
                }
            }
            settle();
        }
    }
    let name = std::thread::current()
        .name()
        .unwrap_or("a GTK test")
        .to_owned();
    gtk4::test_synced(move || {
        // The one GTK thread runs every test of the binary in turn, so a hang there holds the
        // whole binary: the watchdog ends the process and names the test instead. An AT-SPI
        // tree probe walks every page for over three minutes, so the limit is ten.
        let (done, finished) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if finished.recv_timeout(Duration::from_secs(600))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                eprintln!("{name} ran for over 600 s on the GTK thread: aborting the binary");
                std::process::abort();
            }
        });
        // Dropped after the reap, so the watchdog also covers the windows it destroys.
        let _done = done;
        let _reap = Reap;
        function()
    })
}

/// One lock for every test that reads or changes global GTK state (theme providers,
/// `gtk::Settings`, DPI): parallel test threads share one display and would see each
/// other's changes. Taken inside `test_synced` closures, so it never deadlocks against
/// the main thread.
pub fn exclusive() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Pins GTK's built-in light theme, no animations: a session whose theme is `Greybird-dark` (the XFCE VM) would
/// otherwise paint every light-scheme expectation dark and move the page paddings. Call under [`exclusive`], before the window opens.
pub fn light_theme() {
    light_theme_named("Adwaita");
}

/// The sRGB bytes of the GTK CSS colour `expr` (a named colour of the theme or a shade of one), as
/// GTK resolves it for `widget`.
#[allow(deprecated)]
pub fn theme_color(widget: &impl IsA<gtk4::Widget>, expr: &str) -> [u8; 3] {
    use gtk4::prelude::StyleContextExt;
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&format!("@define-color tessera_test_color {expr};"));
    let context = widget.style_context();
    context.add_provider(&provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
    let color = context.lookup_color("tessera_test_color");
    context.remove_provider(&provider);
    let color = color.unwrap_or_else(|| panic!("GTK resolves {expr}"));
    [color.red(), color.green(), color.blue()].map(|v| (v * 255.0).round() as u8)
}

/// [`light_theme`] with the light variant of `theme` (`Greybird` for the Xfce look): an earlier
/// test of the process may have left the dark variant or prefer-dark on. Call under [`exclusive`].
#[allow(deprecated)]
pub fn light_theme_named(theme: &str) {
    gtk4::init().expect("GTK display is available");
    let settings = gtk4::Settings::default().expect("GTK settings");
    // The scheme first: the theme name, set last, reloads the theme in its light variant.
    settings.set_gtk_application_prefer_dark_theme(false);
    settings.set_gtk_theme_name(Some(theme));
    // A row's fill fades in over 200 ms: a paint taken under a window manager's frame clock
    // would catch it half-way.
    settings.set_gtk_enable_animations(false);
}

/// Runs every event that is already pending, without blocking. A source that is ready on every
/// iteration (an idle that never stops, a frame clock that never rests) would spin here forever,
/// so it fails after ten seconds instead.
pub fn settle() {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + Duration::from_secs(10);
    while context.pending() {
        assert!(
            Instant::now() < deadline,
            "the main context never went idle: a source is ready on every iteration"
        );
        context.iteration(false);
    }
}

/// Lets layout queues settle after a resize or a present: the one pumping count the tests share.
pub fn settle_layout() {
    settle_for(20, Duration::from_millis(15));
}

/// Drains pending events `rounds` times, sleeping `pause` between rounds so layout queues settle.
pub fn settle_for(rounds: usize, pause: Duration) {
    for _ in 0..rounds {
        settle();
        std::thread::sleep(pause);
    }
}

/// The wait a test gives a page whose layout it measures: the labels are ellipsized.
pub fn settle_page_layout() {
    settle_for(60, Duration::from_millis(10));
}

/// The wait a test gives the provider after it reloads: the window is rebuilt.
pub fn settle_reload() {
    pump_for(Duration::from_millis(500));
}

/// The wait a test gives the page after it rebuilds itself: its widgets are new.
pub fn settle_rebuild() {
    pump_for(Duration::from_millis(200));
}

/// The wait a test gives an announcement: a second one of the same text must not come.
pub fn settle_announcement() {
    pump_for(Duration::from_millis(500));
}

/// Pumps `frames` real GTK frame-clock frames on `window` (waiting for map first if needed),
/// guarded by a five-second deadline so a stalled display cannot hang.
pub fn pump_frames(window: &impl IsA<gtk4::Window>, frames: usize) {
    let window = window.as_ref();
    let context = glib::MainContext::default();
    let timed_out = std::rc::Rc::new(std::cell::Cell::new(false));
    let timeout_flag = std::rc::Rc::clone(&timed_out);
    let timer = glib::timeout_add_local_once(Duration::from_secs(5), move || {
        timeout_flag.set(true);
    });
    while !window.is_mapped() && !timed_out.get() {
        context.iteration(true);
    }
    if window.is_mapped() && frames > 0 && !timed_out.get() {
        let remaining = std::rc::Rc::new(std::cell::Cell::new(frames));
        let left = std::rc::Rc::clone(&remaining);
        let tick = window.add_tick_callback(move |widget, _| {
            let next = left.get().saturating_sub(1);
            left.set(next);
            if next == 0 {
                glib::ControlFlow::Break
            } else {
                widget.queue_draw();
                glib::ControlFlow::Continue
            }
        });
        window.queue_draw();
        while remaining.get() > 0 && !timed_out.get() {
            context.iteration(true);
        }
        if remaining.get() > 0 {
            tick.remove();
        }
    }
    if !timed_out.get() {
        timer.remove();
    }
    assert!(!timed_out.get(), "frame wait timed out after 5 seconds");
    settle();
}

/// Iterates the default main context back to back, without sleeping, for `duration`.
pub fn pump_for(duration: Duration) {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        context.iteration(false);
    }
}

/// Runs the main loop until `done` holds, for at most five seconds.
pub fn wait_until(done: impl FnMut() -> bool) -> bool {
    wait_until_within(Duration::from_secs(5), done)
}

/// Runs the main loop until `done` holds, for at most `timeout`.
pub fn wait_until_within(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while !done() && Instant::now() < deadline {
        while Instant::now() < deadline && glib::MainContext::default().iteration(false) {}
        std::thread::sleep(Duration::from_millis(10));
    }
    done()
}

/// The size of the window as the display shows it: the GDK surface, which holds the client-side
/// shadow around the `GtkWindow` (so `window.width()` is the surface less two shadows). The fixed
/// width of the preferences window and its opening height are the surface's.
pub fn surface_size(window: &impl IsA<gtk4::Window>) -> (i32, i32) {
    let window = window.upcast_ref::<gtk4::Window>();
    let (shadow_x, shadow_y) = window.surface_transform();
    (
        window.width() + 2 * shadow_x as i32,
        window.height() + 2 * shadow_y as i32,
    )
}

/// The pixels `area` paints at `width` x `height`, as premultiplied `[b, g, r, a]` bytes and
/// the stride of one row, once a painted, non-transparent frame arrives within `timeout`: the
/// bounded frame-readiness wait every picture read shares. `None` while the picture stays
/// empty, which is how an empty picture fails readiness.
pub fn painted_picture(
    area: &gtk4::Widget,
    width: i32,
    height: i32,
    timeout: Duration,
) -> Option<(Vec<u8>, usize)> {
    use gtk4::gdk::prelude::PaintableExt;
    use gtk4::prelude::SnapshotExt;
    let mut pixels = None;
    let painted = wait_until_within(timeout, || {
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(area)).snapshot(
            &snapshot,
            f64::from(width),
            f64::from(height),
        );
        let Some(render) = snapshot.to_node() else {
            return false;
        };
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, width, height)
            .expect("a surface");
        let cr = gtk4::cairo::Context::new(&surface).expect("a context");
        render.draw(&cr);
        drop(cr);
        let stride = usize::try_from(surface.stride()).expect("a stride");
        let data = surface.take_data().expect("the pixels").to_vec();
        if !data.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0) {
            return false;
        }
        pixels = Some((data, stride));
        true
    });
    painted.then_some(pixels).flatten()
}

/// The neutral picture `preview` declares, drawn at `width` x `height`: straight
/// `[r, g, b, a]` bytes, what a provider paints.
pub fn picture_raster(
    preview: &tessera_ui::toolkit::component::PreviewFrame,
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    dark: bool,
    width: u32,
    height: u32,
) -> Vec<u8> {
    use tessera_ui::preview::artwork::Playback;
    let (wide, tall) = (f64::from(width), f64::from(height));
    preview
        .artwork(drawn, dark, false, wide, tall, Playback::Still)
        .and_then(|frame| frame.raster(width, height))
        .expect("the neutral picture")
        .rgba
}

/// What the small picture of `layout` declares, `width` wide.
pub fn layout_thumbnail(
    layout: tessera_core::layout::LayoutId,
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    width: u32,
) -> tessera_ui::toolkit::component::PreviewFrame {
    use tessera_ui::toolkit::id::{NodeId, Surface};
    tessera_ui::preferences::pages::previews::thumbnail_preview(
        &NodeId::root(Surface::Preferences),
        "picture",
        layout,
        drawn,
        f64::from(width),
    )
    .preview
    .expect("a thumbnail declares a preview")
}

/// Whether `painted`, the premultiplied `[b, g, r, a]` bytes of a widget, is the picture
/// `expected` (straight `[r, g, b, a]`) at every position: the same colours elsewhere are
/// another picture.
pub fn shows_picture(painted: &[u8], expected: &[u8]) -> bool {
    painted.len() == expected.len()
        && painted
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.as_chunks::<4>().0)
            .all(|(shown, &[red, green, blue, alpha])| {
                let wanted = [blue, green, red]
                    .map(|channel| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8);
                shown[3].abs_diff(alpha) <= 3
                    && shown
                        .iter()
                        .zip(wanted)
                        .all(|(&shown, wanted)| shown.abs_diff(wanted) <= 3)
            })
}

/// The opaque colours of the neutral picture of `layout`'s thumbnail, gradients included.
pub fn neutral_preview_colours(
    layout: tessera_core::layout::LayoutId,
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    dark: bool,
    width: u32,
    height: u32,
) -> std::collections::BTreeSet<[u8; 3]> {
    let thumbnail = layout_thumbnail(layout, drawn, width);
    picture_raster(&thumbnail, drawn, dark, width, height)
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] == 255)
        .map(|&[red, green, blue, _]| [red, green, blue])
        .collect()
}

/// The colours of that picture that only `accent` gives it: none of them shows under the
/// opposite accent.
pub fn neutral_accent_colours(
    layout: tessera_core::layout::LayoutId,
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    accent: [u8; 3],
    dark: bool,
    width: u32,
    height: u32,
) -> std::collections::BTreeSet<[u8; 3]> {
    use tessera_ui::preview::PreviewColor;
    let [red, green, blue] = accent;
    let colours =
        |accent| neutral_preview_colours(layout, &drawn.with_accent(accent), dark, width, height);
    let other = colours(PreviewColor(255 - red, 255 - green, 255 - blue));
    let mut own = colours(PreviewColor(red, green, blue));
    own.retain(|&colour| !near_any(&other, colour));
    own
}

/// Whether `colour` is one of `colours`, within the rounding of a native raster.
pub fn near_any(colours: &std::collections::BTreeSet<[u8; 3]>, colour: [u8; 3]) -> bool {
    colours
        .iter()
        .any(|wanted| wanted.iter().zip(colour).all(|(a, b)| a.abs_diff(b) <= 2))
}

/// Blocks in the main loop until `condition` holds, failing after five seconds.
pub fn settle_until(what: &str, condition: impl FnMut() -> bool) {
    settle_until_within(what, Duration::from_secs(5), condition);
}

/// Blocks in the main loop until `condition` holds, failing after `timeout`.
pub fn settle_until_within(what: &str, timeout: Duration, mut condition: impl FnMut() -> bool) {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + timeout;
    // A recurring source guarantees `iteration(true)` returns even when nothing else wakes it.
    let wake = glib::timeout_add_local(Duration::from_millis(10), || glib::ControlFlow::Continue);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "gave up after {timeout:?} waiting for {what}"
        );
        context.iteration(true);
    }
    wake.remove();
}

/// A services sink that keeps every change the window sends, in order, and answers `Ok`.
///
/// Pattern: none; a test double that records what it receives, so a test asserts on it.
#[derive(Clone, Default)]
pub struct SentChanges(std::rc::Rc<std::cell::RefCell<Vec<tessera_ui::PreferencesChange>>>);

impl SentChanges {
    /// The `on_change` callback of the services: it records and confirms.
    pub fn sink(
        &self,
    ) -> impl Fn(tessera_ui::PreferencesChange) -> Result<(), tessera_ui::ChangeFailure> + 'static
    {
        let log = std::rc::Rc::clone(&self.0);
        move |change| {
            log.borrow_mut().push(change);
            Ok(())
        }
    }

    /// What the window has sent so far.
    pub fn all(&self) -> Vec<tessera_ui::PreferencesChange> {
        self.0.borrow().clone()
    }
}

pub fn unreachable_backend() -> tessera_ui::preferences::BackendFacts {
    tessera_ui::preferences::BackendFacts {
        id: "gnome_wayland".to_owned(),
        experimental: true,
        capabilities: vec![("window-enumerate".to_owned(), "unavailable")],
    }
}

/// Restores `gtk-xft-dpi` when dropped, even if a test panics.
pub struct RestoreDpi {
    settings: gtk4::Settings,
    previous: i32,
}

impl RestoreDpi {
    /// Sets `gtk-xft-dpi` on `settings` to `dpi` and restores the previous value on drop.
    pub fn set(settings: &gtk4::Settings, dpi: i32) -> Self {
        let previous = settings.gtk_xft_dpi();
        settings.set_gtk_xft_dpi(dpi);
        Self {
            settings: settings.clone(),
            previous,
        }
    }
}

impl Drop for RestoreDpi {
    fn drop(&mut self) {
        self.settings.set_gtk_xft_dpi(self.previous);
    }
}

/// Whether a graphical display is reachable. Without one the run exits 3 (see
/// `tessera_ui_test_support::test_support::test_env::unrun`): a silent early return would let a
/// test pass without asserting anything. GTK can only be initialised once, on the thread that
/// owns the default main context, so two tests racing for it would leave the loser with an `Err`
/// from `gtk4::init`.
pub fn display_available(test: &str) -> bool {
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return true;
    }
    tessera_ui_test_support::test_support::test_env::unrun(
        test,
        "display",
        "needs a display (the x11-bare live session)",
    );
    false
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gtk4::glib;

    #[test]
    fn settle_fails_instead_of_spinning_on_a_source_that_is_always_ready() {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let context = glib::MainContext::default();
            let _owner = context
                .acquire()
                .expect("the test owns the default context");
            let _always = glib::idle_add_local(|| glib::ControlFlow::Continue);
            let settled = std::panic::catch_unwind(super::settle);
            let _ = sender.send(settled.is_err());
        });
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(30)),
            Ok(true),
            "settle must give up with a panic on a main context that never goes idle"
        );
    }
}
pub mod guide;
