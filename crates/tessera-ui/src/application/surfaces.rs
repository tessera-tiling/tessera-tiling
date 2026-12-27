// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces a provider builds: the HUD, the preferences window, the tray and the notifier.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::extension::SectionContribution;
use crate::preferences::{OpenWindows, WindowPicker};
use crate::stacking::{WindowBackground, WindowStacking};
use crate::toolkit::component::Tree;
use crate::toolkit::drawn::DrawnValues;
use crate::tray::{TrayActionCallback, TrayError, TrayHandle, TrayIcon, TrayProvider};
use crate::{ChangeFailure, HudSurface, NotificationStrategy, PreferencesChange, PreferencesModel};

/// Builds the HUD.
pub trait HudHost {
    fn create_panel(&self) -> Option<Box<dyn crate::panel::PanelSurface>> {
        None
    }
    /// Builds the HUD; its texts are worded by `localizer`, and its card is drawn with `drawn`,
    /// the active drawn values the composition root holds.
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: Arc<tessera_i18n::Localizer>,
        drawn: DrawnValues,
    ) -> Box<dyn HudSurface>;
    /// Hands the provider the port that realizes the stacking order declared by its surfaces.
    /// A provider that cannot realize that order itself can request it when a surface is shown.
    fn set_window_stacking(&self, stacking: Rc<dyn WindowStacking>) {
        let _ = stacking;
    }
    /// Hands the provider the port that gives its HUD window an opaque background before it
    /// maps. A provider that cannot guarantee this through its own window lifecycle can request it
    /// through the port.
    fn set_hud_background(&self, background: Rc<dyn WindowBackground>) {
        let _ = background;
    }
}

/// Configures the preferences window.
pub trait PreferencesHost {
    /// Hands the provider the port its links and folder buttons open through.
    /// Call it before [`Self::configure_preferences`]. A provider that opens
    /// nothing keeps this default and ignores the port.
    fn set_opener(&self, opener: Rc<dyn Opener>) {
        let _ = opener;
    }
    /// Hands the provider the pages of the sections the extensions of this build add, which
    /// every Preferences window it opens shows. Call it before [`Self::configure_preferences`].
    /// A provider that opens no Preferences window keeps this default and ignores them.
    fn set_sections(&self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) {
        let _ = sections;
    }
    /// `open_windows` is read each time a rule editor's picker opens, and only then, so the
    /// windows are never part of a snapshot; `click_picker` is the pick by click the
    /// editors offer, if the session can pick.
    fn configure_preferences(
        &self,
        model: PreferencesModel,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    );
}

/// Builds the status-area tray and the notifier.
pub trait TrayHost {
    /// Offers the provider a tray the composition root alone can reach, such as the panel
    /// indicator of a shell extension that no UI library may depend on. [`Self::create_tray`]
    /// spawns it first and falls back on the provider's own tray when it declines with
    /// [`TrayError::Unsupported`]. A provider whose native tray is the only one keeps this
    /// default and ignores the port.
    fn set_tray_backend(&self, backend: Rc<dyn TrayProvider>) {
        let _ = backend;
    }
    /// Builds the status-area tray showing `icon` and the menu `tree`
    /// ([`tray_menu`](crate::toolkit::tray::tray_menu)), its texts worded by
    /// `localizer`; `on_action` receives what the user picks. The provider only chooses the
    /// native control that shows the tray: what the menu holds and what an entry does stay in
    /// `tree` and the callback. `icon` is no menu data, so it is a separate argument.
    /// `drawn` is the active drawn values, the ones the thumbnail of a layout is drawn with.
    /// A session without a tray host is the error, never a silent success.
    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        localizer: Arc<tessera_i18n::Localizer>,
        on_action: TrayActionCallback,
        drawn: DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError>;
    /// Builds the strategy that delivers a notification through the desktop's own service.
    /// The provider only chooses the native mechanism; whether, when and what to deliver stay
    /// with the notifier that holds it. A session without such a service gets a strategy
    /// whose delivery fails, so the notifier falls back on the HUD.
    ///
    /// `drawn` is the active drawn values: the notice's display time is one of them.
    fn create_notifier(
        &self,
        drawn: DrawnValues,
        callback: crate::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy>;
}

/// What the window asks the composition root to open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenRequest {
    /// Folder or web address the user asked to open.
    pub target: OpenTarget,
}

/// A web address or existing directory requested by the UI.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OpenTarget {
    /// Existing configuration file.
    File(std::path::PathBuf),
    /// Existing directory, created by app before opening when needed.
    Folder(std::path::PathBuf),
    /// Address to open in default browser.
    Url(String),
    /// The notices of the third-party code that the installed package ships, or the site page
    /// when the install carries none.
    ThirdPartyLicenses,
}

/// Why an [`Opener`] could not open its target.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// A folder open on a path that exists but is not a directory; `Display` is the
    /// catalog id `error-ui-folder-not-directory`.
    #[error("error-ui-folder-not-directory")]
    NotDirectory,
    /// A filesystem or launcher failure; [`std::io::ErrorKind::Unsupported`] when the
    /// session has no handler at all.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Opens the target the window requests in its desktop default handler.
pub trait Opener: Send + Sync {
    fn open(&self, request: OpenRequest) -> Result<(), OpenError>;
}

/// Why a fatal-start alert could not be shown.
#[derive(Debug, thiserror::Error)]
pub enum FatalAlertError {
    /// The toolkit was called away from its main thread.
    #[error("error-ui-fatal-alert-main-thread")]
    MainThreadUnavailable,
    /// The native alert API failed.
    #[error("error-ui-fatal-alert-failed")]
    Failed,
}

/// Graphical alert tools in fallback order. Stop after the first successful delivery.
pub fn run_freedesktop_fatal_alert(
    mut run: impl FnMut(FreedesktopAlertTool) -> bool,
) -> Result<(), FatalAlertError> {
    use FreedesktopAlertTool::{Kdialog, NotifySend, Zenity};
    [Zenity, Kdialog, NotifySend]
        .into_iter()
        .find(|&tool| run(tool))
        .map_or(Err(FatalAlertError::Failed), |_| Ok(()))
}

/// Which native mechanism to try for a FreeDesktop fatal-start alert.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FreedesktopAlertTool {
    Zenity,
    Kdialog,
    NotifySend,
}

/// Shows a fatal-start alert through a platform mechanism supplied by the composition root.
pub trait FatalAlert {
    fn show_fatal_alert(&self, title: &str, message: &str) -> Result<(), FatalAlertError>;
}

/// The opener of a session that has no handler: every request fails as unsupported.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnsupportedOpener;

impl Opener for UnsupportedOpener {
    fn open(&self, _request: OpenRequest) -> Result<(), OpenError> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported).into())
    }
}

/// The title of an iced pane and its unnamed accessibility root.
pub const ICED_PANE_TITLE: &str = "Tessera";
/// The fixed HUD title also used by iced to find its native card windows.
pub const ICED_HUD_TITLE: &str = "Tessera HUD";
/// The fixed diagnostic for an unavailable WinUI tray.
pub const WINUI_TRAY_UNAVAILABLE: &str = "the WinUI shell cannot run in this session";
/// The fixed diagnostic for a rejected WinUI HUD.
pub const WINUI_HUD_UNAVAILABLE: &str = "the WinUI shell cannot run";
/// The native diagnostic when self-contained WinUI files are missing.
pub const WINUI_RUNTIME_FILES_MISSING: &str = "self-contained runtime files are missing";
/// The native diagnostic when the WinUI framework is not installed.
pub const WINUI_FRAMEWORK_NOT_INSTALLED: &str =
    "the Windows App Runtime framework package is not installed";

#[cfg(test)]
#[test]
fn surface_labels_preserve_fixed_native_text_and_localize_permissions() {
    use tessera_i18n::{Localizer, ids};

    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    for words in [&english, &portuguese] {
        assert_eq!(ICED_PANE_TITLE, words.text(ids::UI_NAV_BRAND));
    }
    assert_eq!(ICED_HUD_TITLE, english.text(ids::HUD_WINDOW_TITLE));
    assert_ne!(ICED_HUD_TITLE, portuguese.text(ids::HUD_WINDOW_TITLE));
    let permission = crate::preferences::pages::permission::GROUP_TITLE;
    assert_eq!(english.text(permission), "Permissions");
    assert_eq!(portuguese.text(permission), "Permissões");
    assert_eq!(
        WINUI_TRAY_UNAVAILABLE,
        "the WinUI shell cannot run in this session"
    );
    assert_eq!(WINUI_HUD_UNAVAILABLE, "the WinUI shell cannot run");
    assert_eq!(
        WINUI_RUNTIME_FILES_MISSING,
        "self-contained runtime files are missing"
    );
    assert_eq!(
        WINUI_FRAMEWORK_NOT_INSTALLED,
        "the Windows App Runtime framework package is not installed"
    );
}
