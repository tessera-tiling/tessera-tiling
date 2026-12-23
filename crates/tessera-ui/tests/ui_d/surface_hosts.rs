// SPDX-License-Identifier: GPL-3.0-or-later
//! The surface hosts a provider implements (`HudHost`, `TrayHost`): a host that keeps the
//! default hooks never asks the ports the composition root hands over, and a host without a
//! tray or a notification service says so with a typed error, never a silent success.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudMessage, HudNotice};
use tessera_ui::stacking::StackingOutcome;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayError, TrayMenuModel, UnsupportedTrayProvider};
use tessera_ui::{HudHost, NotificationError, TrayHost};
use tessera_ui_test_support::adapters::RecordingStacking;
use tessera_ui_test_support::conformance::NoopRuntime;

fn english() -> Arc<Localizer> {
    Arc::new(Localizer::with_locale("en"))
}

#[test]
fn a_host_that_keeps_the_default_hooks_never_asks_the_stacking_port() {
    let host = NoopRuntime;
    let stacking = Rc::new(RecordingStacking::new(StackingOutcome::Applied));
    host.set_window_stacking(stacking.clone());
    let hud = host.create_hud(Duration::from_millis(10), english(), DrawnValues::DEFAULT);
    hud.show(&tessera_ui::hud::Hud::tree(&HudNotice::new(
        HudMessage::PermissionRevoked,
        &english(),
    )));
    assert_eq!(stacking.calls(), []);
}

#[test]
fn a_host_without_a_tray_refuses_with_the_typed_error() {
    let host = NoopRuntime;
    // The offered tray is ignored by a host that keeps the default.
    host.set_tray_backend(Rc::new(UnsupportedTrayProvider::new("offered")));
    let model = TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Grid]);
    let result = host.create_tray(
        model.icon(),
        &tray_menu(&model),
        english(),
        Arc::new(|_| {}),
        DrawnValues::DEFAULT,
    );
    assert!(matches!(result, Err(TrayError::Unsupported(_))));
}

#[test]
fn a_host_without_a_notification_service_fails_the_delivery() {
    let notice = HudNotice::new(HudMessage::PermissionRevoked, &english());
    assert!(matches!(
        NoopRuntime
            .create_notifier(DrawnValues::DEFAULT, std::sync::Arc::new(|_| {}))
            .try_deliver("Tessera", &notice),
        Err(NotificationError::UnsupportedPlatform)
    ));
}
