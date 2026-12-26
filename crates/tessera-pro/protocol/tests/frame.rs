// SPDX-License-Identifier: Elastic-2.0
//! The worker sidecar frame contract: 4 MiB limit, no empty frames, `io::Error` mapping.

use std::io::ErrorKind;

use tessera_protocol::frame::{SIDECAR_MAX_FRAME_BYTES, read_sidecar_frame, write_sidecar_frame};

#[test]
fn sidecar_frames_round_trip_and_eof_is_none() {
    let mut buffer = Vec::new();
    write_sidecar_frame(&mut buffer, br#"{"ok":true}"#).expect("writes");
    assert_eq!(
        read_sidecar_frame(&mut buffer.as_slice()).expect("reads"),
        Some(br#"{"ok":true}"#.to_vec())
    );
    assert_eq!(read_sidecar_frame(&mut [].as_slice()).expect("eof"), None);
}

#[test]
fn sidecar_violations_map_to_io_error_kinds() {
    let oversized = vec![0_u8; SIDECAR_MAX_FRAME_BYTES + 1];
    let write_kind = |payload: &[u8]| {
        write_sidecar_frame(&mut Vec::new(), payload)
            .expect_err("rejected")
            .kind()
    };
    assert_eq!(write_kind(&oversized), ErrorKind::InvalidInput);
    assert_eq!(write_kind(b""), ErrorKind::InvalidInput);

    let declared = u32::try_from(SIDECAR_MAX_FRAME_BYTES + 1)
        .expect("fits")
        .to_be_bytes();
    let read_kind = |header: &[u8]| {
        read_sidecar_frame(&mut &header[..])
            .expect_err("rejected")
            .kind()
    };
    assert_eq!(read_kind(&declared), ErrorKind::InvalidData);
    assert_eq!(read_kind(&[0, 0, 0, 0]), ErrorKind::InvalidData);
}

#[test]
fn truncated_frame_header_is_an_error_not_clean_eof() {
    for partial_header in [&[0_u8][..], &[0_u8, 0][..], &[0_u8, 0, 0][..]] {
        let mut cursor = partial_header;
        let result = read_sidecar_frame(&mut cursor);
        assert!(
            result.is_err(),
            "accepted partial header {partial_header:?}"
        );
    }
}

#[test]
fn truncated_frame_payload_is_an_error() {
    let mut frame = 4_u32.to_be_bytes().to_vec();
    frame.extend_from_slice(b"ab");
    assert!(read_sidecar_frame(&mut frame.as_slice()).is_err());
}
