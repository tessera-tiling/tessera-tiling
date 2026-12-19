// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session does with the MCP listener behind its port: the core build
//! has none and shows an asked-for one as unsupported, an installed one is made
//! for each session and followed by the loop.

use std::cell::RefCell;

use rstest::rstest;
use tessera_app::control::PendingOps;
use tessera_app::runtime::wakeup::WakeUnavailable;
use tessera_app::wiring::preferences_model;
use tessera_app::{Extensions, McpListenerPort, McpUnavailable, NoMcpListener};
use tessera_app_test_support::FakeMcpListener;
use tessera_i18n::Localizer;
use tessera_ui::preferences::McpListenerState;

use super::*;

fn follow(port: &mut dyn McpListenerPort, session: &RefCell<App>) -> usize {
    let mut feedback = Vec::new();
    port.follow(
        session,
        &RefCell::new(PendingOps::default()),
        &Localizer::with_locale("en"),
        &mut feedback,
    );
    feedback.len()
}

#[rstest]
#[case::switched_off(CONFIG.to_owned(), McpListenerState::Stopped, 0)]
#[case::asked_for(format!("{CONFIG}mcp-enabled: true\n"), McpListenerState::NotInBuild, 1)]
fn the_core_build_has_no_listener(
    #[case] config: String,
    #[case] state: McpListenerState,
    #[case] notices: usize,
) {
    let session = RefCell::new(fixture(&config).session);
    let mut port = Extensions::none().mcp_listener(Err(WakeUnavailable::Missing));

    assert_eq!(follow(port.as_mut(), &session), notices);
    assert_eq!(
        preferences_model(&session.borrow()).general.mcp_listener,
        state
    );
}

/// The core build lacks the MCP server on every operating system, so its notice names the
/// build, not a platform.
#[test]
fn the_core_build_notice_says_the_build_lacks_the_server() {
    let session = RefCell::new(fixture(&format!("{CONFIG}mcp-enabled: true\n")).session);
    let mut port = Extensions::none().mcp_listener(Err(WakeUnavailable::Missing));
    let mut feedback = Vec::new();
    port.follow(
        &session,
        &RefCell::new(PendingOps::default()),
        &Localizer::with_locale("en"),
        &mut feedback,
    );

    let [notice] = feedback.as_slice() else {
        panic!("one notice, got {feedback:?}");
    };
    for platform in ["Linux", "macOS", "Windows"] {
        assert!(
            !notice.text.contains(platform),
            "the notice names {platform}: {}",
            notice.text
        );
    }
}

#[test]
fn an_unsupported_listener_is_announced_once() {
    let session = RefCell::new(fixture(&format!("{CONFIG}mcp-enabled: true\n")).session);
    let mut port = NoMcpListener::new(McpUnavailable::Platform);

    assert_eq!(follow(&mut port, &session), 1);
    assert_eq!(follow(&mut port, &session), 0);
}

#[test]
fn an_installed_listener_is_made_with_the_loop_waker_and_followed() {
    let fake = FakeMcpListener::observing(McpListenerState::Running);
    let made = fake.clone();
    let extensions = Extensions::none().with_mcp_listener(move |waker| {
        assert!(matches!(waker, Err(WakeUnavailable::Missing)));
        Box::new(made.clone())
    });
    let session = RefCell::new(fixture(CONFIG).session);
    let pending = RefCell::new(PendingOps::default());

    let mut port = extensions.mcp_listener(Err(WakeUnavailable::Missing));
    follow(port.as_mut(), &session);
    port.run_jobs(&session, &pending);
    port.notify_changes(&session);

    assert_eq!(fake.calls(), ["follow", "run_jobs", "notify_changes"]);
    assert_eq!(
        preferences_model(&session.borrow()).general.mcp_listener,
        McpListenerState::Running
    );
}
