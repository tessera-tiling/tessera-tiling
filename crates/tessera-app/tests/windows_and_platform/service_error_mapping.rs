// SPDX-License-Identifier: GPL-3.0-or-later
//! The service mechanism fails with a typed error; the command line words it.

use std::path::PathBuf;

use tessera_app::{AppError, message_ids};
use tessera_ui_platform_freedesktop::autostart::ServiceError;

fn mapped(error: ServiceError) -> (tessera_i18n::Message, Option<String>) {
    let error = AppError::from(error);
    (error.message_id(), error.detail().map(str::to_owned))
}

#[test]
fn every_service_failure_maps_to_its_catalog_id_and_detail() {
    let command = message_ids::SERVICE_COMMAND_ERROR;
    assert_eq!(
        mapped(ServiceError::Io("denied".into())),
        (command, Some("denied".into()))
    );
    assert_eq!(
        mapped(ServiceError::Detail("no bus".into())),
        (command, Some("no bus".into()))
    );
    assert_eq!(
        mapped(ServiceError::Path(PathBuf::from("/x/tessera.service"))),
        (command, Some("/x/tessera.service".into()))
    );
    assert_eq!(
        mapped(ServiceError::ExitStatus(Some(3))),
        (message_ids::SERVICE_EXIT_STATUS, Some("3".into()))
    );
    assert_eq!(
        mapped(ServiceError::ExitStatus(None)),
        (message_ids::SERVICE_TERMINATED, None)
    );
    assert_eq!(
        mapped(ServiceError::EntryExec),
        (message_ids::SERVICE_ENTRY_EXEC, None)
    );
    assert_eq!(
        mapped(ServiceError::UnitState("bad".into())),
        (message_ids::SERVICE_UNIT_STATUS, Some("bad".into()))
    );
    assert_eq!(
        mapped(ServiceError::Timeout),
        (message_ids::SERVICE_TIMEOUT, None)
    );
}
