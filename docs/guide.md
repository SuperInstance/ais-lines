# ais-lines guide

## Why framing is a separate crate

A boat feed is a stream of bytes. One `read` is not one AIS line. A line may split across reads, and one read may hold two lines. A decoder that wants one sentence still needs a buffer that waits for `\n`. This crate does not open a serial port.

`ais-lines` is that buffer. The caller still owns the device: open, baud, and reconnect stay outside this crate.

`nmea-lines` is the sibling framer for `$` sentences. It yields `$` and skips `!`. This crate yields `!` and skips `$`. `nmea-lines` does not yield AIS.

## What a yielded line is

The framer looks for `!`, then for `\n`. Bytes before `!` or `$` are discarded and counted. When `\n` arrives, a trailing `\r` is stripped. The yielded string starts with `!` and does not include `\r` or `\n`.

```text
chunk:  !AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n
yield:  !AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C
```

A line with no newline stays in the buffer. The next chunk continues that line.

Two AIS lines in one chunk yield two lines, in order.

## Checksum is not this crate's job

`!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*00` is a complete candidate. This crate yields it. A later decoder is the crate that can refuse a bad checksum. A framed `!` line is not a checksum proof.

The framer also does not decode six-bit AIS payload, emit MMSI, or emit position.

## One line is not a complete multi-fragment message

AIS type 5 and some other messages arrive as two or more `!AIVDM` sentences. The fragment count and fragment number live in the comma fields. This crate yields each completed `!` line on its own. One yielded line is not a complete multi-fragment AIS message. Reassembly belongs to a later crate or to the caller.

## NMEA uses `$`

NMEA 0183 sentences start with `$`. AIS sentences such as `!AIVDM` start with `!`. This crate treats `$` as a different family. A completed `$` line is skipped and counted in `skipped_dollar_lines`. It is not yielded as an AIS line.

Bytes before `$` are discarded and counted, the same way as bytes before `!`.

## The 82-byte cap

An incomplete buffer may hold at most 82 bytes. The 83rd byte without a newline is `FrameError::Overlong { len: 83 }`. The display text is:

```text
buffer exceeded 82 bytes without a newline (83 bytes)
```

The buffer is cleared. The partial line is not yielded. A later chunk can start a new line.

IEC 61162-1 still wraps AIS in an NMEA-style sentence whose usual maximum is 82 characters including `!` and `<CR><LF>`. The cap here stays 82, matching `nmea-lines`: 82 bytes waiting for a newline.

## Non-ASCII payload

After `!`, a byte that is not ASCII is `FrameError::NonAscii`. `\r` and `\n` are ASCII terminators. The incomplete line is cleared and is not yielded. Non-ASCII bytes before `!` or `$` are discarded as junk and counted.

## Worked split

```text
push 1: !AIVDM,1
push 2: ,1,,A,15M67FC0
push 3: 00G?ufbE`FepT@3n@,0*5C\r\n
```

The first two pushes yield nothing. The third yields `!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C`.

## Composition with a later decoder

1. Read bytes from the caller-owned device or file.
2. `push` each chunk into `AisLines`.
3. Pass each yielded `!` line to a decoder if you need bits, MMSI, or position.
4. Keep rejected lines out of the fact store.

The framer and the decoder stay separate so a split read cannot be mistaken for a checksum pass, and a checksum pass cannot be mistaken for a decoded vessel report.
