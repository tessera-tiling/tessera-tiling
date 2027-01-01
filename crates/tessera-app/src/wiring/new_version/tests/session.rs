// SPDX-License-Identifier: GPL-3.0-or-later
//! The check for a new version in a running session, with a small server on this computer.

use super::*;
use crate::wiring::session_helpers::ISOLATED_FACTORY;
use crate::wiring::{App, Input, StartupEnv, SystemClock, preferences_model};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use tessera_app_test_support::assert_eq;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::about_state::AboutPageState;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::{PreferencesChange, VersionAnswer};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::tray::TrayAction;
use tessera_ui::{OpenError, OpenRequest, OpenTarget, Opener};

/// Serves version 9.0.0: the newest release alone, or the list that a preview reads.
fn release_server() -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let head: Vec<String> = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect();
            let release = serde_json::json!({
                "tag_name": "9.0.0",
                "draft": false,
                "assets": [{ "name": "tessera-9.0.0-linux-x86_64.tar.gz" }],
            });
            let body = if head[0].contains("/latest ") {
                release.to_string()
            } else {
                serde_json::json!([release]).to_string()
            };
            count.fetch_add(1, SeqCst);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (address, asked)
}

/// A session that asks `server` in place of the public list, and remembers its answers in `dir`.
fn start(dir: &Path, server: SocketAddr) -> App {
    let config = dir.join("tessera.yml");
    std::fs::write(&config, "layouts: [tall]\nnotify-new-version: true\n").unwrap();
    let mut env = StartupEnv::hermetic();
    env.platform = Some(Platform::Linux);
    env.update_state = Some(dir.join("update-check.json"));
    env.releases = Some(Arc::new(move |url| {
        let (_, page) = url.rsplit_once('/').expect("the address of a page");
        crate::platform::releases::request(&format!("http://{server}/{page}"), false)
    }));
    App::load_with_registry_and_env(
        config,
        "en",
        &tessera_backend::BackendRegistry::new().register(&ISOLATED_FACTORY),
        Box::new(SystemClock),
        env,
    )
    .expect("the session")
    .0
}

/// Runs the session until the answer of the server is in, and a little longer.
fn notices_of_the_check(app: &mut App) -> Vec<HudNotice> {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut told = app.handle(Input::Tick).feedback;
    while app.updates.pending.is_some() {
        assert!(Instant::now() < deadline, "the check never ended");
        std::thread::yield_now();
        told.extend(app.handle(Input::Tick).feedback);
    }
    for _ in 0..3 {
        told.extend(app.handle(Input::Tick).feedback);
    }
    told.retain(|notice| {
        let first = notice.actions.as_ref().map(|(first, _)| &first.action);
        matches!(first, Some(TrayAction::NewVersionNotes(_)))
    });
    told
}

/// Without a connection nothing is said until the user asks. With one, the new version is told
/// once: a restart keeps the card and tells nothing, even after the next daily check.
#[test]
fn a_new_version_is_told_once_and_its_notes_open_in_the_browser() {
    #[derive(Default)]
    struct Browser(Mutex<Vec<OpenTarget>>);
    impl Opener for Browser {
        fn open(&self, request: OpenRequest) -> Result<(), OpenError> {
            self.0.lock().unwrap().push(request.target);
            Ok(())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let updates = |app: &App| preferences_model(app).general.updates;

    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut offline = start(dir.path(), closed);
    assert!(notices_of_the_check(&mut offline).is_empty());
    assert_eq!(updates(&offline).available, None);
    assert_eq!(updates(&offline).answer, VersionAnswer::None);
    offline
        .handle(Input::Preferences(PreferencesChange::CheckNewVersion))
        .result
        .unwrap();
    assert!(notices_of_the_check(&mut offline).is_empty());
    assert_eq!(updates(&offline).answer, VersionAnswer::Failed);
    drop(offline);

    let (server, asked) = release_server();
    let mut app = start(dir.path(), server);
    let browser = Rc::new(Browser::default());
    app.host.services.opener = browser.clone();
    let told = notices_of_the_check(&mut app);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(updates(&app).available.as_deref(), Some("9.0.0"));

    let notes = OpenTarget::Url(updates(&app).url().expect("the address of the notes"));
    let (button, _) = told[0].actions.clone().expect("the notice has a button");
    assert!(matches!(&button.action, TrayAction::NewVersionNotes(_)));
    app.handle(Input::Tray(button.action)).result.unwrap();
    assert_eq!(*browser.0.lock().unwrap(), std::slice::from_ref(&notes));

    let model = preferences_model(&app);
    let mut page = AboutPageState::new(
        NodeId::root(Surface::Preferences).child("window"),
        Rc::new(move || model.clone()),
        Rc::new(tessera_i18n::Localizer::with_locale("en")),
    );
    let card = page
        .tree()
        .nodes()
        .find(|node| node.id.key("banner") == Some("new-version") && node.kind == NodeKind::Button)
        .expect("the card has the button of the notes")
        .id
        .clone();
    let effects = page.handle_event(&card, Edit::Press).unwrap();
    assert!(matches!(effects.as_slice(), [PageEffect::Open(target)] if *target == notes));
    drop(app);

    let mut restarted = start(dir.path(), server);
    assert!(notices_of_the_check(&mut restarted).is_empty());
    assert_eq!(updates(&restarted).available.as_deref(), Some("9.0.0"));
    assert_eq!(asked.load(SeqCst), 1, "the day is not over");
    drop(restarted);

    let state = dir.path().join("update-check.json");
    let mut memory: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
    memory["checked_at"] = 1.into();
    std::fs::write(&state, memory.to_string()).unwrap();
    let mut next_day = start(dir.path(), server);
    let again = notices_of_the_check(&mut next_day);
    assert_eq!(asked.load(SeqCst), 2, "the next day asks again");
    assert!(again.is_empty(), "{again:?}");
}
