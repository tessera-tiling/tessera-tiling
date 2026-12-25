// SPDX-License-Identifier: GPL-3.0-or-later
//! Presentation, HUD and diagnostic reporting for `tessera-app`.

use tessera_backend::{BindingCollision, BindingOwner, hide_serial_numbers};
use tessera_config::ConfigDiagnostic;
use tessera_i18n::{LocaleChoice, Localizer};
use tessera_ui::APP_NAME;
use tessera_ui::hud::{HudMessage, HudNotice};
use tessera_ui::notification::{NotificationError, Notifier};
use tessera_ui::preferences::{ArrangementChoice, scope_output_label};
use tessera_ui::toolkit::component::Level;

use crate::wiring::{Announcement, App};
use crate::{AppError, message_ids};

/// Dispatches feedback messages through the active notification strategy;
/// a notice that names a layout reaches the HUD with it.
pub fn show_feedback(notifier: &Notifier, localizer: &Localizer, messages: Vec<HudNotice>) {
    for message in messages {
        report_delivery(
            localizer,
            notifier.try_notify_content(APP_NAME, &message, localizer),
        );
    }
}

/// Dispatches layout/scope/arrangement announcements through the active notification strategy.
pub fn announce(
    notifier: &Notifier,
    localizer: &Localizer,
    session: &App,
    announcement: Announcement,
) {
    if session.state().presentation_mode {
        return;
    }
    let notice = match announcement {
        Announcement::Layout(layout) => session.layout_notice(layout, localizer),
        Announcement::Scope(output) => {
            let name = match output {
                Some(output) => scope_output_label(localizer, &output),
                None => localizer.text("ui-action-scope-all-outputs"),
            };
            HudNotice::new(HudMessage::ScopeChanged(&name), localizer)
        }
        Announcement::Arrangement(choice) => {
            let name = localizer.text(match choice {
                ArrangementChoice::Shared => "ui-action-arrangement-shared",
                ArrangementChoice::IndependentPerOutput => "ui-action-arrangement-independent",
            });
            HudNotice::new(HudMessage::ArrangementChanged(&name), localizer)
        }
        Announcement::TestNotice => {
            HudNotice::told(Level::Info, localizer.text("ui-test-notification-message"))
        }
    };
    report_delivery(
        localizer,
        notifier.try_notify_content(APP_NAME, &notice, localizer),
    );
}

/// Logs one localized failure at `error` level (shown on stderr by default).
pub fn report(localizer: &Localizer, error: &AppError) {
    tracing::error!(code = %error.message_id(), "{}", error.render(localizer));
}

/// Surfaces a notification delivery outcome as a localized log line.
///
/// A fallback (system channel down but the HUD caught the message) is a
/// `warn`: the user still saw the notification, but the configured channel
/// failed. `Err` is an `error`: nothing reached the user. The error renders
/// through `NotificationError::text` in `localizer`'s language.
pub fn report_delivery(
    localizer: &Localizer,
    result: Result<Option<NotificationError>, NotificationError>,
) {
    match result {
        Ok(None) => {}
        Ok(Some(system_error)) => {
            tracing::warn!(
                code = %system_error.message_id(),
                "{}",
                system_error.text(localizer)
            )
        }
        Err(error) => tracing::error!(code = %error.message_id(), "{}", error.text(localizer)),
    }
}

/// Logs one localized configuration diagnostic at `warn` level, without the serial number of a
/// monitor that its path names and without what [`ConfigDiagnostic::for_log`] hides.
pub fn report_diagnostic(localizer: &Localizer, diagnostic: &ConfigDiagnostic) {
    let diagnostic = diagnostic.for_log();
    tracing::warn!(
        code = %diagnostic.code,
        field = diagnostic.field.as_deref(),
        detail = %hide_serial_numbers(&diagnostic.detail),
        "{}",
        hide_serial_numbers(&diagnostic.text(localizer))
    );
}

/// Warns when `TESSERA_LANG` named a language this release does not ship.
pub fn report_language_override(localizer: &Localizer, choice: &LocaleChoice) {
    if let Some(rejected) = &choice.rejected_override {
        report(
            localizer,
            &AppError::with_detail(message_ids::LANGUAGE_OVERRIDE, rejected),
        );
    }
}

/// Renders a localized diagnostic for a shortcut collision.
pub fn render_shortcut_collision(localizer: &Localizer, collision: &BindingCollision) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("chord", collision.binding.chord.to_string());
    match &collision.owner {
        BindingOwner::Occupied { owner } => {
            args.set("command", owner.as_deref().unwrap_or(""));
        }
        BindingOwner::Unresolved { reason } => {
            args.set("reason", localizer.text(reason.diagnostic_id()));
        }
        BindingOwner::Duplicate | BindingOwner::Grabbed | BindingOwner::System => {}
    }
    localizer.text_with(collision.owner.diagnostic_id(), &args)
}

/// Logs localized shortcut collisions at `warn` level.
pub fn report_shortcut_collisions(localizer: &Localizer, collisions: &[BindingCollision]) {
    for collision in collisions {
        tracing::warn!(
            chord = %collision.binding.chord,
            command = %collision.binding.action.as_str(),
            "{}",
            render_shortcut_collision(localizer, collision)
        );
    }
}
