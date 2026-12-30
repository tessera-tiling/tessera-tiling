// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced runtime: the daemon boot behind both renderer starts.
//!
//! Task 4 Step 5: `open` boots this when a renderer starts. It serves every
//! [`ApplicationHandle`](tessera_ui::ApplicationHandle) duty the composition
//! root needs — lifecycle, actions, timers, HUD, preferences, tray — with the
//! placement [`session_placement`](tessera_ui::hud::session_placement) resolved, so the tray
//! and the notifier behave like the native ones through the factory peers.
//! `run` hands the main thread to the iced daemon ([`crate::shell`]) that
//! hosts the HUD windows.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tessera_ui::hud::HudPlacement;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{OpenWindows, WindowPicker, WindowSession};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayHandle, TrayIcon};
use tessera_ui::{
    ActionBus, ActionRegistry, AppLifecycle, ChangeFailure, HudHost, HudSurface,
    NotificationStrategy, PreferencesChange, PreferencesHost, PreferencesModel, Timers, TrayHost,
    UiApplicationHold, UiRuntimeError, WakeRegistration, WakeTrigger,
};

use crate::preferences;
use crate::preferences::{content_id, window_id};
#[cfg(not(target_os = "linux"))]
use crate::services;
use crate::shell::{self, HudCommand, HudView};
use crate::surface_draw;

mod duties;

/// Which renderer booted the daemon: the GPU one or the software fallback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IcedRenderer {
    Wgpu,
    Software,
}

/// The iced daemon: every application duty served, HUD windows hosted by the shell.
pub struct IcedRuntime {
    actions: Rc<ActionRegistry>,
    reduced_motion: Rc<dyn Fn() -> bool>,
    renderer: IcedRenderer,
    placement: HudPlacement,
    design: tessera_ui::Design,
    picture_directory: Option<std::path::PathBuf>,
    pub(crate) shared: Arc<shell::Shared>,
    opener: RefCell<Rc<dyn tessera_ui::Opener>>,
    /// The pages of the contributed sections, set by the composition root.
    sections: RefCell<Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>>,
    #[cfg(target_os = "linux")]
    tray: tessera_ui_platform_freedesktop::FreedesktopTrayHost,
}

impl IcedRuntime {
    /// A daemon booted by `renderer` for a session placing the HUD at `placement`.
    #[must_use]
    pub fn new(renderer: IcedRenderer, placement: HudPlacement) -> Self {
        Self {
            actions: Rc::default(),
            #[cfg(target_os = "linux")]
            reduced_motion: Rc::new(crate::platform::watch_reduced_motion()),
            #[cfg(not(target_os = "linux"))]
            reduced_motion: Rc::new(crate::platform::reduced_motion),
            renderer,
            design: tessera_ui::Design::of(
                crate::platform::HERE,
                tessera_ui::UiProviderId::ICED,
                None,
            ),
            placement: crate::process::placement_in(
                placement,
                std::env::var_os(crate::process::WINDOW_PROCESS_VARIABLE).is_some(),
            ),
            picture_directory: None,
            shared: shell::Shared::new(),
            opener: RefCell::new(Rc::new(tessera_ui::UnsupportedOpener)),
            sections: RefCell::default(),
            #[cfg(target_os = "linux")]
            tray: tessera_ui_platform_freedesktop::FreedesktopTrayHost::default(),
        }
    }

    pub(crate) fn with_design(mut self, design: tessera_ui::Design) -> Self {
        self.design = design;
        self
    }

    pub fn with_picture_directory(mut self, directory: Option<std::path::PathBuf>) -> Self {
        self.picture_directory = directory;
        self
    }
    /// Which renderer booted this daemon.
    #[must_use]
    pub fn renderer(&self) -> IcedRenderer {
        self.renderer
    }

    /// Where the HUD goes on this session.
    #[must_use]
    pub fn placement(&self) -> HudPlacement {
        self.placement
    }
}

/// The pane key of the preferences window.
pub(crate) const PREFERENCES_PANE: u64 = 1;
/// The pane key of the question or sheet over the preferences window.
const DIALOG_PANE: u64 = 2;

struct RuntimeHold;

impl UiApplicationHold for RuntimeHold {}

/// The HUD slot ids the shell knows the cards by.
static NEXT_HUD_ID: AtomicU64 = AtomicU64::new(1);

struct RuntimeHud {
    reduced_motion: Rc<dyn Fn() -> bool>,
    input: tessera_ui::hud::HudInput,
    placement: HudPlacement,
    shared: Arc<shell::Shared>,
    localizer: Arc<tessera_i18n::Localizer>,
    drawn: DrawnValues,
    design: tessera_ui::Design,
    id: u64,
    timeout: std::cell::Cell<Duration>,
    area: std::cell::Cell<Option<tessera_core::geometry::Rect>>,
}

impl RuntimeHud {
    fn send(&self, command: HudCommand) {
        self.shared.send(command);
    }
}

impl HudSurface for RuntimeHud {
    fn input(&self) -> Option<&tessera_ui::hud::HudInput> {
        Some(&self.input)
    }
    fn show(&self, tree: &Tree) {
        let press = self.input.arm(tree);
        let Some(parts) = HudParts::of(tree) else {
            return;
        };
        let text = |node: &tessera_ui::toolkit::component::TreeNode| {
            node.text
                .as_ref()
                .map(|text| text.resolve(&self.localizer))
                .unwrap_or_default()
        };
        let title = text(parts.title);
        let detail = parts.detail.map(text).filter(|detail| !detail.is_empty());
        // Only a window of X11 can lack a clear part: a Wayland session is its own compositor.
        let clear = !matches!(self.placement, HudPlacement::WindowManager(_))
            || crate::platform::clear_window();
        let thumbnail = parts.thumbnail.and_then(|node| node.miniature.clone());
        let reduced_motion = (self.reduced_motion)();
        let comparison = parts.comparison.as_ref().map(|parts| {
            let room = self.area.get().map_or(
                tessera_ui::hud::SWAP_CARD_WIDTH - 2 * tessera_ui::hud::SWAP_CARD_PADDING_X,
                |area| tessera_ui::hud::fit_swap_card(&self.drawn.hud, area, None).text_room,
            );
            let frames = tessera_ui::hud::swap_picture_width(room).and_then(|width| {
                let height =
                    (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
                let (now, suggested) = (
                    parts.now.miniature.as_ref()?,
                    parts.suggested.miniature.as_ref()?,
                );
                tessera_ui::preview::artwork::PreparedSwap::for_hud(
                    now,
                    suggested,
                    &self.drawn,
                    (width, height),
                    true,
                    reduced_motion,
                )
                .and_then(|frames| {
                    frames.map(|frame| {
                        let image = frame.pixels;
                        Some(iced::widget::image::Handle::from_rgba(
                            image.width.try_into().ok()?,
                            image.height.try_into().ok()?,
                            image.rgba,
                        ))
                    })
                })
                .map(Arc::new)
            });
            let description = |node: &tessera_ui::toolkit::component::TreeNode| {
                node.accessible_name
                    .as_ref()
                    .map(|name| name.resolve(&self.localizer))
                    .unwrap_or_default()
            };
            shell::HudComparison {
                frames,
                captions: [text(parts.now_caption), text(parts.suggested_caption)],
                names: [text(parts.now_name), text(parts.suggested_name)],
                descriptions: [description(parts.now), description(parts.suggested)],
                source: parts
                    .now
                    .miniature
                    .clone()
                    .zip(parts.suggested.miniature.clone())
                    .map(|(now, suggested)| shell::SwapSource {
                        pictures: [now, suggested],
                        drawn: self.drawn,
                        reduced_motion,
                        pending: Arc::new(std::sync::Mutex::new(None)),
                    }),
            }
        });
        let mut title_node = tessera_ui::toolkit::factory::ResolvedNode::of(
            parts.title,
            None,
            0,
            tessera_ui::toolkit::factory::Position::Frame(tessera_ui::toolkit::layout::Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            }),
            &self.localizer,
            Rc::new(self.drawn),
        );
        title_node.surface_color = self.drawn.hud.background;
        let sign_picture = surface_draw::NeutralSymbol::new(
            &title_node,
            self.design,
            self.localizer.text_direction() == tessera_i18n::TextDirection::Rtl,
        );
        self.send(HudCommand::Show(
            self.id,
            Box::new(HudView {
                labels: press.labels(&self.localizer),
                speak: tree.root().live.is_some(),
                press,
                said: text(tree.root()),
                title,
                sign: parts.sign(),
                sign_picture,
                scale: 1.0,
                direction: self.localizer.text_direction(),
                detail,
                thumbnail,
                comparison,
                card: if clear {
                    self.drawn.hud
                } else {
                    self.drawn.hud.without_clear_window(crate::platform::HERE)
                },
                reduced_motion,
            }),
        ));
        self.send(HudCommand::SetTimeout(self.id, self.timeout.get()));
        // The shell keeps no place for a card that is not open yet.
        if let Some(area) = self.area.get() {
            self.send(HudCommand::PlaceWithin(self.id, area));
        }
    }

    fn destroy(&self) {
        self.input.current().cancel();
        self.send(HudCommand::Destroy(self.id));
    }

    fn set_timeout(&self, timeout: Duration) {
        self.timeout.set(timeout);
        self.send(HudCommand::SetTimeout(self.id, timeout));
    }

    fn placement(&self) -> HudPlacement {
        self.placement
    }

    fn place_within(&self, area: tessera_core::geometry::Rect) {
        self.area.set(Some(area));
        self.send(HudCommand::PlaceWithin(self.id, area));
    }
}

impl AppLifecycle for IcedRuntime {
    fn application_id(&self) -> Option<String> {
        Some("app.tesseratiling.Tessera".to_string())
    }

    fn register(&self) -> Result<(), UiRuntimeError> {
        Ok(())
    }

    fn is_remote(&self) -> bool {
        false
    }

    fn activate(&self) {
        self.actions.activate();
    }

    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        self.actions.connect(callback);
    }

    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(RuntimeHold)
    }

    fn run(&self, _args: &[&str]) -> u8 {
        // A layer-shell compositor places the card as a surface; every other session as a window.
        // The loop's first turn raises `activate`, as GTK's `activate` does: the window process
        // shows its window, and a daemon that hosts its own windows (macOS, Windows, X11)
        // opens the preferences when it was started for them. A layer-shell daemon has no
        // window to show, so only its window process activates.
        // `claim_application` must connect `activate` before `run()`, or this first turn is lost.
        if std::env::var_os(crate::process::WINDOW_PROCESS_VARIABLE).is_some()
            || !matches!(self.placement, HudPlacement::Surface)
        {
            let actions = Rc::clone(&self.actions);
            self.shared.once_after(
                tessera_ui::application::ICED_ACTIVATION,
                Box::new(move || actions.activate()),
            );
        }
        #[cfg(target_os = "linux")]
        if matches!(self.placement, HudPlacement::Surface) {
            return crate::layer::run(Arc::clone(&self.shared));
        }
        shell::run(Arc::clone(&self.shared))
    }

    fn quit(&self) {
        self.shared.request_quit();
    }
}

impl HudHost for IcedRuntime {
    fn create_panel(&self) -> Option<Box<dyn tessera_ui::panel::PanelSurface>> {
        Some(Box::new(crate::panel::Guide::new(self.shared.clone())))
    }
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: Arc<tessera_i18n::Localizer>,
        drawn: DrawnValues,
    ) -> Box<dyn HudSurface> {
        Box::new(RuntimeHud {
            reduced_motion: Rc::clone(&self.reduced_motion),
            input: Default::default(),
            placement: self.placement,
            shared: Arc::clone(&self.shared),
            localizer,
            drawn,
            design: self.design,
            id: NEXT_HUD_ID.fetch_add(1, Ordering::Relaxed),
            timeout: std::cell::Cell::new(timeout),
            area: std::cell::Cell::new(None),
        })
    }
}

#[cfg(target_os = "linux")]
impl IcedRuntime {
    /// The preferences actions of a layer-shell session: each opens (or keeps) the one window
    /// process; a process that cannot start is reported, never dropped.
    fn spawn_preferences_actions(&self) {
        match crate::process::PreferencesProcess::of_this_executable() {
            Ok(process) => self.add_preferences_actions(process),
            Err(error) => eprintln!(
                "tessera-ui-iced: cannot find this executable for the preferences window: {error}"
            ),
        }
    }

    fn add_preferences_actions(&self, process: crate::process::PreferencesProcess) {
        let process = Rc::new(RefCell::new(process));
        let open = |page| {
            let process = Rc::clone(&process);
            Rc::new(move || {
                if let Err(error) = process.borrow_mut().open(page) {
                    eprintln!("tessera-ui-iced: cannot start the preferences window: {error}");
                }
            }) as Rc<dyn Fn()>
        };
        self.add_action(tessera_ui::PREFERENCES_ACTION, open(None));
        for section in SectionId::all().iter().copied() {
            self.add_action(&preferences_page_action(section), open(Some(section)));
        }
    }
}

impl PreferencesHost for IcedRuntime {
    fn set_opener(&self, opener: Rc<dyn tessera_ui::Opener>) {
        *self.opener.borrow_mut() = opener;
    }

    fn set_sections(
        &self,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) {
        *self.sections.borrow_mut() = sections;
    }

    fn configure_preferences(
        &self,
        _model: PreferencesModel,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
        // Under a layer-shell session this daemon cannot host a window: preferences open in
        // their own process (see `process.rs`), and the actions only spawn it.
        #[cfg(target_os = "linux")]
        if matches!(self.placement, HudPlacement::Surface) {
            self.spawn_preferences_actions();
            return;
        }
        let localizer = Rc::new(tessera_i18n::Localizer::with_locale(snapshot().locale));
        let session = WindowSession::new(
            localizer,
            on_change,
            snapshot,
            NoticesState::for_window(
                window_id(),
                content_id(),
                tessera_ui::toolkit::peers::NoticeWindow::ICED,
            ),
        )
        .with_open_windows(open_windows)
        .with_click_picker(click_picker)
        .with_opener(self.opener.borrow().clone())
        .with_sections(self.sections.borrow().clone());
        let shared = Arc::clone(&self.shared);
        let actions = Rc::clone(&self.actions);
        let host: preferences::Shared = Rc::new(RefCell::new(preferences::Host::new(
            session.clone(),
            DrawnValues::DEFAULT,
            Box::new({
                let shared = Arc::clone(&shared);
                let motion = Rc::clone(&self.reduced_motion);
                move |mut items, size, dark| {
                    surface_draw::picture_motion(&mut items, motion());
                    shared.send_pane(shell::PaneCommand::Show {
                        key: PREFERENCES_PANE,
                        parent: None,
                        size,
                        dark,
                        items,
                    });
                }
            }),
            Box::new({
                let shared = Arc::clone(&shared);
                move || shared.send_pane(shell::PaneCommand::Close(PREFERENCES_PANE))
            }),
            preferences::Services {
                focus: Box::new({
                    let shared = Arc::clone(&shared);
                    move |node| shared.send_pane(shell::PaneCommand::Focus(PREFERENCES_PANE, node))
                }),
                copy: Box::new({
                    let shared = Arc::clone(&shared);
                    move |text| shared.send_pane(shell::PaneCommand::Copy(text))
                }),
                run: Box::new(move |name| actions.run(name)),
                paint_dialog: Rc::new({
                    let shared = Arc::clone(&shared);
                    let motion = Rc::clone(&self.reduced_motion);
                    move |items, dark| match items {
                        Some((mut items, size)) => {
                            surface_draw::picture_motion(&mut items, motion());
                            shared.send_pane(shell::PaneCommand::Show {
                                key: DIALOG_PANE,
                                parent: Some(PREFERENCES_PANE),
                                size,
                                dark,
                                items,
                            });
                        }
                        None => shared.send_pane(shell::PaneCommand::Close(DIALOG_PANE)),
                    }
                }),
                after: Box::new({
                    let shared = Arc::clone(&shared);
                    move |after, run| shared.once_after(after, run)
                }),
            },
        )));
        host.borrow().set_design(self.design);
        preferences::listen_for_accent_changes(&host);
        let open = |host: &preferences::Shared, section| {
            let host = Rc::downgrade(host);
            Rc::new(move || {
                if let Some(host) = host.upgrade()
                    && let Ok(mut host) = host.try_borrow_mut()
                {
                    host.present(section);
                }
            }) as Rc<dyn Fn()>
        };
        self.add_action(tessera_ui::PREFERENCES_ACTION, open(&host, None));
        for section in SectionId::all().iter().copied() {
            self.add_action(
                &preferences_page_action(section),
                open(&host, Some(section)),
            );
        }
        self.add_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION, {
            let host = Rc::downgrade(&host);
            Rc::new(move || {
                if let Some(host) = host.upgrade()
                    && let Ok(mut host) = host.try_borrow_mut()
                {
                    host.present(Some(SectionId::Session));
                    host.handle_input(
                        tessera_ui::preferences::window_controller::WindowInput::AskIntegrationInstall,
                    );
                }
            })
        });
        self.add_action(tessera_ui::PREFERENCES_RELOADED_ACTION, {
            let host = Rc::downgrade(&host);
            Rc::new(move || {
                if let Some(host) = host.upgrade()
                    && let Ok(mut host) = host.try_borrow_mut()
                {
                    host.session_changed();
                }
            })
        });
        // The daemon thread reports the controls and Escape; this tick, on the same thread,
        // hands them to the page.
        self.every(
            tessera_ui::application::ICED_TICK,
            Box::new(move || {
                let Ok(mut host) = host.try_borrow_mut() else {
                    return true;
                };
                for event in shared.take_events() {
                    match event {
                        shell::PaneEvent::Control(surface_draw::Msg(node, input)) => {
                            host.event(crate::input::to_neutral(&node, input));
                        }
                        shell::PaneEvent::Drop { node, onto } => {
                            host.event(tessera_ui::toolkit::event::UiEvent::Drop { node, onto });
                        }
                        shell::PaneEvent::Hover(node, held) => host.hover(&node, held),
                        shell::PaneEvent::Undo(focus) => host.undo(focus),
                        shell::PaneEvent::Escape => host.escape(),
                        shell::PaneEvent::Chord(stroke) => host.chord(&stroke),
                        shell::PaneEvent::Closed(key) if key == PREFERENCES_PANE => host.closed(),
                        shell::PaneEvent::Closed(key) if key == DIALOG_PANE => host.dialog_closed(),
                        shell::PaneEvent::Closed(_) => {}
                        shell::PaneEvent::Dark(dark) => host.set_dark(dark),
                        shell::PaneEvent::Resized(key, width, height)
                            if key == PREFERENCES_PANE =>
                        {
                            host.resized(width, height);
                        }
                        shell::PaneEvent::Resized(key, width, _) if key == DIALOG_PANE => {
                            host.dialog_resized(width);
                        }
                        shell::PaneEvent::Resized(..) => {}
                    }
                }
                host.tick();
                true
            }),
        );
    }
}

impl TrayHost for IcedRuntime {
    #[cfg(target_os = "linux")]
    fn set_tray_backend(&self, backend: Rc<dyn tessera_ui::tray::TrayProvider>) {
        self.tray.set_tray_backend(backend);
    }

    /// The tray is the platform's: the StatusNotifierItem on Linux, the status item on macOS,
    /// the notification-area icon on Windows. iced draws no tray.
    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        localizer: Arc<tessera_i18n::Localizer>,
        on_action: TrayActionCallback,
        drawn: DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        #[cfg(target_os = "linux")]
        return self
            .tray
            .create_tray(icon, tree, localizer, on_action, drawn);
        #[cfg(not(target_os = "linux"))]
        {
            use tessera_ui::tray::TrayProvider as _;
            tessera_ui::NativeTrayProvider::with_backend(Arc::new(services::platform_tray(&drawn)))
                .spawn(icon, tree, &drawn, localizer, on_action)
        }
    }

    fn create_notifier(
        &self,
        drawn: DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        #[cfg(target_os = "linux")]
        return self.tray.create_notifier(drawn, callback);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = drawn;
            Rc::new(
                tessera_ui::NativeNotificationProvider::with_backend(Arc::new(
                    services::platform_notifier(self.picture_directory.as_deref()),
                ))
                .with_callback(callback),
            )
        }
    }
}

#[cfg(test)]
pub(crate) fn check_card_motion(
    placement: HudPlacement,
    mut render: impl FnMut(&Arc<shell::Shared>) -> (HudView, std::time::Instant),
) {
    use tessera_ui::hud::{Hud, HudNotice};
    let reduced = Rc::new(std::cell::Cell::new(false));
    let mut runtime = IcedRuntime::new(IcedRenderer::Software, placement);
    let source = Rc::clone(&reduced);
    runtime.reduced_motion = Rc::new(move || source.get());
    let hold = Duration::from_secs(8);
    let hud = runtime.create_hud(
        hold,
        Arc::new(tessera_i18n::Localizer::with_locale("en")),
        DrawnValues::DEFAULT,
    );
    hud.place_within(tessera_core::geometry::Rect::new(0, 0, 1024, 768).unwrap());
    let notice = Hud::tree(&HudNotice::told(
        tessera_ui::toolkit::component::Level::Info,
        "Layout",
    ));
    for enabled in [false, true, false] {
        reduced.set(enabled);
        let before = std::time::Instant::now();
        hud.show(&notice);
        let (view, deadline) = render(&runtime.shared);
        assert!((before + hold..=std::time::Instant::now() + hold).contains(&deadline));
        let alpha = crate::hud_draw::card_alpha(&view, Duration::ZERO);
        if enabled {
            assert!((alpha - 1.0).abs() < f32::EPSILON);
        } else {
            assert!(alpha < 1.0);
            let card = DrawnValues::DEFAULT.hud;
            let fade = Duration::from_millis(u64::from(card.fade_in_ms));
            let mut reference = tessera_ui::hud::HudTimeline::new(card, hold);
            reference.trigger();
            reference.advance(fade / 2);
            let midpoint = crate::hud_draw::card_alpha(&view, fade / 2);
            assert!((f64::from(midpoint) - reference.opacity()).abs() <= 1.0 / 255.0);
            assert_eq!(crate::hud_draw::card_alpha(&view, fade), 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both renderers boot a daemon serving the application duties with the placement.
    #[test]
    fn both_renderers_boot_the_daemon_with_the_placement() {
        for renderer in [IcedRenderer::Wgpu, IcedRenderer::Software] {
            let runtime = IcedRuntime::new(renderer, HudPlacement::Surface);
            assert_eq!(runtime.renderer(), renderer);
            assert_eq!(runtime.placement(), HudPlacement::Surface);
            let hud = runtime.create_hud(
                Duration::from_secs(5),
                Arc::new(tessera_i18n::Localizer::with_locale("en")),
                DrawnValues::DEFAULT,
            );
            assert_eq!(hud.placement(), HudPlacement::Surface);
            let _handle = tessera_ui::ApplicationHandle::from_runtime(runtime);
        }
    }

    /// The action of a tray entry that names a page starts the window process on that page; the
    /// plain one names none.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_tray_page_action_starts_the_window_on_its_page() {
        let dir = std::env::temp_dir().join(format!("tessera-tray-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        for (action, spoken) in [
            (
                preferences_page_action(SectionId::Shortcuts),
                "--page shortcuts",
            ),
            (tessera_ui::PREFERENCES_ACTION.to_owned(), ""),
        ] {
            // A pipe: reading it waits for the process that writes.
            let heard = dir.join(&action);
            let made = std::process::Command::new("mkfifo").arg(&heard).status();
            assert!(made.expect("mkfifo runs").success(), "{heard:?}");
            let script = format!("echo \"$@\" > {}", heard.display());
            let runtime = IcedRuntime::new(IcedRenderer::Software, HudPlacement::Surface);
            runtime.add_preferences_actions(crate::process::PreferencesProcess::new(
                "/bin/sh".into(),
                ["-c", &script, "sh"].map(String::from).to_vec(),
            ));
            runtime.activate_action(&action);
            let arguments = std::fs::read_to_string(&heard).expect("the process started");
            assert_eq!(arguments.trim(), spoken, "{action}");
        }
        std::fs::remove_dir_all(&dir).expect("the directory is removed");
    }

    /// The tray's consent action exists where a window of this process can answer it.
    fn integration_action_of_a_runtime(placement: HudPlacement) -> IcedRuntime {
        let runtime = IcedRuntime::new(IcedRenderer::Software, placement);
        runtime.configure_preferences(
            tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en")),
            Rc::new(|| {
                tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"))
            }),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        runtime
    }

    #[test]
    fn the_in_process_window_registers_the_tray_consent_action() {
        let runtime = integration_action_of_a_runtime(HudPlacement::Unsupported);
        assert!(runtime.has_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION));
    }

    /// The layer-shell daemon holds no window: the controller keeps the request for the window
    /// process, so the daemon must not claim the action.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_layer_shell_daemon_registers_no_tray_consent_action() {
        let runtime = integration_action_of_a_runtime(HudPlacement::Surface);
        assert!(!runtime.has_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION));
    }

    /// Shutting the provider down asks the daemon to close every preferences window.
    #[test]
    fn provider_shutdown_closes_every_pane() {
        let runtime = IcedRuntime::new(IcedRenderer::Software, HudPlacement::Unsupported);
        let shared = Arc::clone(&runtime.shared);
        drop(runtime);
        let queued = shared.take_queue();
        assert!(
            queued
                .iter()
                .any(|queued| matches!(queued, shell::Queued::Pane(shell::PaneCommand::CloseAll))),
            "{queued:?}"
        );
    }
}
