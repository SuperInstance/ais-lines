# ais-lines

`ais-lines` turns successive byte chunks into candidate AIS lines. The crate holds a buffer across calls. A chunk may be empty, a partial line, or several lines. A yielded line starts with `!`. The stream line ends at `\n`. A trailing `\r` is stripped. The yielded string does not include the terminator.

This is a framer. It does not open a serial port, set a baud rate, or reconnect. It does not check a checksum, decode AIS bits, or emit MMSI or position. A framed `!` line is not a checksum proof. One yielded line is not a complete multi-fragment AIS message.

`nmea-lines` frames `$` sentences and skips `!` lines. This crate does the inverse: it yields `!` lines and skips `$` lines. `nmea-lines` does not yield AIS.

## Install

```sh
cargo add ais-lines
```

Library name: `ais_lines`.

## Level 1 — frame one line

```rust
use ais_lines::AisLines;

let mut lines = AisLines::new();
let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n");
assert_eq!(framed.lines, vec!["!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C"]);
```

The same line may arrive in three reads. The buffer keeps the unfinished prefix until `\n` arrives.

## Level 2 — junk, NMEA, and the length cap

Bytes before `!` or `$` are discarded and counted. `discarded_bytes` is that count.

A completed line that starts with `$` is NMEA 0183, a different family. This crate skips those lines and counts them in `skipped_dollar_lines`. It does not yield them as AIS.

A line with no newline stays buffered and is not yielded. If the incomplete buffer exceeds 82 bytes without a newline, `push` reports `FrameError::Overlong`, clears the buffer, and yields no partial line. A later chunk can start a new line.

A `!` payload byte that is not ASCII, other than the `\r` and `\n` terminators, is `FrameError::NonAscii`. The incomplete line is cleared and is not yielded.

## Level 3 — keep framing separate from decoding

```rust
use ais_lines::AisLines;

let mut lines = AisLines::new();
let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n");
for line in &framed.lines {
    println!("candidate: {line}");
}
```

A bad checksum still yields the candidate line. A later decoder is the crate that refuses it. Framing and decoding stay separate so a split read cannot be mistaken for a checksum pass, and one `!AIVDM` fragment cannot be mistaken for a complete multi-fragment AIS message.

## Level 4 — what a framed line does not prove

A complete `!` line shows that the bytes started with `!` and ended at `\n`. It does not show that the checksum matches, that the talker is the device you meant, that the six-bit payload is well formed, or that MMSI and position were decoded. One yielded line is one framed sentence. A multi-fragment AIS message can take two or more `!AIVDM` lines. This crate only frames.

The battle tests split one `!AIVDM` line across three chunks, take two AIS lines from one chunk, count leading junk, hold a line with no newline, refuse an overlong buffer, start a new line from a later chunk after `Overlong`, skip `$SDDPT`, yield one fragment of a two-fragment sentence as a candidate only, and refuse a non-ASCII payload.

## For agents

1. Call `AisLines::push` with each chunk. Do not treat a missing newline as a line.
2. Treat each yielded `!` line as a candidate. Do not decode MMSI or position here.
3. On `FrameError`, record the error. The buffer is already clear. Do not yield the partial bytes.
4. Count `$` lines as skipped NMEA. Do not yield them as AIS. `nmea-lines` yields `$` and skips `!`.
5. Read [docs/guide.md](docs/guide.md) for the framing rules and [docs/agents.md](docs/agents.md) for the call contract.

## License

MIT OR Apache-2.0.
