// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI shell: one reactor application that owns the notification icon, its flyout,
//! the HUD overlay window, and an open slot for provider-declared windows. The icon is what holds
//! the run up while no window is open, so closing a provider
//! window destroys it and the tray's next open shows a new one.
//!
//! Other threads reach the shell through the reactor's remote mailbox: the owner thread
//! publishes the tray content and asks for windows; the shell's own thread draws them. A chosen
//! flyout command runs the action sink once, on the shell thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preview::tiles::menu_thumbnail_plan;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items};
use tessera_ui::tray::TrayIcon;
use tessera_ui::{TrayActionCallback, TrayMenuItem};
use windows_reactor::{
    Application, ApplicationContext, ApplicationView, ApplicationViewContext, Menu, NotifyIcon,
    RemoteSender, ScreenPoint,
};

use super::lifetime;
use crate::hud::BadgeWindow;
use crate::hud::window::{HudInput, HudShow, HudWindow};
use crate::tray::flyout::flyout_menu;
use crate::tray::menu::plan_menu;
use crate::tray::thumbnail::menu_png;
use crate::tray::{fit_tooltip, ico_from_pngs};

/// A closure that declares a provider window on each `Application::view` pass.
pub type WindowDeclarator = Box<dyn Fn(ApplicationView) -> ApplicationView>;

/// A one-shot factory run on the shell thread when opening a provider window.
pub type WindowFactory = Box<dyn FnOnce() -> WindowDeclarator + Send>;

/// What the icon and its flyout show, taken from the tree the application published.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayContent {
    tooltip: String,
    items: Vec<TrayMenuItem>,
    icon: TrayIcon,
    /// The language the tree was worded in, which also words the shortcut hints.
    locale: &'static str,
}

impl TrayContent {
    /// Takes the icon, the tooltip and the entries `tree` declares, worded by `localizer`.
    pub fn from_tree(icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Self {
        Self {
            tooltip: fit_tooltip(&tooltip_text(tree, localizer)),
            items: tray_items(tree, localizer),
            icon,
            locale: localizer.locale(),
        }
    }
}

/// The Tessera mark at each of `tessera_ui::tray::ICON_SIZES`: tiling off, then tiling on.
const TRAY_PNGS: [[&[u8]; tessera_ui::tray::ICON_SIZES.len()]; 2] = [
    [
        include_bytes!("../../../tessera-ui/assets/tray/tessera-tray-disabled-16.png"),
        include_bytes!("../../../tessera-ui/assets/tray/tessera-tray-disabled-24.png"),
        include_bytes!("../../../tessera-ui/assets/tray/tessera-tray-disabled-32.png"),
    ],
    [
        include_bytes!("../../../tessera-ui/assets/tray/tessera-tray-16.png"),
        include_bytes!("../../../tessera-ui/assets/tray/tessera-tray-24.png"),
        include_bytes!("../../../tessera-ui/assets/tray/tessera-tray-32.png"),
    ],
];

/// The folder of the images the reactor takes by path; it goes as the process ends. `None` when it
/// cannot be made.
fn image_dir() -> Option<&'static Path> {
    static DIR: LazyLock<Option<PathBuf>> =
        LazyLock::new(|| tessera_core::process_folders::create("tessera-tray-").ok());
    DIR.as_deref()
}

/// The `.ico` files of the two icon states, written once in [`image_dir`]: the reactor
/// takes an icon by path. `None` when the files cannot be written.
fn icon_file(icon: TrayIcon) -> Option<&'static PathBuf> {
    static FILES: LazyLock<Option<[PathBuf; 2]>> = LazyLock::new(|| {
        let dir = image_dir()?;
        let write = |name: &str, pngs: &[&[u8]; tessera_ui::tray::ICON_SIZES.len()]| {
            let images: Vec<(u8, &[u8])> = tessera_ui::tray::ICON_SIZES
                .iter()
                .zip(pngs)
                .map(|(side, png)| (u8::try_from(*side).unwrap_or(0), *png))
                .collect();
            let path = dir.join(name);
            std::fs::write(&path, ico_from_pngs(&images)).ok()?;
            Some(path)
        };
        Some([
            write("tessera-disabled.ico", &TRAY_PNGS[0])?,
            write("tessera-enabled.ico", &TRAY_PNGS[1])?,
        ])
    });
    let files = FILES.as_ref()?;
    Some(match icon {
        TrayIcon::Disabled => &files[0],
        TrayIcon::Enabled => &files[1],
    })
}

/// What other threads tell the shell.
pub(super) enum Message {
    /// The tray content changed: draw it again.
    Refresh,
    /// The shell's own icon was activated at this screen point.
    Activate(ScreenPoint),
    /// Show a provider-declared window under `key`.
    OpenWindow {
        key: &'static str,
        prepare: WindowFactory,
    },
    /// Show this HUD card.
    Hud(HudInput),
    RefreshHud(HudInput, std::sync::Arc<std::sync::atomic::AtomicU64>, u64),
    /// Take the HUD card down.
    HideHud,
    /// The tray is gone: end the run.
    Exit,
}

struct Shell {
    content: Mutex<Option<TrayContent>>,
    on_action: Mutex<Option<TrayActionCallback>>,
    remote: Mutex<Option<RemoteSender<Message>>>,
}

static SHELL: Shell = Shell {
    content: Mutex::new(None),
    on_action: Mutex::new(None),
    remote: Mutex::new(None),
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Where chosen flyout commands go.
pub fn set_action_sink(on_action: TrayActionCallback) {
    *lock(&SHELL.on_action) = Some(on_action);
}

/// Replaces what the icon shows and starts the run when it is not up. False when the run
/// cannot start.
pub fn publish(content: TrayContent) -> bool {
    *lock(&SHELL.content) = Some(content);
    if !super::start_shell() {
        return false;
    }
    send(Message::Refresh);
    true
}

/// Shows a HUD card, starting the run when it is not up.
pub(crate) fn show_hud(card: HudShow) -> bool {
    if !super::start_shell() {
        return false;
    }
    send_when_up(Message::Hud(HudInput(Some(std::sync::Arc::new(card)))))
}

pub(crate) fn refresh_hud(
    card: HudShow,
    generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    revision: u64,
) {
    send(Message::RefreshHud(
        HudInput(Some(std::sync::Arc::new(card))),
        generation,
        revision,
    ));
}

/// Takes the HUD card down.
pub fn hide_hud() {
    send(Message::HideHud);
}

/// Ends the run, with its icon and windows. False when no shell run is up.
pub fn remove() -> bool {
    *lock(&SHELL.content) = None;
    // A run still starting has no mailbox yet: its exit waits for it instead of being lost.
    super::STARTED.load(std::sync::atomic::Ordering::SeqCst) && send_when_up(Message::Exit)
}

/// The run ended: its mailbox is gone, so a later send finds no one instead of a dead queue.
pub(super) fn clear_remote() {
    *lock(&SHELL.remote) = None;
}

/// Whether the shell mailbox is live and ready to accept messages.
pub(super) fn has_remote() -> bool {
    lock(&SHELL.remote).is_some()
}

/// Queues a provider window declaration and show request on the live shell mailbox.
pub(super) fn open_window(key: &'static str, prepare: WindowFactory) -> bool {
    send(Message::OpenWindow { key, prepare })
}

/// Queues `message` once the shell's mailbox is up: a run started a moment ago has none yet.
fn send_when_up(message: Message) -> bool {
    let remote = tessera_ui::application::SHELL_READY_WAIT
        .until(|| lock(&SHELL.remote).clone(), std::thread::sleep);
    remote.is_some_and(|remote| remote.send(message))
}

/// Queues `message` for the shell; false while its mailbox is not up yet or it is full.
fn send(message: Message) -> bool {
    lock(&SHELL.remote)
        .as_ref()
        .is_some_and(|remote| remote.send(message))
}

/// The flyout `content` declares: the command ids are positions in the plan's action list.
fn menu_of(content: &TrayContent) -> Menu {
    let mut actions = Vec::new();
    let localizer = Localizer::with_locale(content.locale);
    let plan = plan_menu(
        &content.items,
        &mut actions,
        &localizer,
        &crate::tray::system_key_name,
    );
    flyout_menu(
        &plan,
        actions,
        |action| {
            let sink = lock(&SHELL.on_action).clone();
            if let Some(sink) = sink {
                sink(action);
            }
        },
        &thumbnail_uri,
    )
}

/// What the thumbnails are drawn with.
static DRAWN: Mutex<DrawnValues> = Mutex::new(DrawnValues::DEFAULT);

/// Sets the values the thumbnails are drawn with.
pub fn set_drawn(drawn: DrawnValues) {
    *lock(&DRAWN) = drawn;
}
pub(crate) fn drawn() -> DrawnValues {
    *lock(&DRAWN)
}

/// The `file:` URI of the thumbnail of `layout`, written once per look and scale under the temp
/// directory: the flyout item takes an image by URI.
fn thumbnail_uri(layout: LayoutId) -> Option<String> {
    static WRITTEN: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let drawn = *lock(&DRAWN);
    let plan = menu_thumbnail_plan(layout, &drawn)?;
    // SAFETY: no input; reads the system DPI.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
    let scale = dpi as f32 / 96.0;
    let key = format!("{layout:?}-{dpi}-{:?}", plan.accent);
    if let Some((_, uri)) = lock(&WRITTEN).iter().find(|(known, _)| *known == key) {
        return Some(uri.clone());
    }
    let png = menu_png(&plan, scale)?;
    let dir = image_dir()?;
    let name = format!("layout-{}.png", lock(&WRITTEN).len());
    let path = dir.join(name);
    std::fs::write(&path, png).ok()?;
    let uri = format!("file:///{}", path.display().to_string().replace('\\', "/"));
    lock(&WRITTEN).push((key, uri.clone()));
    Some(uri)
}

/// The reactor application of the shell.
pub(super) struct ShellApp {
    windows: BTreeMap<&'static str, WindowDeclarator>,
    hud: Option<HudInput>,
}

impl Application for ShellApp {
    type Input = ();
    type Message = Message;

    fn create(_: &(), context: &ApplicationContext<Self>) -> Self {
        let remote = context.remote();
        let has_icon = lock(&SHELL.content).is_some();
        // Without an icon the preferences window is all that holds the run: it hides on close.
        lifetime::set(has_icon);
        // Content published before the mailbox existed is read by the first render; this
        // refresh covers a publish that landed between that render and the mailbox.
        let _ = remote.send(Message::Refresh);
        *lock(&SHELL.remote) = Some(remote);
        Self {
            windows: BTreeMap::new(),
            hud: None,
        }
    }

    /// The run lasts until the tray goes: the HUD and registered provider windows come and go.
    fn keep_alive(&self) -> bool {
        true
    }

    fn update(&mut self, message: Message, context: &ApplicationContext<Self>) {
        match message {
            Message::Refresh => {}
            Message::Activate(point) => {
                let content = lock(&SHELL.content).clone();
                if let Some(content) = content {
                    context.show_menu(point, menu_of(&content));
                }
            }
            Message::OpenWindow { key, prepare } => {
                self.windows.insert(key, prepare());
                context.show_window(key);
            }
            Message::Hud(card) => {
                self.hud = Some(card);
                context.show_window(HUD);
                context.show_window(HUD_BADGE);
            }
            Message::RefreshHud(card, generation, revision) => {
                let current = self.hud.as_ref().and_then(|input| input.0.as_ref());
                let replacement = card.0.as_ref();
                if generation.load(std::sync::atomic::Ordering::Acquire) == revision
                    && current.zip(replacement).is_some_and(|(old, new)| {
                        old.seq == new.seq
                            && new
                                .deadline
                                .is_none_or(|deadline| deadline > std::time::Instant::now())
                    })
                {
                    self.hud = Some(card);
                }
            }
            Message::HideHud => self.hud = None,
            Message::Exit => context.exit(),
        }
    }

    fn view(&self, _: &(), context: &ApplicationViewContext<Self>) -> ApplicationView {
        let mut view = ApplicationView::new();
        for declare in self.windows.values() {
            view = declare(view);
        }
        // Declared always: a declaration alone opens nothing, and `show_window` of an
        // undeclared key is an error when a card and its removal land in one batch.
        view = view.window::<HudWindow>(HUD, self.hud.clone().unwrap_or(HudInput(None)));
        view = view.window::<BadgeWindow>(HUD_BADGE, self.hud.clone().unwrap_or(HudInput(None)));
        let content = lock(&SHELL.content).clone();
        if content.is_some()
            && icon_file(content.as_ref().map_or(TrayIcon::Disabled, |c| c.icon)).is_none()
        {
            tracing::warn!("the tray icon files could not be written: no icon is declared");
        }
        if let Some(content) = content
            && let Some(path) = icon_file(content.icon)
        {
            tracing::debug!(?path, "tray icon declared");
            let menu = menu_of(&content);
            view = view.notify_icon(
                "tray",
                NotifyIcon::new(path)
                    .tooltip(content.tooltip)
                    .on_activate(context.callback(Message::Activate))
                    .menu(menu),
            );
        }
        view
    }
}

const HUD: &str = "hud";
const HUD_BADGE: &str = "hud-badge";

/// Whether the shell run is down for good: it failed to start.
pub(super) static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
        ReleaseDC,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetIconInfo, HICON, ICONINFO, IMAGE_ICON, LR_LOADFROMFILE, LoadImageW,
    };
    use windows::core::HSTRING;

    /// The BGRA pixels Windows draws from the icon file at `path`, loaded as the reactor loads it.
    fn drawn_by_windows(path: &Path, side: i32) -> Vec<[u8; 4]> {
        let mut pixels = vec![[0u8; 4]; (side * side) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let name = HSTRING::from(path);
        // SAFETY: the icon, its two bitmaps and the screen context are live until they are freed
        // here, and `pixels` holds the `side` rows of 32-bit pixels that `info` asks for.
        let rows = unsafe {
            let icon = LoadImageW(None, &name, IMAGE_ICON, side, side, LR_LOADFROMFILE)
                .expect("Windows loads the icon file");
            let icon = HICON(icon.0);
            let mut parts = ICONINFO::default();
            GetIconInfo(icon, &raw mut parts).expect("the parts of the icon");
            let screen = GetDC(None);
            let rows = GetDIBits(
                screen,
                parts.hbmColor,
                0,
                side as u32,
                Some(pixels.as_mut_ptr().cast()),
                &raw mut info,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, screen);
            let _ = DeleteObject(parts.hbmColor.into());
            let _ = DeleteObject(parts.hbmMask.into());
            DestroyIcon(icon).expect("the icon is freed");
            rows
        };
        assert_eq!(rows, side, "every row of the icon is read");
        pixels
    }

    fn approved(png: &[u8]) -> Vec<[u8; 4]> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().expect("a PNG");
        let mut rgba = vec![0; reader.output_buffer_size().expect("a small image")];
        let frame = reader.next_frame(&mut rgba).expect("one image");
        assert_eq!(frame.color_type, png::ColorType::Rgba);
        rgba.as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| [b, g, r, a])
            .collect()
    }

    #[test]
    fn each_tray_state_loads_its_own_approved_mark_at_every_size() {
        for (index, side) in tessera_ui::tray::ICON_SIZES.into_iter().enumerate() {
            let [off, on] = [TrayIcon::Disabled, TrayIcon::Enabled]
                .map(|state| icon_file(state).expect("the icon files are written"))
                .map(|path| drawn_by_windows(path, side as i32));
            assert_ne!(off, on, "{side} px: the states look the same");
            for (state, drawn, png) in [
                ("off", &off, TRAY_PNGS[0][index]),
                ("on", &on, TRAY_PNGS[1][index]),
            ] {
                let approved = approved(png);
                assert_eq!(drawn.len(), approved.len(), "{state} {side} px");
                for (at, (drawn, approved)) in drawn.iter().zip(&approved).enumerate() {
                    // The colour of a pixel that is not seen is of no account.
                    if approved[3] == 0 {
                        assert_eq!(drawn[3], 0, "{state} {side} px, pixel {at}");
                    } else {
                        assert_eq!(drawn, approved, "{state} {side} px, pixel {at}");
                    }
                }
            }
        }
    }
}
