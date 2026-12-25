// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME panel indicator end to end, without a Shell: the UI service composes the payload,
//! the composition root's adapter hands the bytes to the backend's real client, and a fake
//! extension on a unix socket draws, confirms and reports the entry the user picks.

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tessera_app::platform::gnome::GnomeShellIndicator;
use tessera_backend::registry::BackendFactory;
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector};
use tessera_backend_gnome::doubles::fake_shell::Dir;
use tessera_backend_gnome::doubles::indicator_shell::IndicatorShell;
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::extension_policy;
use tessera_backend_gnome::transport::{PeerCredentials, PeerVerifier};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{ShellIndicatorChannel, TrayAction, TrayMenuModel};

const UID: u32 = 1000;

struct SameUid;

impl PeerVerifier for SameUid {
    fn verify(
        &self,
        _stream: &UnixStream,
        _expected_uid: u32,
    ) -> Result<PeerCredentials, GnomeIpcError> {
        Ok(PeerCredentials {
            uid: UID,
            pid: Some(1234),
            gid: Some(1000),
        })
    }
}

/// The channel hands the UI service the limits of `tessera-backend`, which the shipped
/// extension enforces on receipt.
#[test]
fn the_channel_reports_the_backend_limits_the_extension_enforces() {
    let channel = GnomeShellIndicator::new(GnomeWaylandAdapter::new().client());
    let limits = channel.limits();
    assert_eq!(
        limits.max_items,
        tessera_backend::limits::MAX_INDICATOR_ITEMS
    );
    assert_eq!(
        limits.max_depth,
        tessera_backend::limits::MAX_INDICATOR_DEPTH
    );
    assert_eq!(limits.max_text, tessera_backend::limits::MAX_INDICATOR_TEXT);
    assert_eq!(
        limits.image_width,
        tessera_backend::limits::INDICATOR_IMAGE_WIDTH
    );
    assert_eq!(
        limits.image_height,
        tessera_backend::limits::INDICATOR_IMAGE_HEIGHT
    );
    let policy = &extension_policy()["indicator"];
    let number = |name: &str| policy[name].as_u64().expect(name) as usize;
    assert_eq!(number("max_items"), limits.max_items);
    assert_eq!(number("max_depth"), limits.max_depth);
    assert_eq!(number("max_text"), limits.max_text);
    assert_eq!(number("image_width"), limits.image_width);
    assert_eq!(number("image_height"), limits.image_height);
    assert_eq!(
        number("image_bytes"),
        limits.image_width * limits.image_height * 4
    );
}

/// The menu thumbnails the UI service rasterizes are the images the extension accepts.
#[test]
fn a_menu_thumbnail_has_the_indicator_image_size_of_the_backend() {
    let thumbnail = tessera_ui::thumbnail::layout_thumbnail(LayoutId::Tall, &DrawnValues::DEFAULT)
        .expect("the tall layout has a thumbnail");
    let limits = GnomeShellIndicator::new(GnomeWaylandAdapter::new().client()).limits();
    assert_eq!(
        (thumbnail.width, thumbnail.height),
        (limits.image_width, limits.image_height)
    );
    assert_eq!(thumbnail.rgba.len(), limits.image_bytes());
    assert_eq!(
        limits.image_bytes(),
        tessera_backend::limits::INDICATOR_IMAGE_BYTES
    );
}

#[test]
fn the_menu_reaches_the_extension_and_a_picked_entry_comes_back_as_its_action() {
    let dir = Dir::new("app-indicator");
    let shell = IndicatorShell::start(&dir, true);
    let adapter = GnomeWaylandAdapter::new();
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        let state = GnomeConnector::new(dir.socket(), UID).connect(&mut client, &SameUid);
        assert!(
            matches!(state, ConnectorState::Connected { .. }),
            "{state:?}"
        );
    }
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();

    let provider = tessera_ui_platform_freedesktop::gnome_indicator_tray(Arc::new(
        GnomeShellIndicator::new(adapter.client()),
    ));
    let model = TrayMenuModel::new(true, LayoutId::Tall, [LayoutId::Tall, LayoutId::Grid]);
    let picked = Arc::new(Mutex::new(Vec::<TrayAction>::new()));
    let sink = Arc::clone(&picked);
    let handle = provider
        .spawn(
            model.icon(),
            &tray_menu(&model),
            &DrawnValues::DEFAULT,
            Arc::new(Localizer::with_locale("en")),
            Arc::new(move |action| sink.lock().unwrap().push(action)),
        )
        .expect("the extension draws the indicator");

    let published = shell.script.lock().unwrap().published.clone();
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["seq"], 1);
    let entry = published[0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "action")
        .and_then(|item| item["id"].as_u64())
        .expect("an action entry") as u32;

    shell.pick(1, entry);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let wake = driver
        .wake_fd()
        .expect("the driver exposes its wake descriptor");
    while picked.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
        let _ = driver.events().unwrap();
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if picked.lock().unwrap().is_empty() {
            wait_readable(&wake, left);
        }
    }
    assert_eq!(
        picked.lock().unwrap().len(),
        1,
        "the entry's action arrives"
    );

    handle.shutdown().unwrap();
    assert_eq!(shell.script.lock().unwrap().removals, 1);
}

/// Blocks until `fd` is readable or `within` passed: the driver's wake descriptor signals what
/// its reader thread received.
fn wait_readable(fd: &impl std::os::fd::AsFd, within: Duration) {
    use rustix::event::{PollFd, PollFlags, poll};
    use rustix::time::Timespec;
    let timeout = Timespec {
        tv_sec: within.as_secs().try_into().unwrap_or(i64::MAX),
        tv_nsec: within.subsec_nanos().into(),
    };
    poll(&mut [PollFd::new(fd, PollFlags::IN)], Some(&timeout)).expect("poll the wake descriptor");
}
