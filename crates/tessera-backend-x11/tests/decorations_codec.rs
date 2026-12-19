// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The `_MOTIF_WM_HINTS` values Tessera writes and the memento it keeps on a
//! window, decoded without an X server.

use tessera_backend::BackendError;
use tessera_backend_x11::xfwm4::decorations::{
    MWM_DECOR_ALL, MWM_HINTS_DECORATIONS, MotifWmHints, SavedMotifHints, client_side_decorated,
};

use crate::common;
use common::cardinals;

fn round_trip(saved: &SavedMotifHints) -> Result<SavedMotifHints, BackendError> {
    SavedMotifHints::decode(&cardinals(&saved.encode()))
}

#[test]
fn codec_round_trips_motif_hints_and_the_absent_marker() {
    // xfwm4-4.20.0 `src/hints.h:46` and `:57`.
    assert_eq!((MWM_HINTS_DECORATIONS, MWM_DECOR_ALL), (1 << 1, 1 << 0));
    assert_eq!(
        MotifWmHints::HIDDEN.items(),
        [MWM_HINTS_DECORATIONS, 0, 0, 0, 0]
    );
    assert_eq!(
        MotifWmHints::ALL_DECORATIONS.items(),
        [MWM_HINTS_DECORATIONS, 0, MWM_DECOR_ALL, 0, 0]
    );

    let absent = SavedMotifHints::Absent;
    assert_eq!(round_trip(&absent), Ok(absent.clone()));

    // The original type and every item come back exactly: five items as GTK
    // writes them, the three xfwm4 reads (`src/hints.c:113-122`), and none.
    for items in [vec![3, 1, 26, 0, 0], vec![2, 0, 0], Vec::new()] {
        let original = SavedMotifHints::Present {
            type_: MOTIF,
            items,
        };
        assert_eq!(round_trip(&original), Ok(original.clone()));
        assert_ne!(original.encode(), absent.encode());
    }

    // A memento Tessera did not write is refused, never guessed.
    for malformed in [
        Vec::new(),
        vec![7],
        vec![0, 1],
        vec![1],
        vec![1, 0, 2, 0, 0],
    ] {
        assert!(
            matches!(
                SavedMotifHints::decode(&cardinals(&malformed)),
                Err(BackendError::Malformed { .. })
            ),
            "{malformed:?} decoded"
        );
    }
    assert!(matches!(
        SavedMotifHints::decode(&[0, 0, 0]),
        Err(BackendError::Malformed { .. })
    ));
}

/// Stand-in for the `_MOTIF_WM_HINTS` property type atom (the Motif hints property is typed by its
/// own atom, xfwm4-4.20.0 `src/hints.c:113`). A server assigns the number; the codec keeps it opaque.
const MOTIF: u32 = 0x1a5;

fn present(type_: u32, items: &[u32]) -> SavedMotifHints {
    SavedMotifHints::Present {
        type_,
        items: items.to_vec(),
    }
}

#[test]
fn only_an_original_xfwm4_decodes_with_decorations_is_effective() {
    // xfwm4-4.20.0 decodes the property only with its own type, from at
    // least three items (`src/hints.c:113-122`), and acts on the decorations
    // only when `MWM_HINTS_DECORATIONS` is set (`src/client.c:1018-1027`).
    for (original, effective) in [
        // GTK `set_deletable(FALSE)`: functions only.
        (present(MOTIF, &[1, 0b1_1110, 0, 0, 0]), false),
        (present(MOTIF, &[MWM_HINTS_DECORATIONS, 0, 0]), true),
        (present(MOTIF, &[3, 1, 0b1_1010, 0, 0]), true),
        // Too short to decode.
        (present(MOTIF, &[MWM_HINTS_DECORATIONS, 0]), false),
        (present(MOTIF, &[]), false),
        // Another type is ignored.
        (present(6, &[MWM_HINTS_DECORATIONS, 0, 0, 0, 0]), false),
        // Never decorated by hints at all.
        (SavedMotifHints::Absent, false),
    ] {
        assert_eq!(original.is_effective(MOTIF), effective, "{original:?}");
    }
}

#[test]
fn hiding_keeps_every_field_of_the_original_but_the_decorations() {
    let hidden = MotifWmHints::HIDDEN.items().to_vec();
    for (original, expected) in [
        // GTK `set_deletable(FALSE)`: `MWM_HINTS_FUNCTIONS` with
        // `MWM_FUNC_ALL | MWM_FUNC_CLOSE`, every function but close
        // (xfwm4-4.20.0 `src/hints.h:45-55`, `src/client.c:1059-1080`).
        (
            present(MOTIF, &[1, 0b10_0001, 0, 0, 0]),
            vec![3, 0b10_0001, 0, 0, 0],
        ),
        (
            present(MOTIF, &[1, 0b1_1110, 0, 0, 0]),
            vec![3, 0b1_1110, 0, 0, 0],
        ),
        // `MWM_HINTS_INPUT_MODE | MWM_HINTS_STATUS` and their fields stay.
        (
            present(MOTIF, &[0b1101, 0b10_0001, 0, 3, 1]),
            vec![0b1111, 0b10_0001, 0, 3, 1],
        ),
        // Decorations of its own: only they are cleared.
        (present(MOTIF, &[3, 1, 0b1_1010, 0, 0]), vec![3, 1, 0, 0, 0]),
        // The three items xfwm4 decodes, kept at their length.
        (present(MOTIF, &[1, 0b10_0001, 0]), vec![3, 0b10_0001, 0]),
        // An original xfwm4 does not decode has no field in effect, so none
        // is carried over (`src/hints.c:113-122`).
        (present(MOTIF, &[1, 0b10_0001]), hidden.clone()),
        (present(6, &[1, 0b10_0001, 0, 0, 0]), hidden.clone()),
        (SavedMotifHints::Absent, hidden.clone()),
    ] {
        assert_eq!(original.hidden(MOTIF), expected, "{original:?}");
    }
}

#[test]
fn any_four_gtk_frame_extents_make_a_window_client_side_decorated() {
    // xfwm4-4.20.0 sets `CLIENT_FLAG_HAS_FRAME_EXTENTS` for exactly four
    // values and casts each one to `int` (`clientGetGtkFrameExtents`,
    // `src/client.c:4403-4411`): no value makes the property malformed.
    for (values, client_side) in [
        (vec![12, 12, 8, 16], true),
        (vec![0, 0, 0, 0], true),
        (vec![0x8000_0000, 0, 0, 0], true),
        (vec![0, 0, 0, u32::MAX], true),
        // Any other count is ignored there.
        (vec![12, 12, 8], false),
        (vec![12, 12, 8, 16, 0], false),
        (Vec::new(), false),
    ] {
        assert_eq!(
            client_side_decorated(CARDINAL, 32, &cardinals(&values)),
            client_side,
            "{values:?}"
        );
    }
    // Only `CARDINAL` in format 32 counts (`src/hints.c:511-513`, `:527`).
    let four = cardinals(&[12, 12, 8, 16]);
    assert!(!client_side_decorated(4, 32, &four), "ATOM");
    assert!(!client_side_decorated(CARDINAL, 8, &four), "format 8");
    assert!(
        !client_side_decorated(CARDINAL, 8, &[0, 0, 0]),
        "not 32-bit"
    );
}

/// `XA_CARDINAL`.
const CARDINAL: u32 = 6;

#[test]
fn a_restore_shows_the_frame_without_dropping_the_other_fields() {
    let shown = MotifWmHints::ALL_DECORATIONS.items().to_vec();
    for (original, expected) in [
        // GTK `set_deletable(FALSE)`: the functions stay.
        (
            present(MOTIF, &[1, 0b10_0001, 0, 0, 0]),
            vec![3, 0b10_0001, MWM_DECOR_ALL, 0, 0],
        ),
        (
            present(MOTIF, &[0b1101, 0b10_0001, 0, 3, 1]),
            vec![0b1111, 0b10_0001, MWM_DECOR_ALL, 3, 1],
        ),
        (
            present(MOTIF, &[1, 0b10_0001, 0]),
            vec![3, 0b10_0001, MWM_DECOR_ALL],
        ),
        // Nothing xfwm4 decodes: the plain value.
        (present(MOTIF, &[1, 0b10_0001]), shown.clone()),
        (present(6, &[2, 0, 0, 0, 0]), shown.clone()),
        (SavedMotifHints::Absent, shown.clone()),
    ] {
        assert_eq!(original.shown(MOTIF), expected, "{original:?}");
    }
}
