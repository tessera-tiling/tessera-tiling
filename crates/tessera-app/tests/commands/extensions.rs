// SPDX-License-Identifier: GPL-3.0-or-later
//! What the extensions of a build change: the commands it runs, the gate it asks,
//! the services it starts and the subcommands it adds.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_app_test_support::extension::{EchoSubcommand, FakeHandler, FakeService, RefusingGate};
use tessera_app_test_support::{ISOLATED_FACTORY, assert_eq};
use tessera_backend::BackendRegistry;
use tessera_core::Command;
use tessera_i18n::ids;

fn session(extensions: Extensions) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n  - wide\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (mut app, _) = App::load_with_registry_and_env(
        path,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            extensions,
            ..StartupEnv::hermetic()
        },
    )
    .expect("isolated session");
    app.handle(Input::Tick).result.expect("tick");
    (dir, app)
}

fn refusal(app: &mut App, command: Command) -> Option<tessera_i18n::Message> {
    app.handle(Input::Command(command))
        .result
        .err()
        .map(|error| error.message_id())
}

#[test]
fn the_core_build_refuses_an_extension_command_it_has_no_handler_for() {
    let (_dir, mut app) = session(Extensions::none());
    assert_eq!(
        refusal(&mut app, Command::SavePreset("work".into())),
        Some(ids::ERROR_COMMAND_UNAVAILABLE)
    );
    assert_eq!(refusal(&mut app, Command::ToggleFocusFollowsMouse), None);
}

#[test]
fn a_handler_takes_the_extension_commands_it_claims() {
    let save = Command::SavePreset("work".into());
    let extensions = Extensions::none().with_handler(FakeHandler(vec![save.clone()]));
    let (_dir, mut app) = session(extensions);
    assert_eq!(refusal(&mut app, save), None);
    assert_eq!(
        refusal(&mut app, Command::ApplyPreset("work".into())),
        Some(ids::ERROR_COMMAND_UNAVAILABLE)
    );
}

#[test]
fn the_extension_gate_refuses_with_its_own_message() {
    let extensions = Extensions::none().with_gate(RefusingGate("error-app-command"));
    let (_dir, mut app) = session(extensions);
    assert_eq!(
        refusal(&mut app, Command::ToggleFocusFollowsMouse),
        Some(ids::ERROR_APP_COMMAND)
    );
}

fn service(name: &'static str, log: &Rc<RefCell<Vec<String>>>, fails: bool) -> FakeService {
    FakeService {
        name,
        log: Rc::clone(log),
        failure: fails.then_some(ids::ERROR_APP_COMMAND),
    }
}

#[test]
fn services_start_in_order_around_the_run_and_stop_in_reverse() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let extensions = Extensions::none()
        .with_service(service("a", &log, false))
        .with_service(service("b", &log, false));
    let served = extensions.serve(|| log.borrow_mut().push("run".to_owned()));
    assert_eq!(served.is_ok(), true);
    assert_eq!(
        *log.borrow(),
        ["start a", "start b", "run", "stop b", "stop a"]
    );
}

#[test]
fn a_service_that_fails_to_start_stops_the_started_ones_and_skips_the_run() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let extensions = Extensions::none()
        .with_service(service("a", &log, false))
        .with_service(service("b", &log, true))
        .with_service(service("c", &log, false));
    let served = extensions.serve(|| log.borrow_mut().push("run".to_owned()));
    assert_eq!(
        served.map_err(|error| error.message_id()),
        Err(ids::ERROR_APP_COMMAND)
    );
    assert_eq!(*log.borrow(), ["start a", "start b", "stop a"]);
}

#[test]
fn a_contributed_subcommand_is_found_by_its_name() {
    let extensions = Extensions::none().with_subcommand(EchoSubcommand("echo"));
    assert_eq!(Extensions::none().subcommand("echo").is_none(), true);
    let mut out = Vec::new();
    extensions
        .subcommand("echo")
        .expect("the contributed subcommand")
        .run(&["one".to_owned(), "two".to_owned()], &mut out)
        .expect("echo runs");
    assert_eq!(String::from_utf8(out).unwrap(), "one\ntwo\n");
}
