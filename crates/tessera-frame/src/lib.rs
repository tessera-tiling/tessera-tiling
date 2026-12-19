// SPDX-License-Identifier: GPL-3.0-or-later
//! Length-prefixed byte framing shared by the Rust IPC channels.
//!
//! A frame is a big-endian `u32` byte length followed by that many payload bytes. The
//! points where channels legitimately differ are explicit parameters or left to the caller:
//!
//! * the largest accepted payload and whether an empty payload is valid ([`FrameLimits`]);
//! * what an end of stream means and how errors are reported: [`read_frame`] returns
//!   `Ok(None)` for a clean EOF at a frame boundary and keeps header failures
//!   ([`FrameError::Header`]) apart from payload failures ([`FrameError::Io`]), so each
//!   caller maps them to its own error type.
//!
//! The codec is `std::io` only: it is pure bytes, with no transport, peer or protocol type.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

use std::io::{self, Read, Write};

use thiserror::Error;

/// Size of the length prefix, in bytes.
const HEADER_BYTES: usize = 4;

/// The contract points that differ between channels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameLimits {
    max_bytes: usize,
    allow_empty: bool,
}

impl FrameLimits {
    /// Frames of at most `max_bytes` payload bytes; `allow_empty` says whether a
    /// zero-length payload is a valid frame.
    #[must_use]
    pub const fn new(max_bytes: usize, allow_empty: bool) -> Self {
        Self {
            max_bytes,
            allow_empty,
        }
    }

    fn admits(self, length: usize) -> bool {
        (length != 0 || self.allow_empty) && length <= self.max_bytes
    }

    fn rejection(self, length: usize) -> FrameError {
        if length > self.max_bytes {
            FrameError::TooLarge {
                bytes: length,
                limit: self.max_bytes,
            }
        } else {
            FrameError::Empty
        }
    }
}

/// Why a frame could not be written or read.
#[derive(Debug, Error)]
pub enum FrameError {
    /// The payload (or the length a peer declared) exceeds the limit.
    #[error("frame of {bytes} bytes exceeds the {limit} byte limit")]
    TooLarge { bytes: usize, limit: usize },
    /// A zero-length payload on a channel that does not allow it.
    #[error("empty frame")]
    Empty,
    /// I/O failed while reading the length prefix (after a first byte arrived, or on the
    /// first byte for a reason other than end of stream).
    #[error("frame header: {0}")]
    Header(io::Error),
    /// I/O failed while writing a frame or reading its payload.
    #[error("frame payload: {0}")]
    Io(io::Error),
}

/// Writes one framed payload and flushes it. Nothing is written when the payload violates
/// `limits`.
///
/// # Errors
///
/// [`FrameError::TooLarge`] or [`FrameError::Empty`] when the payload violates `limits`,
/// [`FrameError::Io`] when the writer fails.
pub fn write_frame(
    writer: &mut impl Write,
    payload: &[u8],
    limits: FrameLimits,
) -> Result<(), FrameError> {
    if !limits.admits(payload.len()) {
        return Err(limits.rejection(payload.len()));
    }
    let length = u32::try_from(payload.len()).map_err(|_| FrameError::TooLarge {
        bytes: payload.len(),
        limit: limits.max_bytes,
    })?;
    writer
        .write_all(&length.to_be_bytes())
        .map_err(FrameError::Io)?;
    writer.write_all(payload).map_err(FrameError::Io)?;
    writer.flush().map_err(FrameError::Io)
}

/// Reads one framed payload.
///
/// Returns `Ok(None)` on a clean EOF at a frame boundary (no byte of a new frame arrived).
///
/// # Errors
///
/// [`FrameError::TooLarge`] or [`FrameError::Empty`] when the declared length violates
/// `limits` (checked before any payload allocation), [`FrameError::Header`] when the length
/// prefix is cut off or unreadable, [`FrameError::Io`] when the payload is cut off or
/// unreadable.
pub fn read_frame(
    reader: &mut impl Read,
    limits: FrameLimits,
) -> Result<Option<Vec<u8>>, FrameError> {
    let mut header = [0_u8; HEADER_BYTES];
    loop {
        match reader.read(&mut header[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(FrameError::Header(error)),
        }
    }
    reader
        .read_exact(&mut header[1..])
        .map_err(FrameError::Header)?;
    let length = u32::from_be_bytes(header) as usize;
    if !limits.admits(length) {
        return Err(limits.rejection(length));
    }
    let mut payload = vec![0_u8; length];
    reader.read_exact(&mut payload).map_err(FrameError::Io)?;
    Ok(Some(payload))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const STRICT: FrameLimits = FrameLimits::new(8, false);
    const LENIENT: FrameLimits = FrameLimits::new(8, true);

    fn framed(length: usize, body: &[u8]) -> Vec<u8> {
        let mut bytes = u32::try_from(length).expect("fits").to_be_bytes().to_vec();
        bytes.extend_from_slice(body);
        bytes
    }

    #[test]
    fn exact_limit_round_trips_and_wire_format_is_u32_big_endian() {
        let payload = [7_u8; 8];
        let mut wire = Vec::new();
        write_frame(&mut wire, &payload, STRICT).expect("writes");
        assert_eq!(wire, framed(8, &payload));
        assert_eq!(
            read_frame(&mut wire.as_slice(), STRICT).expect("reads"),
            Some(payload.to_vec())
        );
    }

    #[test]
    fn one_past_the_limit_is_rejected_on_write_without_output() {
        let mut wire = Vec::new();
        let error = write_frame(&mut wire, &[0_u8; 9], LENIENT).expect_err("too large");
        assert!(matches!(error, FrameError::TooLarge { bytes: 9, limit: 8 }));
        assert!(wire.is_empty());
    }

    #[test]
    fn one_past_the_limit_is_rejected_on_read_before_the_payload() {
        // The payload is absent: a rejection must not try to read it.
        let wire = framed(9, &[]);
        let error = read_frame(&mut wire.as_slice(), LENIENT).expect_err("too large");
        assert!(matches!(error, FrameError::TooLarge { bytes: 9, limit: 8 }));
    }

    #[test]
    fn empty_payload_follows_the_limits() {
        let mut wire = Vec::new();
        assert!(matches!(
            write_frame(&mut wire, b"", STRICT),
            Err(FrameError::Empty)
        ));
        assert!(wire.is_empty());
        assert!(matches!(
            read_frame(&mut framed(0, &[]).as_slice(), STRICT),
            Err(FrameError::Empty)
        ));

        write_frame(&mut wire, b"", LENIENT).expect("empty allowed");
        assert_eq!(wire, framed(0, &[]));
        assert_eq!(
            read_frame(&mut wire.as_slice(), LENIENT).expect("reads"),
            Some(Vec::new())
        );
    }

    #[test]
    fn clean_eof_at_a_boundary_is_none() {
        assert!(
            read_frame(&mut [].as_slice(), STRICT)
                .expect("eof")
                .is_none()
        );
        // A second read after a full frame is also a clean EOF.
        let wire = framed(1, b"x");
        let mut reader = wire.as_slice();
        assert!(read_frame(&mut reader, STRICT).expect("frame").is_some());
        assert!(read_frame(&mut reader, STRICT).expect("eof").is_none());
    }

    #[test]
    fn eof_inside_the_prefix_is_a_header_error() {
        for cut in 1..HEADER_BYTES {
            let wire = framed(1, b"x");
            let error = read_frame(&mut Cursor::new(&wire[..cut]), STRICT).expect_err("cut");
            match error {
                FrameError::Header(io_error) => {
                    assert_eq!(io_error.kind(), io::ErrorKind::UnexpectedEof);
                }
                other => panic!("expected a header error, got {other:?}"),
            }
        }
    }

    #[test]
    fn eof_inside_the_payload_is_a_payload_error() {
        let wire = framed(4, b"ab");
        let error = read_frame(&mut wire.as_slice(), STRICT).expect_err("cut");
        match error {
            FrameError::Io(io_error) => {
                assert_eq!(io_error.kind(), io::ErrorKind::UnexpectedEof);
            }
            other => panic!("expected a payload error, got {other:?}"),
        }
    }

    #[test]
    fn an_interrupted_first_read_is_retried() {
        struct InterruptOnce<'a> {
            interrupted: bool,
            rest: &'a [u8],
        }
        impl Read for InterruptOnce<'_> {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                if !self.interrupted {
                    self.interrupted = true;
                    return Err(io::ErrorKind::Interrupted.into());
                }
                self.rest.read(buffer)
            }
        }
        let wire = framed(1, b"x");
        let mut reader = InterruptOnce {
            interrupted: false,
            rest: &wire,
        };
        assert_eq!(
            read_frame(&mut reader, STRICT).expect("reads"),
            Some(b"x".to_vec())
        );
    }
}
