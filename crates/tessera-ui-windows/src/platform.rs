// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 FFI module of the Windows provider: mounts `PreferencesWindow` inside the shared
//! shell application of `tessera-ui-platform-windows`, bridges the colour scheme and binds the
//! native window frame.
//!
//! Shared Windows OS services (tray, notifications, autostart, HUD, runtime, clipboard,
//! single-instance mutex, fatal alert, GDI, appearance) live in `tessera-ui-platform-windows`.

pub(crate) mod accent;
pub(crate) mod folder;
pub(crate) mod theme;
#[doc(hidden)]
pub use theme::notice_test_scheme;
pub(crate) mod window;

use std::sync::mpsc::Sender;

use tessera_i18n::Localizer;
use tessera_ui::WakeTrigger;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui_platform_windows::WinUiBootstrapError;

use crate::OwnerRequest;
use crate::preferences::window::OwnerChannel;

/// The `ui-style` value that asks for this window. The core names the look,
/// and this library opens the preferences window in WinUI 3.
pub const STYLE: &str = "winui";

const PREFERENCES: &str = "preferences";

/// Opens the preferences window the tray's action asks for: shows the one the
/// close box hid when this process already runs it, else starts the shell run once on
/// its own thread and returns as the window is on its way up.
///
/// `page` is the section the window turns to, whether it starts now or is already up.
pub(crate) fn open(
    model: &PreferencesModel,
    open_windows: OpenWindows,
    sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    page: SectionId,
    requests: Sender<OwnerRequest>,
    trigger: WakeTrigger,
) -> Result<(), WinUiBootstrapError> {
    let welcome = model.welcome.is_some();
    let key = if welcome { "welcome" } else { PREFERENCES };
    let model = model.clone();
    let channel = OwnerChannel::new(requests, trigger);
    tessera_ui_platform_windows::shell::open_window(
        key,
        Box::new(move || {
            if crate::preferences::window::mounted(welcome) {
                crate::preferences::window::request_open(
                    page,
                    model.clone(),
                    open_windows.clone(),
                    channel.clone(),
                );
            }
            let init =
                crate::preferences::window::WinUiInit::new(model, open_windows, channel, page)
                    .with_sections(sections);
            Box::new(move |view| {
                view.window::<crate::preferences::window::PreferencesWindow>(key, init.clone())
            })
        }),
    )
}
/// The same inspectable preferences component as `open_trees`, for a recording host.
#[doc(hidden)]
pub fn recorded_tree(tree: tessera_ui::toolkit::component::Tree) -> windows_reactor::View {
    recorded_tree_in(tree, &Localizer::with_locale("en"))
}

/// The same in the language and reading direction of `localizer`.
pub(crate) fn recorded_tree_in(
    tree: tessera_ui::toolkit::component::Tree,
    localizer: &Localizer,
) -> windows_reactor::View {
    use crate::preferences::window::{PreferencesWindow, WinUiInit};
    let (channel, _owner) = OwnerChannel::detached();
    let model = PreferencesModel::new(localizer);
    windows_reactor::View::component::<PreferencesWindow>(
        WinUiInit::new(
            model,
            OpenWindows::Unsupported,
            channel,
            SectionId::Application,
        )
        .with_trees(vec![tree]),
    )
}
#[cfg(debug_assertions)]
pub(crate) const PICTURE_TEST_WAKE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x347;

#[cfg(debug_assertions)]
static PICTURE_TEST_TIME: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(u64::MAX);

#[cfg(debug_assertions)]
pub(crate) fn picture_test_time() -> Option<u64> {
    let value = PICTURE_TEST_TIME.load(std::sync::atomic::Ordering::SeqCst);
    (value != u64::MAX).then_some(value)
}

/// Drive a realized picture with a deterministic clock in a native conformance test.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn set_picture_time_for_native_test(
    window: Option<windows::Win32::Foundation::HWND>,
    time_ms: Option<u64>,
) -> windows::core::Result<()> {
    PICTURE_TEST_TIME.store(
        time_ms.unwrap_or(u64::MAX),
        std::sync::atomic::Ordering::SeqCst,
    );
    if let Some(window) = window {
        // SAFETY: the native test supplies its live, process-owned window.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(window),
                PICTURE_TEST_WAKE,
                Default::default(),
                Default::default(),
            )
        }?;
    }
    Ok(())
}

/// Realizes a picture using the same painter as the preferences window.
#[doc(hidden)]
pub fn recorded_picture(
    node: &tessera_ui::toolkit::component::TreeNode,
    drawn: tessera_ui::toolkit::drawn::DrawnValues,
    dark: bool,
    size: (f64, f64),
) -> windows_reactor::View {
    recorded_picture_with_motion(node, drawn, dark, size, true)
}

#[doc(hidden)]
pub fn recorded_picture_with_motion(
    node: &tessera_ui::toolkit::component::TreeNode,
    drawn: tessera_ui::toolkit::drawn::DrawnValues,
    dark: bool,
    size: (f64, f64),
    reduced: bool,
) -> windows_reactor::View {
    crate::peers::tree::picture_with(
        node,
        "",
        &Localizer::with_locale("en"),
        false,
        drawn,
        tessera_ui::preview::artwork::PictureContext {
            dark,
            high_contrast: false,
            size,
            playback: tessera_ui::preview::artwork::Playback::Still,
        },
        reduced,
    )
    .expect("the neutral picture exists")
}

/// Resolve a declared colour against the same system contrast settings as the painter.
#[doc(hidden)]
pub fn recorded_ink(
    spec: tessera_ui::toolkit::names::ColorSpec,
    dark: bool,
) -> windows_reactor::Color {
    crate::peers::tree::ink(spec, dark)
}

/// Opens the preferences window painting `trees` directly with node automation IDs exposed,
/// bypassing the normal section chrome. Returns the [`DetachedOwner`](crate::preferences::window::DetachedOwner)
/// guard that keeps the window's owner channel open while the caller inspects the live UIA tree.
#[doc(hidden)]
pub fn open_trees(
    model: &PreferencesModel,
    trees: Vec<tessera_ui::toolkit::component::Tree>,
) -> Result<crate::preferences::window::DetachedOwner, WinUiBootstrapError> {
    let model = model.clone();
    let (channel, owner) = OwnerChannel::detached();
    let init = crate::preferences::window::WinUiInit::new(
        model,
        OpenWindows::Unsupported,
        channel,
        SectionId::Application,
    )
    .with_trees(trees);
    tessera_ui_platform_windows::shell::open_window(
        PREFERENCES,
        Box::new(move || {
            let init = init.clone();
            Box::new(move |view| {
                view.window::<crate::preferences::window::PreferencesWindow>(
                    PREFERENCES,
                    init.clone(),
                )
            })
        }),
    )?;
    Ok(owner)
}

/// Asks the open window's controller `request` as one of its controls does, the focus going
/// back to `focus_return` once it is answered. Nothing happens while no window runs.
#[doc(hidden)]
pub fn ask_from(
    request: tessera_ui::preferences::pages::dialogs::DialogRequest,
    focus_return: Option<tessera_ui::toolkit::id::NodeId>,
) {
    crate::preferences::window::request_ask_from(request, focus_return);
}

/// A reload of the configuration (`tessera service reload`) replaced the model: a window the
/// run already started reads it on its page, with no raise and no new window. Nothing happens
/// before the first open.
pub(crate) fn reload(
    model: &PreferencesModel,
    open_windows: OpenWindows,
    requests: Sender<OwnerRequest>,
    trigger: WakeTrigger,
) {
    if crate::preferences::window::is_live() || crate::preferences::window::mounted(true) {
        crate::preferences::window::request_reload(
            model.clone(),
            open_windows,
            OwnerChannel::new(requests, trigger),
        );
    }
}

/// Hands an open window the session as it is now, for a shown page that follows it.
pub(crate) fn follow(
    model: &PreferencesModel,
    open_windows: OpenWindows,
    requests: Sender<OwnerRequest>,
    trigger: WakeTrigger,
) {
    if crate::preferences::window::is_live() || crate::preferences::window::mounted(true) {
        crate::preferences::window::request_follow(
            model.clone(),
            open_windows,
            OwnerChannel::new(requests, trigger),
        );
    }
}

/// Shows the core's `question` as a modal WinUI 3 `ContentDialog` over the preferences window
/// (which comes up if it is not running) and waits for the answer: the node of the button pressed;
/// the cancel button for the close button and Escape. The caller's loop waits meanwhile, as it
/// did for the system dialog this replaces.
pub(crate) fn ask(
    localizer: &Localizer,
    model: &PreferencesModel,
    open_windows: OpenWindows,
    sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    requests: Sender<OwnerRequest>,
    trigger: WakeTrigger,
    question: &tessera_ui::toolkit::component::TreeNode,
) -> Result<tessera_ui::toolkit::id::NodeId, WinUiBootstrapError> {
    let question = crate::preferences::window::ConfirmDialog::of(question, localizer)
        .ok_or_else(|| WinUiBootstrapError::Run("not a question".to_owned()))?;
    let answer = crate::preferences::window::ask(question);
    let mut page_model = model.clone();
    page_model.welcome = None;
    open(
        &page_model,
        open_windows,
        sections,
        SectionId::Application,
        requests,
        trigger,
    )?;
    // A question nobody can answer (the window never showed it) ends as an error, not a hang.
    let deadline = std::time::Instant::now() + tessera_ui::application::MODAL_ANSWER_LIMIT;
    loop {
        match answer.recv_timeout(tessera_ui::application::MODAL_FAILURE_POLL) {
            Ok(node) => return Ok(node),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if std::time::Instant::now() >= deadline {
                    return Err(WinUiBootstrapError::Run(
                        "the question was not answered in time".to_owned(),
                    ));
                }
                if let Some(failure) = tessera_ui_platform_windows::shell::take_first_failure() {
                    return Err(failure);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(WinUiBootstrapError::Run(
                    "the question was dropped".to_owned(),
                ));
            }
        }
    }
}
