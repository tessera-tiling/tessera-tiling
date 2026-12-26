// SPDX-License-Identifier: Elastic-2.0
//! The worker sidecar frame contract: the limits and the `io::Error` mapping over the shared
//! length-prefixed codec of `tessera-frame`.

use std::io::{self, Read, Write};

use tessera_frame::{FrameError, FrameLimits, read_frame, write_frame};

/// Largest payload on the worker sidecar pipe (4 MiB).
pub const SIDECAR_MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

/// The sidecar never sends an empty frame: it is rejected on both sides.
const SIDECAR_LIMITS: FrameLimits = FrameLimits::new(SIDECAR_MAX_FRAME_BYTES, false);

fn sidecar_out_of_range(length: usize, kind: io::ErrorKind) -> io::Error {
    io::Error::new(
        kind,
        format!("frame length {length} is outside 1..={SIDECAR_MAX_FRAME_BYTES}"),
    )
}

/// [`write_frame`] with the sidecar limits and `io::Error` reporting.
///
/// # Errors
///
/// `InvalidInput` for an empty or oversized payload, the writer's error otherwise.
pub fn write_sidecar_frame(writer: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    write_frame(writer, payload, SIDECAR_LIMITS).map_err(|error| match error {
        FrameError::TooLarge { bytes, .. } => {
            sidecar_out_of_range(bytes, io::ErrorKind::InvalidInput)
        }
        FrameError::Empty => sidecar_out_of_range(0, io::ErrorKind::InvalidInput),
        FrameError::Header(error) | FrameError::Io(error) => error,
    })
}

/// [`read_frame`] with the sidecar limits and `io::Error` reporting; `Ok(None)` on a
/// clean EOF at a frame boundary.
///
/// # Errors
///
/// `InvalidData` for a declared length outside the limits, the reader's error otherwise.
pub fn read_sidecar_frame(reader: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    read_frame(reader, SIDECAR_LIMITS).map_err(|error| match error {
        FrameError::TooLarge { bytes, .. } => {
            sidecar_out_of_range(bytes, io::ErrorKind::InvalidData)
        }
        FrameError::Empty => sidecar_out_of_range(0, io::ErrorKind::InvalidData),
        FrameError::Header(error) | FrameError::Io(error) => error,
    })
}
