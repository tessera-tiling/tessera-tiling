// SPDX-License-Identifier: GPL-3.0-or-later
//! The card of the real `tessera` binary on a real GNOME Shell leaves the keyboard focus where it
//! is: while it appears, while it stays and after it closes.

use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::common::test_env;
use crate::gnome_drag_retile_live::{assert_fixture_ready, scratch};
use crate::gnome_live::{Client, connect_observer, socket, wait_for, window_titled};
use crate::live_harness::{Controller, tessera};

const CARD: &str = "Tessera HUD";
const CARD_TIME: Duration = Duration::from_millis(1500);

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_leaves_the_focus_where_it_is() {
    if !test_env::require_profile("gnome_card_focus_live", &["gnome-wayland"]) {
        return;
    }
    let (dir, config) = scratch();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        format!(
            "layouts: [tall, wide]\nnotification-style: hud\nhud-duration-ms: {}\n",
            CARD_TIME.as_millis()
        ),
    )
    .unwrap();
    assert_fixture_ready();
    let (mut observer, _) = connect_observer(&socket());
    let titles = ["tessera-card-a", "tessera-card-b", "tessera-card-c"];
    let clients = titles.map(|title| {
        let client = Client::spawn(&[], &dir, title);
        (client, window_titled(&mut observer, title).window)
    });

    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let command = || {
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
    };
    let _controller = Controller(
        command()
            .args(["--autostart", "--tiling-enabled", "--log"])
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the tessera binary starts"),
    );

    // What has the focus and whether the card is there, as the Shell says.
    let mut look = || {
        let card = observer.fetch_inspection().ok()?.windows;
        let card = card
            .into_iter()
            .find(|window| window.title.as_deref() == Some(CARD));
        let active = observer.fetch_snapshot().ok()?.active_window;
        Some((active, card.map(|card| card.frame)))
    };
    let cycle = || {
        command()
            .args(["do", "cycle-layout"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    wait_for("the layout to cycle", || cycle().then_some(()));
    let mut quiet_since = Instant::now();
    let before = wait_for("the first cards to close", || {
        let (active, card) = look()?;
        if card.is_some() {
            quiet_since = Instant::now();
        }
        (quiet_since.elapsed() > Duration::from_secs(2)).then_some(active)
    });
    assert!(
        clients.iter().any(|(_, window)| Some(*window) == before),
        "a test window has the focus: {before:?}"
    );

    assert!(cycle(), "the layout cycles");
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < CARD_TIME * 3 {
        if let Some(now) = look()
            && seen.last().is_none_or(|(_, last)| *last != now)
        {
            seen.push((start.elapsed(), now));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    eprintln!("before {before:?}, then {seen:?}");
    assert!(
        seen.iter().any(|(_, (_, card))| card.is_some()),
        "no card appeared"
    );
    assert!(
        seen.last().is_some_and(|(_, (_, card))| card.is_none()),
        "the card did not close: {seen:?}"
    );
    assert!(
        seen.iter().all(|(_, (active, _))| *active == before),
        "the focus moved from {before:?}: {seen:?}"
    );
}
