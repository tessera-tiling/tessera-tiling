// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use tessera_backend_x11::xfwm4::ewmh;

use crate::common;
use common::cardinals;

#[test]
fn ewmh_desktop_indices_reconcile_windows_across_global_workspaces() {
    assert_eq!(
        ewmh::parse_cardinals(ewmh::NET_WM_DESKTOP, &cardinals(&[0, 2, u32::MAX])).unwrap(),
        vec![0, 2, u32::MAX]
    );
}

#[test]
fn empty_ewmh_properties_have_explicit_empty_or_error_results() {
    use tessera_backend_x11::xfwm4::ewmh::{
        parse_cardinals, parse_desktop_names, parse_text, parse_window_list,
    };

    assert_eq!(
        parse_cardinals(ewmh::NET_CLIENT_LIST, &[]).unwrap(),
        Vec::<u32>::new()
    );
    assert_eq!(
        parse_window_list(ewmh::NET_CLIENT_LIST, &[]).unwrap(),
        Vec::new()
    );
    assert!(parse_desktop_names(&[]).is_empty());
    assert_eq!(parse_text(&[]), "");
}

#[test]
fn window_infos_prioritizes_stacking_order_with_client_list_fallback() {
    use tessera_backend::{BackendError, WindowId};
    use tessera_backend_x11::select_client_list;

    let w1 = WindowId::new(101);
    let w2 = WindowId::new(102);
    let w3 = WindowId::new(103);

    // 1. Prioritizes bottom-to-top stacking order of _NET_CLIENT_LIST_STACKING
    // when present and non-empty.
    let stacking = Some(vec![w3, w1, w2]);
    let client_list = vec![w1, w2, w3];
    let mut fallback_invoked = false;
    let selected = select_client_list(stacking, || {
        fallback_invoked = true;
        Ok(client_list.clone())
    })
    .unwrap();
    assert_eq!(selected, vec![w3, w1, w2]);
    assert!(
        !fallback_invoked,
        "fallback must not be called when stacking order is present"
    );

    // 2. Uses _NET_CLIENT_LIST as fallback when _NET_CLIENT_LIST_STACKING is absent (None).
    let mut fallback_invoked = false;
    let selected = select_client_list(None, || {
        fallback_invoked = true;
        Ok(client_list.clone())
    })
    .unwrap();
    assert_eq!(selected, vec![w1, w2, w3]);
    assert!(
        fallback_invoked,
        "fallback must be called when stacking is None"
    );

    // 3. Uses _NET_CLIENT_LIST as fallback when _NET_CLIENT_LIST_STACKING is empty.
    let mut fallback_invoked = false;
    let selected = select_client_list(Some(Vec::new()), || {
        fallback_invoked = true;
        Ok(client_list.clone())
    })
    .unwrap();
    assert_eq!(selected, vec![w1, w2, w3]);
    assert!(
        fallback_invoked,
        "fallback must be called when stacking is empty"
    );

    // 4. Fallback errors propagate to caller.
    let failed = select_client_list(None, || {
        Err(BackendError::malformed("test", "synthetic failure"))
    });
    assert!(failed.is_err());
}
fn bytes(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect()
}

fn state_atoms() -> ewmh::AtomTable {
    ewmh::AtomTable::new([
        (200, ewmh::NET_WM_STATE_FULLSCREEN.to_owned()),
        (201, ewmh::NET_WM_STATE_MODAL.to_owned()),
        (202, ewmh::NET_WM_STATE_STICKY.to_owned()),
        (203, ewmh::NET_WM_STATE_HIDDEN.to_owned()),
        (204, "_NET_WM_STATE_ABOVE".to_owned()),
        (205, ewmh::NET_WM_STATE_MAXIMIZED_HORZ.to_owned()),
        (206, ewmh::NET_WM_STATE_MAXIMIZED_VERT.to_owned()),
    ])
}

#[test]
fn window_list_decodes_and_rejects_partial_items() {
    use tessera_backend::WindowId;
    assert_eq!(
        ewmh::parse_window_list(ewmh::NET_CLIENT_LIST, &bytes(&[0x1200001, 0x1200002])).unwrap(),
        vec![WindowId::new(0x1200001), WindowId::new(0x1200002)]
    );
    assert_eq!(
        ewmh::parse_window_list(ewmh::NET_CLIENT_LIST, &[1, 2, 3]),
        Err(ewmh::PropertyError::Length {
            property: ewmh::NET_CLIENT_LIST,
            unit: 4,
            actual: 3,
        })
    );
    assert_eq!(
        ewmh::parse_window_list(ewmh::NET_CLIENT_LIST, &[]).unwrap(),
        vec![]
    );
}

#[test]
fn active_window_treats_zero_as_nothing() {
    use tessera_backend::WindowId;
    assert_eq!(
        ewmh::parse_active_window(ewmh::NET_ACTIVE_WINDOW, &bytes(&[0])).unwrap(),
        None
    );
    assert_eq!(
        ewmh::parse_active_window(ewmh::NET_ACTIVE_WINDOW, &bytes(&[42])).unwrap(),
        Some(WindowId::new(42))
    );
    assert_eq!(
        ewmh::parse_active_window(ewmh::NET_ACTIVE_WINDOW, &[]),
        Err(ewmh::PropertyError::Empty {
            property: ewmh::NET_ACTIVE_WINDOW,
        })
    );
}

#[test]
fn desktop_names_are_nul_separated_and_lossy() {
    let mut raw = b"main\0web\0\0".to_vec();
    raw.extend_from_slice(&[0xff, 0xfe, 0x41, 0x00]);
    let names = ewmh::parse_desktop_names(&raw);
    assert_eq!(names.len(), 4);
    assert_eq!(names[0], "main");
    assert_eq!(names[1], "web");
    assert!(names[2].is_empty());
    assert!(
        names[3].contains('A'),
        "invalid UTF-8 is replaced: {names:?}"
    );
    assert_eq!(ewmh::parse_desktop_names(b"a\0\0c\0"), ["a", "", "c"]);
    assert!(ewmh::parse_desktop_names(b"").is_empty());
}

#[test]
fn gtk_frame_extents_need_exactly_four_values_like_xfwm4() {
    use tessera_backend::FrameExtents;
    use x11rb::protocol::xproto::AtomEnum;
    let cardinal = u32::from(AtomEnum::CARDINAL);
    assert_eq!(
        ewmh::gtk_frame_extents(cardinal, 32, &bytes(&[51, 51, 40, 62])),
        Some(FrameExtents::new(51, 51, 40, 62))
    );
    assert_eq!(
        ewmh::gtk_frame_extents(cardinal, 32, &bytes(&[51, 51, 51])),
        None
    );
    assert_eq!(ewmh::gtk_frame_extents(cardinal, 32, &[]), None);
    assert_eq!(
        ewmh::gtk_frame_extents(cardinal, 32, &bytes(&[u32::MAX, 7, 0x8000_0000, 0])),
        Some(FrameExtents::new(0, 7, 0, 0))
    );
    assert_eq!(
        ewmh::gtk_frame_extents(4, 32, &bytes(&[51, 51, 40, 62])),
        None
    );
    assert_eq!(
        ewmh::gtk_frame_extents(cardinal, 8, &bytes(&[51, 51, 40, 62])),
        None
    );
}

#[test]
fn frame_extents_keep_xfwm4_order() {
    use tessera_backend::FrameExtents;
    let extents = ewmh::parse_frame_extents(&bytes(&[1, 2, 24, 3])).unwrap();
    assert_eq!(extents, FrameExtents::new(1, 2, 24, 3));
    assert_eq!(FrameExtents::new(1, 2, 24, 3).vertical(), 27);
}

#[test]
fn frame_extents_reject_short_and_absurd_values() {
    use tessera_backend::FrameExtents;
    assert_eq!(
        ewmh::parse_frame_extents(&bytes(&[1, 2, 3])),
        Err(ewmh::PropertyError::Length {
            property: ewmh::NET_FRAME_EXTENTS,
            unit: 16,
            actual: 12,
        })
    );
    assert_eq!(
        ewmh::parse_frame_extents(&bytes(&[1, 2, 24, u32::MAX])),
        Err(ewmh::PropertyError::OutOfRange {
            property: ewmh::NET_FRAME_EXTENTS,
            value: u32::MAX,
        })
    );
    assert_eq!(
        ewmh::parse_frame_extents(&bytes(&[1, 2, 24, 3, 99])).unwrap(),
        FrameExtents::new(1, 2, 24, 3)
    );
}

#[test]
fn net_wm_state_marks_known_states_and_ignores_unknown_ones() {
    let state = ewmh::parse_net_wm_state(&bytes(&[200, 202, 204]), &state_atoms()).unwrap();
    assert_eq!(
        state,
        ewmh::NetWmState {
            fullscreen: true,
            sticky: true,
            ..ewmh::NetWmState::default()
        }
    );

    // The list names every state: an atom it lacks is a known false, never unknown.
    let state = ewmh::parse_net_wm_state(&bytes(&[999]), &state_atoms()).unwrap();
    assert_eq!(state, ewmh::NetWmState::default());
}

#[test]
fn window_state_without_net_wm_state_reads_its_states_as_unknown() {
    use tessera_core::observed::Observed::{Known, Unknown};
    use tessera_core::observed::Unobserved::Unread;
    let state = ewmh::window_state(None, None, Known(false), None, None);
    for fact in [
        state.iconic,
        state.fullscreen,
        state.maximized,
        state.modal,
        state.sticky,
        state.off_space,
    ] {
        assert_eq!(fact, Unknown(Unread));
    }
    assert_eq!(state.fixed_size, Known(false));

    // `WM_STATE` and the all-desktops marker still say what they know.
    let all = Some(ewmh::ALL_DESKTOPS);
    let state = ewmh::window_state(None, Some(true), Known(false), all, None);
    assert_eq!((state.iconic, state.sticky), (Known(true), Known(true)));
    let state = ewmh::window_state(None, Some(false), Known(false), None, None);
    assert_eq!(state.iconic, Known(false));
}

#[test]
fn window_state_reads_off_space_from_the_window_desktop_against_the_current_one() {
    use tessera_core::observed::Observed::Known;
    let off_space = |desktop, current| {
        ewmh::window_state(None, None, Known(false), desktop, Some(current)).off_space
    };
    assert_eq!(off_space(Some(1), 0), Known(true));
    assert_eq!(off_space(Some(0), 0), Known(false));
    assert_eq!(off_space(Some(ewmh::ALL_DESKTOPS), 0), Known(false));
    // A client without `_NET_WM_DESKTOP` is resolved to the current desktop, as its membership is.
    assert_eq!(off_space(None, 0), Known(false));
}

#[test]
fn icccm_wm_state_maps_iconic() {
    assert!(!ewmh::parse_icccm_iconic(&bytes(&[1, 0])).unwrap());
    assert!(ewmh::parse_icccm_iconic(&bytes(&[3, 0])).unwrap());
    assert_eq!(
        ewmh::parse_icccm_iconic(&[]),
        Err(ewmh::PropertyError::Empty {
            property: ewmh::WM_STATE
        })
    );
}

#[test]
fn text_is_trimmed_at_the_first_nul() {
    assert_eq!(ewmh::parse_text(b"Xfwm4\0"), "Xfwm4");
    assert_eq!(ewmh::parse_text(b"  Xfwm4  "), "Xfwm4");
    assert_eq!(ewmh::parse_text(b""), "");
}

#[test]
fn normal_hints_need_both_min_and_max_size_flags() {
    let words = |flags: u32| bytes(&[flags, 0, 0, 0, 0, 320, 240, 320, 240]);
    assert!(ewmh::parse_normal_hints_fixed_size(&words((1 << 4) | (1 << 5))).unwrap());
    assert!(!ewmh::parse_normal_hints_fixed_size(&words(1 << 4)).unwrap());
    assert!(!ewmh::parse_normal_hints_fixed_size(&words(1 << 5)).unwrap());
    assert!(!ewmh::parse_normal_hints_fixed_size(&words(0)).unwrap());
}

#[test]
fn normal_hints_of_exactly_nine_words_are_complete() {
    let flags = (1 << 4) | (1 << 5);
    assert!(
        ewmh::parse_normal_hints_fixed_size(&bytes(&[flags, 0, 0, 0, 0, 320, 240, 320, 240]))
            .unwrap()
    );
    assert!(matches!(
        ewmh::parse_normal_hints_fixed_size(&bytes(&[flags, 0, 0, 0, 0, 320, 240, 320])),
        Err(ewmh::PropertyError::Length { .. })
    ));
}

#[test]
fn normal_hints_raise_zero_bounds_to_one_before_comparing() {
    let flags = (1 << 4) | (1 << 5);
    assert!(ewmh::parse_normal_hints_fixed_size(&bytes(&[flags, 0, 0, 0, 0, 0, 0, 1, 1])).unwrap());
}

fn hints(flags: u32, min: (u32, u32), inc: (u32, u32), base: (u32, u32)) -> Vec<u8> {
    bytes(&[
        flags, 0, 0, 0, 0, min.0, min.1, 0, 0, inc.0, inc.1, 0, 0, 0, 0, base.0, base.1, 0,
    ])
}

fn minimum(bytes: &[u8]) -> Option<(u32, u32)> {
    ewmh::parse_normal_hints_minimum(bytes)
        .unwrap()
        .map(|size| (size.width, size.height))
}

#[test]
fn normal_hints_minimum_reads_the_real_windows_of_the_owner() {
    const MIN: u32 = 1 << 4;
    const BASE: u32 = 1 << 8;
    assert_eq!(
        minimum(&hints(MIN, (136, 126), (0, 0), (0, 0))),
        Some((136, 126))
    );
    assert_eq!(
        minimum(&hints(MIN | BASE, (638, 120), (0, 0), (638, 120))),
        Some((638, 120))
    );
    assert_eq!(
        minimum(&hints(MIN | BASE, (99, 98), (0, 0), (0, 0))),
        Some((99, 98))
    );
}

#[test]
fn normal_hints_minimum_rounds_up_to_the_resize_increment_from_the_base() {
    const MIN: u32 = 1 << 4;
    const INC: u32 = 1 << 6;
    const BASE: u32 = 1 << 8;
    assert_eq!(
        minimum(&hints(MIN | INC | BASE, (100, 50), (8, 1), (10, 0))),
        Some((106, 50))
    );
    assert_eq!(
        minimum(&hints(MIN | INC, (100, 50), (8, 8), (0, 0))),
        Some((100, 50))
    );
}

#[test]
fn normal_hints_minimum_uses_base_when_only_base_is_declared() {
    assert_eq!(
        minimum(&hints(1 << 8, (0, 0), (0, 0), (30, 20))),
        Some((30, 20))
    );
}

#[test]
fn normal_hints_minimum_is_none_without_min_or_base_and_rejects_truncation() {
    assert_eq!(minimum(&hints(0, (5, 5), (0, 0), (5, 5))), None);
    assert!(matches!(
        ewmh::parse_normal_hints_minimum(&bytes(&[1 << 4, 0, 0, 0, 0, 5])),
        Err(ewmh::PropertyError::Length { .. })
    ));
    assert!(matches!(
        ewmh::parse_normal_hints_minimum(&bytes(&[1 << 8, 0, 0, 0, 0, 0, 0, 0, 0])),
        Err(ewmh::PropertyError::Length { .. })
    ));
}

fn hints_with_max(
    flags: u32,
    min: (u32, u32),
    max: (u32, u32),
    inc: (u32, u32),
    base: (u32, u32),
) -> Vec<u8> {
    bytes(&[
        flags, 0, 0, 0, 0, min.0, min.1, max.0, max.1, inc.0, inc.1, 0, 0, 0, 0, base.0, base.1, 0,
    ])
}

#[test]
fn normal_hints_maximum_is_none_when_absent_or_both_axes_unlimited() {
    const MAX: u32 = 1 << 5;
    assert_eq!(
        ewmh::parse_normal_hints_maximum(&hints_with_max(0, (0, 0), (400, 300), (0, 0), (0, 0)))
            .unwrap(),
        None
    );
    assert_eq!(
        ewmh::parse_normal_hints_maximum(&hints_with_max(MAX, (0, 0), (0, 0), (0, 0), (0, 0)))
            .unwrap(),
        None
    );
}

#[test]
fn normal_hints_maximum_reads_per_axis_and_width_only_ceiling() {
    use tessera_backend::MaximumClientSize;
    const MAX: u32 = 1 << 5;
    assert_eq!(
        ewmh::parse_normal_hints_maximum(&hints_with_max(MAX, (0, 0), (500, 300), (0, 0), (0, 0)))
            .unwrap(),
        Some(MaximumClientSize {
            width: 500,
            height: 300,
        })
    );
    assert_eq!(
        ewmh::parse_normal_hints_maximum(&hints_with_max(MAX, (0, 0), (240, 0), (0, 0), (0, 0)))
            .unwrap(),
        Some(MaximumClientSize {
            width: 240,
            height: 0,
        })
    );
}

#[test]
fn normal_hints_maximum_rejects_empty_and_truncated_payloads() {
    assert!(matches!(
        ewmh::parse_normal_hints_maximum(&[]),
        Err(ewmh::PropertyError::Empty { .. })
    ));
    assert!(matches!(
        ewmh::parse_normal_hints_maximum(&bytes(&[1 << 5, 0, 0, 0, 0, 0, 0, 240])),
        Err(ewmh::PropertyError::Length { .. })
    ));
}

#[test]
fn wm_state_is_iconic_only_for_exactly_three() {
    assert!(ewmh::parse_icccm_iconic(&bytes(&[3])).unwrap());
    assert!(!ewmh::parse_icccm_iconic(&bytes(&[4])).unwrap());
    assert!(!ewmh::parse_icccm_iconic(&bytes(&[0])).unwrap());
}

#[test]
fn net_wm_state_maps_each_atom_to_its_own_flag() {
    // [iconic, modal, sticky, fullscreen, maximized]
    let flags = |atoms: &[u32]| {
        let state = ewmh::window_state(
            Some(ewmh::parse_net_wm_state(&bytes(atoms), &state_atoms()).unwrap()),
            None,
            tessera_core::observed::Observed::Known(false),
            None,
            None,
        );
        [
            state.iconic,
            state.modal,
            state.sticky,
            state.fullscreen,
            state.maximized,
        ]
        .map(|fact| fact.known().copied())
    };
    let only = |index: usize| {
        let mut expected = [Some(false); 5];
        expected[index] = Some(true);
        expected
    };
    assert_eq!(flags(&[203]), only(0));
    assert_eq!(flags(&[201]), only(1));
    assert_eq!(flags(&[202]), only(2));
    assert_eq!(flags(&[200]), only(3));
}

#[test]
fn maximized_needs_both_axes_and_is_not_fullscreen() {
    // (fullscreen, maximized)
    let facts = |atoms: &[u32]| {
        let state = ewmh::window_state(
            Some(ewmh::parse_net_wm_state(&bytes(atoms), &state_atoms()).unwrap()),
            None,
            tessera_core::observed::Observed::Known(false),
            None,
            None,
        );
        (
            state.fullscreen.known().copied(),
            state.maximized.known().copied(),
        )
    };
    assert_eq!(facts(&[205, 206]), (Some(false), Some(true)));
    assert_eq!(facts(&[205]), (Some(false), Some(false)));
    assert_eq!(facts(&[206]), (Some(false), Some(false)));
    assert_eq!(facts(&[200, 205, 206]), (Some(true), Some(false)));
}

#[test]
fn every_window_type_name_decodes_to_its_own_type() {
    use tessera_backend::WindowType::*;
    for (name, expected) in [
        ("NORMAL", Normal),
        ("DIALOG", Dialog),
        ("UTILITY", Utility),
        ("TOOLBAR", Toolbar),
        ("SPLASH", Splash),
        ("NOTIFICATION", Notification),
        ("POPUP_MENU", PopupMenu),
        ("DROPDOWN_MENU", DropdownMenu),
        ("MENU", Menu),
        ("TOOLTIP", Tooltip),
        ("DOCK", Dock),
        ("DESKTOP", Desktop),
        ("COMBO", Unknown),
    ] {
        assert_eq!(ewmh::window_type_from_name(name), expected, "{name}");
        assert_eq!(
            ewmh::window_type_from_name(&format!("_NET_WM_WINDOW_TYPE_{name}")),
            expected,
            "{name} with prefix"
        );
    }
}

#[test]
fn only_normal_and_unknown_types_are_tileable() {
    use tessera_backend::WindowType::*;
    assert!(Normal.is_tileable());
    assert!(Unknown.is_tileable());
    for window_type in [
        Dialog,
        Utility,
        Toolbar,
        Splash,
        Notification,
        PopupMenu,
        DropdownMenu,
        Menu,
        Tooltip,
        Dock,
        Desktop,
    ] {
        assert!(!window_type.is_tileable(), "{window_type:?}");
    }
}

#[test]
fn classification_honours_the_first_recognised_type_not_the_first_entry() {
    use tessera_backend::WindowType::*;
    let state = tessera_backend_test_support::ordinary();
    assert_eq!(
        ewmh::classify_manageable(&[Unknown, Dialog, Normal], &state),
        ewmh::Manageability::Ignored(ewmh::IgnoreReason::WindowType(Dialog))
    );
    assert_eq!(
        ewmh::classify_manageable(&[Unknown, Normal, Dialog], &state),
        ewmh::Manageability::Manageable
    );
}

#[test]
fn normal_hints_detect_fixed_size_windows() {
    assert!(ewmh::is_fixed_size(320, 240, 320, 240));
    assert!(ewmh::is_fixed_size(320, 240, 0, 0));
    assert!(!ewmh::is_fixed_size(320, 240, 640, 480));
    assert!(ewmh::is_fixed_size(0, 0, 0, 0));
}

#[test]
fn atom_table_resolves_only_known_atoms() {
    let table = state_atoms();
    assert_eq!(table.name(200), Some(ewmh::NET_WM_STATE_FULLSCREEN));
    assert_eq!(table.name(1), None);
    assert!(ewmh::AtomTable::default().is_empty());
}

#[test]
fn malformed_properties_become_backend_errors_with_context() {
    use tessera_backend::BackendError;
    let error = ewmh::parse_window_list(ewmh::NET_CLIENT_LIST, &[0, 1]).unwrap_err();
    let backend: BackendError = BackendError::malformed(ewmh::NET_CLIENT_LIST, error.to_string());
    assert!(backend.to_string().contains(ewmh::NET_CLIENT_LIST));
}

#[derive(Default)]
struct MapSource {
    props: std::collections::HashMap<
        (
            x11rb::protocol::xproto::Window,
            x11rb::protocol::xproto::Atom,
        ),
        ewmh::Property,
    >,
}

impl ewmh::PropertySource for MapSource {
    fn property(
        &self,
        window: x11rb::protocol::xproto::Window,
        property: x11rb::protocol::xproto::Atom,
    ) -> Result<Option<ewmh::Property>, tessera_backend::BackendError> {
        Ok(self.props.get(&(window, property)).cloned())
    }
    fn atom_name(
        &self,
        _atom: x11rb::protocol::xproto::Atom,
    ) -> Result<String, tessera_backend::BackendError> {
        Ok(String::new())
    }
}

#[test]
fn string_type_wm_name_decodes_latin1_and_matches_title_rule() {
    use std::collections::HashMap;
    use tessera_core::model::{ApplicationIdentity, WindowRole};
    use tessera_core::rules::WindowRule;
    use x11rb::protocol::xproto::AtomEnum;

    let atoms = ewmh::Atoms {
        net_wm_name: 10,
        wm_class: 20,
        wm_transient_for: 30,
        net_wm_window_type: 40,
        wm_hints: 50,
        ..Default::default()
    };

    let mut props = HashMap::new();
    props.insert(
        (1, AtomEnum::WM_NAME.into()),
        ewmh::Property {
            type_: AtomEnum::STRING.into(),
            format: 8,
            bytes: b"Caf\xe9".to_vec(),
        },
    );
    let source = MapSource { props };

    let metadata = ewmh::read_window_metadata(&source, 1, &atoms).expect("metadata");
    assert_eq!(metadata.title, "Café");

    let rule = WindowRule::with_titles("app", vec!["Café"]);
    let identity = ApplicationIdentity {
        wm_class: Some("app".into()),
        ..Default::default()
    };
    assert!(rule.matches(&identity, WindowRole::Normal, Some(&metadata.title)));
}

#[test]
fn read_window_metadata_reads_net_wm_pid_and_drops_zero() {
    use std::collections::HashMap;
    use x11rb::protocol::xproto::AtomEnum;

    let atoms = ewmh::Atoms {
        net_wm_pid: 60,
        ..Default::default()
    };
    let pid = |value: u32| {
        let mut props = HashMap::new();
        props.insert(
            (1, 60),
            ewmh::Property {
                type_: AtomEnum::CARDINAL.into(),
                format: 32,
                bytes: value.to_ne_bytes().to_vec(),
            },
        );
        ewmh::read_window_metadata(&MapSource { props }, 1, &atoms)
            .expect("metadata")
            .pid
    };
    assert_eq!(pid(4242), Some(4242));
    assert_eq!(pid(0), None);
    let none = ewmh::read_window_metadata(&MapSource::default(), 1, &atoms).expect("metadata");
    assert_eq!(none.pid, None);
}

/// `WM_TRANSIENT_FOR` is a parent relation: absent or the ICCCM `None` window (0) is a known
/// "no parent", a window id is that parent, and a malformed value is unknown, never "no parent"
/// nor a sentinel id.
#[test]
fn read_window_metadata_reads_wm_transient_for_as_a_parent_relation() {
    use std::collections::HashMap;
    use tessera_core::layout::WindowId;
    use tessera_core::observed::ParentRelation;
    use x11rb::protocol::xproto::AtomEnum;

    let atoms = ewmh::Atoms {
        wm_transient_for: 30,
        ..Default::default()
    };
    let parent = |bytes: Option<Vec<u8>>| {
        let mut props = HashMap::new();
        if let Some(bytes) = bytes {
            props.insert(
                (1, 30),
                ewmh::Property {
                    type_: AtomEnum::WINDOW.into(),
                    format: 32,
                    bytes,
                },
            );
        }
        ewmh::read_window_metadata(&MapSource { props }, 1, &atoms)
            .expect("a malformed WM_TRANSIENT_FOR does not fail the metadata")
            .parent
    };
    assert_eq!(parent(None), ParentRelation::KnownNone);
    assert_eq!(
        parent(Some(0u32.to_ne_bytes().to_vec())),
        ParentRelation::KnownNone
    );
    assert_eq!(
        parent(Some(0x0420_0007u32.to_ne_bytes().to_vec())),
        ParentRelation::Parent(WindowId::new(0x0420_0007))
    );
    assert_eq!(parent(Some(vec![7, 0, 0])), ParentRelation::Unknown);
}

#[test]
fn read_window_metadata_is_lazy_when_net_wm_name_exists() {
    use std::collections::HashMap;
    use x11rb::protocol::xproto::{Atom, AtomEnum, Window};

    struct PanicOnWmNameSource {
        props: HashMap<(Window, Atom), ewmh::Property>,
    }

    impl ewmh::PropertySource for PanicOnWmNameSource {
        fn property(
            &self,
            window: Window,
            property: Atom,
        ) -> Result<Option<ewmh::Property>, tessera_backend::BackendError> {
            if property == u32::from(AtomEnum::WM_NAME) {
                panic!("WM_NAME was queried eagerly even though _NET_WM_NAME existed");
            }
            Ok(self.props.get(&(window, property)).cloned())
        }
        fn atom_name(&self, _atom: Atom) -> Result<String, tessera_backend::BackendError> {
            Ok(String::new())
        }
    }

    let atoms = ewmh::Atoms {
        net_wm_name: 10,
        wm_class: 20,
        wm_transient_for: 30,
        net_wm_window_type: 40,
        wm_hints: 50,
        ..Default::default()
    };

    let mut props = HashMap::new();
    props.insert(
        (1, atoms.net_wm_name),
        ewmh::Property {
            type_: 18, // UTF8_STRING
            format: 8,
            bytes: b"Modern Window".to_vec(),
        },
    );
    let source = PanicOnWmNameSource { props };

    let metadata = ewmh::read_window_metadata(&source, 1, &atoms).expect("metadata");
    assert_eq!(metadata.title, "Modern Window");
}
