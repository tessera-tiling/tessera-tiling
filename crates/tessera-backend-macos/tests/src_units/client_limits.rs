// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../smoke_macos_live/client_limits.rs"]
mod limits;

use limits::{Bound, Side, Step, bound};
use tessera_backend_test_support::assert_eq;

/// Each `(requested, settled)` pair, made twice as the run does.
fn twice(answers: &[(u32, u32)]) -> Vec<Step> {
    let once = answers.iter().map(|&(requested, settled)| Step {
        requested,
        settled: Some(settled),
    });
    once.clone().chain(once).collect()
}

#[test]
fn a_limit_is_claimed_when_different_requests_beyond_it_settle_at_it_each_time() {
    let smallest = twice(&[(900, 900), (600, 800), (300, 800), (64, 800)]);
    assert_eq!(bound(Side::Smallest, &smallest), Bound::At(800));
    let largest = twice(&[(1300, 1300), (1584, 1400), (1600, 1400)]);
    assert_eq!(bound(Side::Largest, &largest), Bound::At(1400));
}

#[test]
fn no_limit_is_claimed_from_answers_that_do_not_reproduce() {
    let one_request = twice(&[(900, 900), (600, 800)]);
    assert_eq!(bound(Side::Smallest, &one_request), Bound::Unproven);

    let once = [(600, 800), (300, 800)].map(|(requested, settled)| Step {
        requested,
        settled: Some(settled),
    });
    assert_eq!(bound(Side::Smallest, &once), Bound::Unproven);

    let mut drifting = twice(&[(600, 800), (300, 800)]);
    drifting[3].settled = Some(790);
    assert_eq!(bound(Side::Smallest, &drifting), Bound::Unproven);

    let mut restless = twice(&[(600, 800), (300, 800)]);
    restless[1].settled = None;
    assert_eq!(bound(Side::Smallest, &restless), Bound::Unproven);

    // The window ignored a request that is on the allowed side of the limit.
    let ignored = twice(&[(900, 1000), (600, 800), (300, 800)]);
    assert_eq!(bound(Side::Smallest, &ignored), Bound::Unproven);

    assert_eq!(bound(Side::Largest, &[]), Bound::Unproven);
}

#[test]
fn a_window_that_meets_every_request_has_no_limit_up_to_the_furthest() {
    let smallest = twice(&[(600, 600), (64, 64), (32, 32)]);
    assert_eq!(bound(Side::Smallest, &smallest), Bound::NoneUpTo(32));
    let largest = twice(&[(1300, 1300), (1600, 1600)]);
    assert_eq!(bound(Side::Largest, &largest), Bound::NoneUpTo(1600));
}

#[test]
fn requests_stay_beyond_the_opening_length_and_inside_the_room() {
    assert_eq!(limits::smaller(1200), [900, 600, 300, 64, 32]);
    assert_eq!(limits::smaller(64), [48, 32, 16]);
    assert_eq!(limits::larger(1200, 1600), [1400, 1584, 1600]);
    assert_eq!(limits::larger(1200, 1210), [1205, 1210]);
    assert_eq!(limits::larger(1200, 1200), Vec::<u32>::new());
    assert_eq!(limits::larger(1200, 900), Vec::<u32>::new());
}

#[test]
fn only_a_known_client_can_be_named() {
    let bundle_id = |name| limits::client(name).map(|client| client.bundle_id);
    assert_eq!(bundle_id("spotify"), Some("com.spotify.client"));
    assert_eq!(bundle_id("whatsapp"), Some("net.whatsapp.WhatsApp"));
    assert_eq!(bundle_id("1"), None);
}

#[test]
fn an_app_is_sandboxed_only_when_the_entitlement_is_true() {
    let with = |value: &str| {
        format!("<dict><key>com.apple.security.app-sandbox</key>{value}<key>other</key><true/>")
    };
    assert!(limits::is_sandboxed(&with("<true/>")));
    assert!(limits::is_sandboxed(&with("\n  <true/>")));
    assert!(!limits::is_sandboxed(&with("<false/>")));
    assert!(!limits::is_sandboxed(
        "<dict><key>other</key><true/></dict>"
    ));
}

#[test]
fn data_of_the_client_in_the_library_of_the_user_is_found_among_its_open_files() {
    let library = "/Users/someone/Library";
    let client = limits::client("spotify").expect("a known client");
    let personal = |path: &str| limits::is_personal_data(path, library, client);
    let listed = "p7\nf3\nn/Users/someone/Library/Application Support/Spotify/x\nn->0xabc\n";
    let open = limits::open_paths(listed).expect("one file");
    assert_eq!(
        open,
        ["/Users/someone/Library/Application Support/Spotify/x"]
    );
    assert!(personal(open[0]));
    assert!(personal(
        "/Users/someone/Library/Caches/com.spotify.client/a"
    ));
    assert!(!personal("/Users/someone/Library/Fonts/a.ttf"));
    assert!(!personal(
        "/private/tmp/run/home/Library/Caches/com.spotify.client/a"
    ));
    assert!(!personal(
        "/Applications/Spotify.app/Contents/MacOS/Spotify"
    ));
    assert_eq!(limits::open_paths("p7\nf3\nn->0xabc\n"), None);
}
