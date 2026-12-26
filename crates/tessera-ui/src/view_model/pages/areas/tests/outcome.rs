// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::AreaMoveOutcome;

#[test]
fn message_id_follows_moved_and_failed() {
    let id = |moved, failed| {
        AreaMoveOutcome {
            moved,
            failed,
            destination: 0,
            app: None,
            reason: None,
        }
        .message_id()
    };
    assert_eq!(id(2, 0), tessera_i18n::ids::UI_AREAS_MOVED);
    assert_eq!(id(0, 0), tessera_i18n::ids::UI_AREAS_MOVED);
    assert_eq!(id(0, 3), tessera_i18n::ids::UI_AREAS_MOVE_FAILED);
    assert_eq!(id(1, 1), tessera_i18n::ids::UI_AREAS_MOVED_PARTIAL);
}
