// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening Preferences and carrying its changes and picks between the window and the session.

use super::*;

#[doc(hidden)]
pub type ChangeResponse = (
    Result<(), tessera_ui::ChangeFailure>,
    PreferencesModel,
    OpenWindows,
);

#[derive(Debug)]
pub(crate) struct ChangeRequest {
    pub(crate) change: PreferencesChange,
    pub(crate) reply: std::sync::mpsc::SyncSender<ChangeResponse>,
}

/// Applies one WinUI edit and returns refreshed values to its window.
#[doc(hidden)]
pub fn dispatch_preferences_change(
    change: PreferencesChange,
    on_change: &dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>,
    snapshot: &dyn Fn() -> PreferencesModel,
    open_windows: &dyn Fn() -> OpenWindows,
) -> ChangeResponse {
    let result = on_change(change);
    if let Err(error) = &result {
        tracing::error!(reason = %error, "WinUI preference change failed");
    }
    (result, snapshot(), open_windows())
}

/// What the WinUI window asks of the owner thread, which holds the session and the picker.
#[derive(Debug)]
pub(crate) enum OwnerRequest {
    Change(ChangeRequest),
    /// Start a pick by click; the outcome answers on the channel. A refusal answers as a failed
    /// pick, so the window says why in the editor.
    BeginPick(std::sync::mpsc::SyncSender<ClickPickOutcome>),
    CancelPick,
    /// Open a link or local target through the desktop opener on the owner thread.
    Open(
        tessera_ui::OpenRequest,
        std::sync::mpsc::SyncSender<Result<(), tessera_ui::OpenError>>,
    ),
}

/// Starts the pick on the owner thread: the picker's own completion answers the window.
pub(super) fn begin_pick(
    picker: Option<&dyn WindowPicker>,
    reply: std::sync::mpsc::SyncSender<ClickPickOutcome>,
    locale: &'static str,
) {
    let refusal = match picker {
        None => PickStartError::Unsupported,
        Some(picker) => {
            let done = reply.clone();
            match picker.begin(Box::new(move |outcome| {
                let _ = done.send(outcome);
            })) {
                Ok(()) => return,
                Err(refusal) => refusal,
            }
        }
    };
    let text = refusal.text(&tessera_i18n::Localizer::with_locale(locale));
    let _ = reply.send(ClickPickOutcome::Failed(text));
}

pub(super) fn process_change_request(
    request: ChangeRequest,
    on_change: &dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>,
    snapshot: &dyn Fn() -> PreferencesModel,
    open_windows: &dyn Fn() -> OpenWindows,
) {
    let response = dispatch_preferences_change(request.change, on_change, snapshot, open_windows);
    let _ = request.reply.send(response);
}

#[cfg(windows)]
pub(super) fn open_with_fallback(
    opener: Option<&dyn tessera_ui::Opener>,
    request: tessera_ui::OpenRequest,
) -> Result<(), tessera_ui::OpenError> {
    if let Some(opener) = opener {
        return opener.open(request);
    }
    let url = match request.target {
        tessera_ui::OpenTarget::Url(url) => url,
        tessera_ui::OpenTarget::File(path) | tessera_ui::OpenTarget::Folder(path) => {
            path.to_string_lossy().into_owned()
        }
        tessera_ui::OpenTarget::ThirdPartyLicenses => std::env::current_exe()
            .ok()
            .and_then(|exe| {
                tessera_ui::preferences::third_party_licenses_file(
                    tessera_ui::Platform::Windows,
                    exe.parent()?,
                    |path| path.is_file(),
                )
            })
            .map_or_else(
                || tessera_ui::preferences::LICENSE_URL.to_owned(),
                |file| file.to_string_lossy().into_owned(),
            ),
    };
    let file = windows::core::HSTRING::from(url);
    // SAFETY: `ShellExecuteW` with `open` only reads its string arguments.
    let handle = unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            Some(windows::Win32::Foundation::HWND(std::ptr::null_mut())),
            windows::core::w!("open"),
            &file,
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    if (handle.0 as isize) > 32 {
        Ok(())
    } else {
        Err(tessera_ui::OpenError::Io(std::io::Error::other(
            "ShellExecuteW failed",
        )))
    }
}

pub(super) struct Win32Hold;

impl UiApplicationHold for Win32Hold {}

/// Shows the WinUI 3 Preferences window built from a fresh snapshot, or the one the close box
/// hid. WinUI 3 is the only Preferences window of Windows: a machine without the runtime, or a
/// start that fails, is logged and shown to the user, never answered with another window.
#[cfg(windows)]
pub(super) fn open_preferences(
    snapshot: &dyn Fn() -> PreferencesModel,
    open_windows: &dyn Fn() -> OpenWindows,
    sections: &[std::sync::Arc<dyn tessera_ui::extension::SectionContribution>],
    page: Option<tessera_ui::SectionId>,
    requests: std::sync::mpsc::Sender<OwnerRequest>,
    trigger: tessera_ui::WakeTrigger,
    alert: &dyn tessera_ui::FatalAlert,
) {
    let mut preferences = snapshot();
    // The diagrams and pictures read `model.drawn`, so the system accent reaches them here.
    preferences.drawn = preferences
        .drawn
        .with_accent(tessera_ui_platform_windows::preview_accent());
    let windows = open_windows();
    let localizer = tessera_i18n::Localizer::with_locale(preferences.locale);
    if let Err(error) = crate::platform::open(
        &preferences,
        windows,
        sections.to_vec(),
        page,
        requests,
        trigger,
    ) {
        report_open_failure(&error, &localizer, alert);
    }
}

/// Logs a start that failed and shows it through `alert`.
pub(super) fn report_open_failure(
    error: &tessera_ui_platform_windows::WinUiBootstrapError,
    localizer: &tessera_i18n::Localizer,
    alert: &dyn tessera_ui::FatalAlert,
) {
    tracing::error!(
        reason = error.reason(),
        "the WinUI 3 Preferences window did not open"
    );
    let _ = alert.show_fatal_alert(&localizer.text("ui-nav-brand"), &error.text(localizer));
}
