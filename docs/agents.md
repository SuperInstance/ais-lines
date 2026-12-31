# ais-lines agent contract

## Call

- `AisLines::new()`
- `AisLines::push(chunk: &[u8]) -> PushResult`
- `AisLines::discarded_bytes() -> u64`
- `AisLines::skipped_dollar_lines() -> u64`
- `AisLines::pending_len() -> usize`
- `MAX_INCOMPLETE_BYTES` is `82`

`PushResult` has `lines: Vec<String>` and `error: Option<FrameError>`.

## Success

Each string in `lines` starts with `!`. The stream line ended at `\n`. A trailing `\r` was stripped. The terminator is not part of the yielded string. A bad checksum still yields the candidate. One yielded line is one framed sentence.

## Failure

`FrameError::Overlong { len }` means the incomplete buffer grew past 82 bytes without a newline. The display text is `buffer exceeded 82 bytes without a newline ({len} bytes)`. The buffer is cleared. No partial line is yielded. A later chunk can start a new line.

`FrameError::NonAscii { byte }` means a `!` payload byte was not ASCII. `\r` and `\n` are allowed as terminators. The buffer is cleared. No partial line is yielded.

On either error, `lines` may still hold `!` lines that completed earlier in the same chunk.

## Invariants

- The buffer survives across `push` calls.
- A line with no newline stays buffered and is not yielded.
- Bytes before `!` or `$` are discarded and counted.
- A completed `$` line is skipped and counted. It is not an AIS line.
- This crate does not check a checksum, decode AIS bits, emit MMSI, or emit position.
- This crate does not open a serial port, set a baud rate, or reconnect.
- A framed `!` line is not a checksum proof.
- One yielded line is not a complete multi-fragment AIS message.
- `nmea-lines` yields `$` and skips `!`. It does not yield AIS.

## Out of scope

Serial I/O, checksum verification, six-bit AIS decoding, multi-fragment reassembly, MMSI or position lifting, fact emission, and query answering. Those jobs belong to the caller or to a later crate. `nmea-lines` remains the `$` framer.

## does-not-prove

A yielded `!` line does not prove that the checksum is good.

A yielded `!` line does not prove that the payload decoded, that an MMSI is present, or that a position was recovered.

One yielded line does not prove that a multi-fragment AIS message is complete.

Skipping a `$` line does not prove that the `$` line was valid NMEA.
