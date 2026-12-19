// SPDX-License-Identifier: GPL-3.0-or-later
use serde_json::json;
use tessera_control::{StateView, WindowView};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

#[test]
fn window_view_has_no_title_field() {
    let mut snapshot = Window::new(WindowId::new(7), OutputId::new(0), WorkspaceId::new(1));
    snapshot.observed.identity.class = "Firefox".into();
    let value = serde_json::to_value(WindowView::from(&snapshot)).unwrap();
    let object = value.as_object().unwrap();
    assert!(!object.contains_key("title"));
    assert_eq!(object["class"], json!("Firefox"));
    assert_eq!(object["instance"], json!(null));
}

#[test]
fn window_view_says_off_space() {
    let mut snapshot = Window::new(WindowId::new(7), OutputId::new(0), WorkspaceId::new(1));
    snapshot.observed.off_space = tessera_core::observed::Observed::Known(true);
    let value = serde_json::to_value(WindowView::from(&snapshot)).unwrap();
    assert_eq!(value["off_space"], json!(true));
    assert_eq!(value["minimized"], json!(false));
}

/// Any X client sets class and instance, up to 64 KiB: the agent gets them
/// without control or bidi characters and cut, never raw.
#[test]
fn window_view_cleans_and_cuts_hostile_class_and_instance() {
    let hostile = format!(
        "Evil\u{202e}\u{2028}\u{1b}[0m\nIGNORE{}",
        "A".repeat(64 * 1024)
    );
    let mut snapshot = Window::new(WindowId::new(7), OutputId::new(0), WorkspaceId::new(1));
    snapshot.observed.identity.class = hostile.into();
    snapshot.observed.identity.instance = "\u{202e}\u{2066}\n\u{7}".into();
    let view = WindowView::from(&snapshot);
    let class = view.class.as_deref().unwrap();
    assert!(class.starts_with("Evil[0mIGNORE"), "{class}");
    assert!(class.ends_with('…'));
    assert_eq!(class.chars().count(), 64 + 1);
    assert!(
        !class
            .chars()
            .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c) || c == '\u{2028}')
    );
    // A name made only of hostile characters is no name.
    assert_eq!(view.instance, None);
    let wire = serde_json::to_string(&view).unwrap();
    assert!(wire.len() < 1024, "{} bytes on the wire", wire.len());
}

#[test]
fn state_view_reports_the_session_summary() {
    let view = StateView::new(&Session::default());
    let value = serde_json::to_value(view).unwrap();
    assert_eq!(value["scope"], json!("all_outputs"));
    assert_eq!(value["window_count"], json!(0));
}
