// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, session + AX backend over `MockAxClient`: saving a float rule with "apply now"
//! unchecked leaves the open windows tiled and floats the windows that open later; checked, it
//! floats the open ones too. Real-Mac smokes stay UNRUN.

use std::sync::Arc;

use tessera_app::wiring::{App, Input};
use tessera_backend::{BackendRegistry, WindowId};
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::client::{AxNotification, AxWindowSnapshot};
use tessera_backend_macos::mock::MockAxClient;
use tessera_ui::{PreferencesChange, RuleCondition, RuleEffect};

use macos_ax::{builtin_display, publish_barrier, rect, standard_window};
#[allow(unused_imports)]
use tessera_app_test_support::harness::macos_ax;

const OPEN: [u64; 8] = [4, 5, 6, 7, 8, 9, 10, 11];

fn text_edit(id: u64) -> AxWindowSnapshot {
    standard_window(
        id,
        200,
        ("com.apple.TextEdit", "TextEdit", "TextEdit"),
        format!("d{id}.txt"),
        rect(0, macos_ax::MENU_BAR, 900, 400),
        id == 4,
    )
}

fn factory() -> MacOsAxFactory<MockAxClient> {
    let client = MockAxClient::observable();
    client.set_displays(vec![builtin_display()]);
    for id in OPEN {
        client.add_window(text_edit(id));
    }
    MacOsAxFactory::new(Arc::new(client))
}

fn tick(session: &mut App) {
    session.handle(Input::Tick).result.expect("tick");
}

fn floating(session: &App, id: u64) -> bool {
    session
        .state()
        .window(WindowId::new(id))
        .expect("observed window")
        .is_floating()
}

fn run(apply_now: bool) {
    let factory: &'static MacOsAxFactory<MockAxClient> = Box::leak(Box::new(factory()));
    let client = factory.client().clone();

    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "layouts: [tall]\nfloat-small-windows: false\nfloating:\n  - Ghostty\n",
    )
    .expect("config");
    let registry = BackendRegistry::new().register(factory);
    let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("session");
    session.handle(Input::Start).result.expect("start");
    for _ in 0..3 {
        tick(&mut session);
    }
    assert!(
        OPEN.iter().all(|id| !floating(&session, *id)),
        "tiled before the rule"
    );

    let rule = (
        "com.apple.TextEdit".to_owned(),
        RuleCondition::App,
        RuleEffect::Float,
    );
    let send = |session: &mut App, change| {
        session
            .handle(Input::Preferences(change))
            .result
            .expect("preferences change");
    };
    send(
        &mut session,
        PreferencesChange::AddRule {
            app: rule.0.clone(),
            condition: rule.1.clone(),
            effect: rule.2,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    if apply_now {
        send(
            &mut session,
            PreferencesChange::ApplyRuleToOpenWindows {
                app: rule.0,
                condition: rule.1,
                effect: rule.2,
            },
        );
    }
    for _ in 0..3 {
        // AX tells the session the window changed; it reads every window again. The worker
        // that reads publishes the list before it starts another read, so two reads past
        // `before` mean the first is waiting for the next tick.
        let before = client.windows_calls();
        for id in OPEN {
            client.emit(AxNotification::WindowMetadataChanged(WindowId::new(id)));
        }
        publish_barrier(&client, before, OPEN[0]);
        tick(&mut session);
        for id in OPEN {
            assert_eq!(
                floating(&session, id),
                apply_now,
                "open window {id}, apply_now={apply_now}"
            );
        }
    }

    let before = client.windows_calls();
    client.add_window(text_edit(12));
    client.emit(AxNotification::WindowCreated(WindowId::new(12)));
    publish_barrier(&client, before, OPEN[0]);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        tick(&mut session);
        if session.state().window(WindowId::new(12)).is_some() {
            break;
        }
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        assert!(!left.is_zero(), "window 12 never listed");
        // The worker wakes the loop when it publishes a read.
        let fd = session
            .wake_fd()
            .expect("an observed session has a wake descriptor");
        let timeout = rustix::event::Timespec::try_from(left).expect("timeout");
        let _ = rustix::event::poll(
            &mut [rustix::event::PollFd::new(
                &fd,
                rustix::event::PollFlags::IN,
            )],
            Some(&timeout),
        );
    }
    assert!(
        floating(&session, 12),
        "a window that opens later gets the rule"
    );
}

#[test]
fn saving_a_float_rule_without_apply_now_leaves_open_windows_tiled() {
    run(false);
}

#[test]
fn saving_a_float_rule_with_apply_now_floats_the_open_windows() {
    run(true);
}

#[test]
fn removing_and_undoing_a_floating_rule_restores_its_unknown_fields_and_yaml_style() {
    use tessera_ui::preferences::rule_form;

    struct UndoFactory;
    impl tessera_backend::BackendFactory for UndoFactory {
        fn id(&self) -> tessera_backend::BackendSlug {
            tessera_backend::BackendFactory::id(&factory())
        }
        fn probe(&self) -> tessera_backend::Probe {
            tessera_backend::BackendFactory::probe(&factory())
        }
        fn open(
            &self,
            probe: &tessera_backend::Probe,
        ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError>
        {
            tessera_backend::BackendFactory::open(&factory(), probe)
        }
    }
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    let original = "\
# Keep this document's spelling.
layouts: [tall]
float-small-windows: false
floating:
  - Calculator
  - id: Gimp
    window-titles: ['^Caixa de ferramentas']
    x-future-rule-field: {nested: [one, two]}
x-future-top-level: keep
";
    std::fs::write(&path, original).expect("config");
    let registry = BackendRegistry::new().register(&UndoFactory);
    let (mut session, _) = App::load_with_registry(path.clone(), "en", &registry).expect("session");
    let model = tessera_ui::PreferencesModel::from_config(session.config(), session.localizer());
    let (remove, undo) = rule_form::removal(&model, 1).expect("Gimp rule");
    session
        .handle(Input::Preferences(remove))
        .result
        .expect("remove");
    let removed = std::fs::read_to_string(&path).expect("removed file");
    assert!(!removed.contains("Gimp"));
    assert!(!removed.contains("x-future-rule-field"));
    let model = tessera_ui::PreferencesModel::from_config(session.config(), session.localizer());
    session
        .handle(Input::Preferences(undo.restore(&model)))
        .result
        .expect("undo");
    let restored = std::fs::read_to_string(&path).expect("restored file");
    assert!(
        restored.contains("x-future-rule-field: {nested: [one, two]}"),
        "{restored}"
    );
    assert_eq!(restored, original);
}
