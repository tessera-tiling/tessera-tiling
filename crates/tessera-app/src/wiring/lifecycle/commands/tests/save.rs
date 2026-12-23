// SPDX-License-Identifier: GPL-3.0-or-later
//! What a configuration save writes: in place, atomically, and over an external edit.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tessera_app_test_support::harness::{Factory, Shared, pro};
use tessera_app_test_support::{assert_eq, assert_ne};
use tessera_backend_test_support::FakeClock;
use tessera_config::load_config;
use tessera_core::commands::{Command, REMEMBERED_LAYOUT_SAVE_DELAY};
use tessera_core::layout::LayoutId;

use crate::wiring::{App, BackendRegistry, Input};

const PER_WORKSPACE: &str = "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n";

/// A Pro session over `config_text` on the recording fake backend.
fn session(config_text: &str) -> (tempfile::TempDir, PathBuf, App) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    fs::write(&config, config_text).unwrap();
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(Factory(shared)));
    let registry = BackendRegistry::new().register(factory);
    let (mut session, _) = App::load_with_registry(config.clone(), "en", &registry).unwrap();
    session.with_feature_access(pro());
    (dir, config, session)
}

fn select(session: &mut App, layout: LayoutId) {
    session
        .handle(Input::Command(Command::SelectLayout(layout)))
        .result
        .unwrap();
}

fn assert_no_temporary_files(parent: &Path, expected: &str) {
    let mut names = fs::read_dir(parent)
        .expect("read parent")
        .map(|entry| {
            entry
                .expect("read entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, [expected]);
}

#[test]
fn config_store_save_replaces_existing_file() {
    let (_dir, config, mut session) = session("layouts:\n  - tall\n  - wide\n");
    let previous = fs::read(&config).unwrap();
    select(&mut session, LayoutId::Wide);
    session.save().unwrap();
    let saved = fs::read(&config).unwrap();
    assert_ne!(saved, previous);
    // The file is edited in place, not rewritten: the user's text stays.
    assert!(saved.starts_with(&previous));
    assert_no_temporary_files(config.parent().unwrap(), "tessera.yml");
}

#[cfg(unix)]
#[test]
fn failed_write_keeps_previous_file() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, config, mut session) = session("layouts:\n  - tall\n  - wide\n");
    let dir = config.parent().unwrap().to_owned();
    let previous = fs::read(&config).unwrap();
    select(&mut session, LayoutId::Wide);
    // A read-only directory refuses the staged file the save writes first.
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let blocked = fs::File::create(dir.join("probe")).is_err();
    let result = session.save();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    if !blocked {
        return; // privileged user: the directory cannot be made unwritable
    }
    assert!(result.is_err());
    assert_eq!(fs::read(&config).unwrap(), previous);
    assert_no_temporary_files(&dir, "tessera.yml");
}

/// A file edited in an editor while the controller runs (before any
/// `SIGHUP`) keeps the edit when the controller saves a layout change: the
/// save reads the edited file and writes its own change on top of it.
#[test]
fn an_external_edit_survives_an_internal_save() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let edited = format!(
        "{}window-margin-size: 17\nmy-own-key: kept\n",
        fs::read_to_string(&config).unwrap()
    );
    fs::write(&config, edited).unwrap();

    select(&mut session, LayoutId::Wide);
    session.save().expect("save over the edited file");

    let (saved, _) = load_config(&config).unwrap();
    assert_eq!(saved.window_margin_size, 17, "the external edit was lost");
    assert!(
        saved.extra.contains_key("my-own-key"),
        "the external key was lost"
    );
    assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Wide));
    // The second save finds the file as the first one left it.
    select(&mut session, LayoutId::Tall);
    session.save().expect("save again");
    let (saved, _) = load_config(&config).unwrap();
    assert_eq!(saved.window_margin_size, 17);
    assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Tall));
}

/// An external edit that does not parse is not overwritten: the save is
/// refused with `error-app-config-save` and the file keeps the user's text.
#[test]
fn a_save_over_a_broken_external_edit_is_refused() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    fs::write(&config, "layouts: [tall\n").unwrap();

    let error = session
        .save()
        .expect_err("the save must not overwrite the edit");
    assert_eq!(error.message_id(), crate::message_ids::CONFIG_SAVE);
    let rendered = error.render(&tessera_i18n::Localizer::with_locale("pt-BR"));
    assert!(
        !rendered.contains("cannot parse configuration file"),
        "raw Display leaked into the user-facing error: {rendered}"
    );
    assert_eq!(fs::read_to_string(&config).unwrap(), "layouts: [tall\n");
}

#[test]
fn write_failure_reports_once_across_shortcut_and_scheduled_saves() {
    let (_dir, path, mut app) = session(PER_WORKSPACE);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let toggle = Input::Command(Command::ToggleTiling);
    let handled = app.handle(toggle);
    handled.result.unwrap();
    let reason = |app: &App| {
        crate::wiring::preferences_model(app)
            .debug
            .last_write_failure
    };
    assert!(reason(&app).is_some());
    assert_eq!(handled.feedback.len(), 1);

    app.schedule_save();
    app.flush_scheduled_save(true);
    assert!(app.handle(Input::Tick).feedback.is_empty());
    fs::remove_dir(&path).unwrap();
    app.save().unwrap();
    assert_eq!(reason(&app), None);

    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    app.schedule_save();
    app.flush_scheduled_save(true);
    assert!(reason(&app).is_some());
    assert_eq!(app.handle(Input::Tick).feedback.len(), 1);
}

/// Puts a directory in the place of the file, so no save can replace it.
fn block(config: &Path) {
    fs::remove_file(config).unwrap();
    fs::create_dir(config).unwrap();
}

#[test]
fn a_failed_scheduled_save_of_a_layout_is_reported_once_until_a_save_succeeds() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    let model = |session: &App| crate::wiring::preferences_model(session);
    // The notices from the choice of `layout` up to the save the timer makes of it.
    let choose = |session: &mut App, layout| {
        select(session, layout);
        clock.advance(REMEMBERED_LAYOUT_SAVE_DELAY);
        let ticked = session.handle(Input::Tick);
        ticked.result.unwrap();
        assert_eq!(model(session).selected_layout, layout, "it stays in force");
        let notices = ticked.feedback.into_iter();
        notices.map(|notice| notice.text).collect::<Vec<_>>()
    };
    let not_saved = [format!(
        "{}\n{}",
        session.localizer().text(crate::message_ids::CONFIG_SAVE),
        session.localizer().text("hud-problem-see")
    )];

    block(&config);
    assert_eq!(choose(&mut session, LayoutId::Wide), not_saved);
    let reason = model(&session).debug.last_write_failure;
    assert!(reason.is_some_and(|reason| !reason.is_empty()));
    assert_eq!(choose(&mut session, LayoutId::Tall), Vec::<String>::new());

    fs::remove_dir(&config).unwrap();
    assert_eq!(choose(&mut session, LayoutId::Wide), Vec::<String>::new());
    assert_eq!(model(&session).debug.last_write_failure, None);
    let (saved, _) = load_config(&config).unwrap();
    assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Wide));

    block(&config);
    assert_eq!(choose(&mut session, LayoutId::Tall), not_saved);
}
