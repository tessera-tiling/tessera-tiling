// SPDX-License-Identifier: GPL-3.0-or-later
//! EWMH/ICCCM property names, pure decoders, and thin reply readers.
//!
//! Every decoder is a pure function over raw property bytes, so malformed
//! properties are unit-tested without an X server. The I/O wrappers below only
//! fetch bytes and hand them to those decoders.

mod atoms;
mod background;
pub use background::*;
mod decode;
mod frame;
mod manage;
mod messages;
mod read;
mod strut;

pub use atoms::*;
pub use decode::*;
pub use frame::*;
pub use manage::*;
pub use messages::*;
pub use read::*;
pub use strut::*;

use decode::cardinals;
use tessera_core::WorkspaceId;

use tessera_backend::{
    BackendError, FrameExtents, MaximumClientSize, MinimumClientSize, WindowFacts, WindowId,
    WindowMetadata, WindowState, WindowType,
};
use tessera_core::geometry::Rect;
use tessera_core::observed::{Observed, ParentRelation, Unobserved};
use tessera_core::rules::{
    UnmanagedReason, WindowTraits, WindowVerdict, managed_verdict, window_kind_for_types,
};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, CLIENT_MESSAGE_EVENT, ClientMessageData, ClientMessageEvent, ConnectionExt,
    GetPropertyReply, Window,
};
use x11rb::rust_connection::RustConnection;

#[cfg(test)]
mod tests {
    use super::read::decode_stacking_property;
    use super::*;

    fn bytes(values: &[u32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_ne_bytes())
            .collect()
    }
    #[test]
    fn stacking_property_preserves_bottom_to_top_order() {
        let property = Property {
            type_: AtomEnum::WINDOW.into(),
            format: 32,
            bytes: bytes(&[3, 1, 2]),
        };
        assert_eq!(
            decode_stacking_property(Some(&property)).unwrap(),
            Some(vec![WindowId::new(3), WindowId::new(1), WindowId::new(2)])
        );
        assert_eq!(decode_stacking_property(None).unwrap(), None);
        let mut invalid = property;
        invalid.format = 8;
        assert!(decode_stacking_property(Some(&invalid)).is_err());
        invalid.format = 32;
        invalid.bytes = vec![1, 2, 3];
        assert!(decode_stacking_property(Some(&invalid)).is_err());
    }
    fn atom_refusal(kind: x11rb::protocol::ErrorKind) -> x11rb::errors::ReplyError {
        x11rb::errors::ReplyError::X11Error(x11rb::x11_utils::X11Error {
            error_kind: kind,
            error_code: 0,
            sequence: 0,
            bad_value: 0,
            minor_opcode: 0,
            major_opcode: 0,
            extension_name: None,
            request_name: None,
        })
    }

    #[test]
    fn bad_atom_in_a_window_type_costs_only_that_window() {
        // The client writes the atom itself: a malformed property, which the
        // inventory skips per window, not a failed server.
        assert!(matches!(
            atom_name_failure(atom_refusal(x11rb::protocol::ErrorKind::Atom)),
            BackendError::Malformed { .. }
        ));
    }

    #[test]
    fn any_other_atom_name_refusal_stays_a_protocol_error() {
        assert!(matches!(
            atom_name_failure(atom_refusal(x11rb::protocol::ErrorKind::Alloc)),
            BackendError::Protocol { .. }
        ));
    }

    /// `atom_name` refuses with a protocol error (monitor names use it);
    /// `window_type_name`, when overridden, reports the client's bad atom.
    struct RefusingNames {
        window_type_override: bool,
    }

    impl PropertySource for RefusingNames {
        fn property(&self, _: Window, _: Atom) -> Result<Option<Property>, BackendError> {
            Ok(Some(Property {
                type_: AtomEnum::ATOM.into(),
                format: 32,
                bytes: bytes(&[7]),
            }))
        }

        fn atom_name(&self, _: Atom) -> Result<String, BackendError> {
            Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowInspect,
                "refused".to_owned(),
            ))
        }

        fn window_type_name(&self, atom: Atom) -> Result<String, BackendError> {
            if self.window_type_override {
                Err(BackendError::malformed(
                    NET_WM_WINDOW_TYPE,
                    "BadAtom".to_owned(),
                ))
            } else {
                self.atom_name(atom)
            }
        }
    }

    #[test]
    fn window_type_reads_use_the_window_type_name_mapping() {
        let atoms = Atoms {
            net_wm_window_type: 40,
            ..Default::default()
        };
        let source = RefusingNames {
            window_type_override: true,
        };
        assert!(matches!(
            read_window_types(&source, 1, &atoms),
            Err(BackendError::Malformed { .. })
        ));
        // A monitor-name read goes through `atom_name`, never mislabelled.
        assert!(matches!(
            source.atom_name(7),
            Err(BackendError::Protocol { .. })
        ));
    }

    #[test]
    fn a_source_without_the_mapping_keeps_the_protocol_error() {
        let atoms = Atoms {
            net_wm_window_type: 40,
            ..Default::default()
        };
        let source = RefusingNames {
            window_type_override: false,
        };
        assert!(matches!(
            read_window_types(&source, 1, &atoms),
            Err(BackendError::Protocol { .. })
        ));
    }
}
