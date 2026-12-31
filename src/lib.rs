//! Frame successive byte chunks into candidate AIS lines.
//!
//! This crate holds a buffer across calls. A complete stream line starts
//! with `!` and ends at `\n`. The yielded string strips a trailing `\r` and
//! does not include the terminator. The crate does not open a serial port,
//! check a checksum, decode AIS bits, or emit MMSI or position. A framed
//! `!` line is not a checksum proof. One yielded line is not a complete
//! multi-fragment AIS message.
//!
//! ```
//! use ais_lines::AisLines;
//!
//! let mut lines = AisLines::new();
//! let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n");
//! assert!(framed.error.is_none());
//! assert_eq!(framed.lines, vec!["!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C"]);
//! ```

#![forbid(unsafe_code)]

use std::fmt;

/// Incomplete buffer cap, in bytes, without counting the newline.
///
/// IEC 61162-1 still wraps AIS in an NMEA-style sentence whose usual
/// maximum is 82 characters including `!` and the `<CR><LF>` terminator.
/// This crate refuses unbounded growth at 82 bytes of payload still
/// waiting for `\n`. The cap matches `nmea-lines`.
pub const MAX_INCOMPLETE_BYTES: usize = 82;

/// Why a chunk could not finish framing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// The incomplete buffer grew past [`MAX_INCOMPLETE_BYTES`] without `\n`.
    Overlong { len: usize },
    /// A `!` candidate contained a byte other than ASCII, `\r`, or `\n`.
    NonAscii { byte: u8 },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Overlong { len } => write!(
                f,
                "buffer exceeded {MAX_INCOMPLETE_BYTES} bytes without a newline ({len} bytes)"
            ),
            FrameError::NonAscii { byte } => {
                write!(f, "non-ASCII payload byte 0x{byte:02X}")
            }
        }
    }
}

impl std::error::Error for FrameError {}

/// Result of feeding one chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushResult {
    /// Complete `!` candidate lines from this chunk, in order.
    /// Each string starts with `!` and has the trailing `\r` and `\n` removed.
    pub lines: Vec<String>,
    /// Set when an incomplete line was refused. The buffer is empty after
    /// an error. `lines` never contains a partial line.
    pub error: Option<FrameError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Idle,
    Bang,
    Dollar,
}

/// Holds leftover bytes between chunk calls.
#[derive(Clone, Debug)]
pub struct AisLines {
    buf: Vec<u8>,
    mode: Mode,
    discarded: u64,
    skipped_dollar: u64,
}

impl Default for AisLines {
    fn default() -> Self {
        Self::new()
    }
}

impl AisLines {
    /// Start with an empty buffer.
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            mode: Mode::Idle,
            discarded: 0,
            skipped_dollar: 0,
        }
    }

    /// Bytes discarded because they sat before `!` or `$`.
    pub fn discarded_bytes(&self) -> u64 {
        self.discarded
    }

    /// Completed `$` lines that were skipped. NMEA 0183 stays a different family.
    pub fn skipped_dollar_lines(&self) -> u64 {
        self.skipped_dollar
    }

    /// Bytes currently held for an incomplete line.
    pub fn pending_len(&self) -> usize {
        self.buf.len()
    }

    /// Feed the next chunk. A chunk may be empty, partial, or several
    /// lines long.
    pub fn push(&mut self, chunk: &[u8]) -> PushResult {
        let mut lines = Vec::new();
        let mut error = None;

        for &byte in chunk {
            match self.mode {
                Mode::Idle => self.take_idle(byte),
                Mode::Bang | Mode::Dollar => {
                    if let Some(err) = self.take_framed(byte, &mut lines) {
                        if error.is_none() {
                            error = Some(err);
                        }
                    }
                }
            }
        }

        PushResult { lines, error }
    }

    fn take_idle(&mut self, byte: u8) {
        match byte {
            b'!' => {
                self.buf.clear();
                self.buf.push(byte);
                self.mode = Mode::Bang;
            }
            b'$' => {
                self.buf.clear();
                self.buf.push(byte);
                self.mode = Mode::Dollar;
            }
            _ => {
                self.discarded += 1;
            }
        }
    }

    fn take_framed(&mut self, byte: u8, lines: &mut Vec<String>) -> Option<FrameError> {
        if byte == b'\n' {
            self.finish_line(lines);
            return None;
        }

        if self.mode == Mode::Bang && !byte.is_ascii() {
            self.reset_line();
            return Some(FrameError::NonAscii { byte });
        }

        self.buf.push(byte);
        if self.buf.len() > MAX_INCOMPLETE_BYTES {
            let len = self.buf.len();
            self.reset_line();
            return Some(FrameError::Overlong { len });
        }
        None
    }

    fn finish_line(&mut self, lines: &mut Vec<String>) {
        if self.buf.last() == Some(&b'\r') {
            self.buf.pop();
        }
        match self.mode {
            Mode::Bang => {
                // `!` lines are ASCII because non-ASCII payload bytes are refused
                // as they arrive. The yielded string is a candidate, not a proof.
                let line = String::from_utf8(self.buf.clone())
                    .expect("bang candidate is ASCII after framing");
                lines.push(line);
            }
            Mode::Dollar => {
                self.skipped_dollar += 1;
            }
            Mode::Idle => {}
        }
        self.reset_line();
    }

    fn reset_line(&mut self) {
        self.buf.clear();
        self.mode = Mode::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chunk_yields_nothing() {
        let mut lines = AisLines::new();
        let framed = lines.push(b"");
        assert!(framed.lines.is_empty());
        assert!(framed.error.is_none());
        assert_eq!(lines.pending_len(), 0);
    }

    #[test]
    fn bad_checksum_still_yields_the_candidate() {
        let mut lines = AisLines::new();
        let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*00\r\n");
        assert_eq!(
            framed.lines,
            vec!["!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*00"]
        );
        assert!(framed.error.is_none());
    }

    #[test]
    fn eighty_two_bytes_without_newline_stay_buffered() {
        let mut lines = AisLines::new();
        let mut payload = vec![b'!'];
        payload.extend(std::iter::repeat(b'A').take(MAX_INCOMPLETE_BYTES - 1));
        assert_eq!(payload.len(), MAX_INCOMPLETE_BYTES);
        let framed = lines.push(&payload);
        assert!(framed.lines.is_empty());
        assert!(framed.error.is_none());
        assert_eq!(lines.pending_len(), MAX_INCOMPLETE_BYTES);
    }
}
