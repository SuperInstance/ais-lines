use ais_lines::{AisLines, FrameError, MAX_INCOMPLETE_BYTES};

const AIVDM: &[u8] = b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n";
const AIVDM_LINE: &str = "!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C";
const DPT: &[u8] = b"$SDDPT,1.50,0.0*63\r\n";

#[test]
fn three_chunks_yield_one_aivdm_line_without_cr() {
    let mut lines = AisLines::new();
    let first = lines.push(&AIVDM[..8]);
    assert!(first.lines.is_empty());
    assert!(first.error.is_none());
    let second = lines.push(&AIVDM[8..24]);
    assert!(second.lines.is_empty());
    assert!(second.error.is_none());
    let third = lines.push(&AIVDM[24..]);
    assert_eq!(third.lines, vec![AIVDM_LINE]);
    assert!(!third.lines[0].contains('\r'));
    assert!(third.error.is_none());
}

#[test]
fn two_ais_lines_in_one_chunk_yield_two_lines() {
    let mut lines = AisLines::new();
    let framed = lines.push(
        b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n!AIVDM,1,1,,B,15M67FC000G?ufbE`FepT@3n@,0*5F\r\n",
    );
    assert_eq!(
        framed.lines,
        vec![
            "!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C",
            "!AIVDM,1,1,,B,15M67FC000G?ufbE`FepT@3n@,0*5F"
        ]
    );
    assert!(framed.error.is_none());
}

#[test]
fn leading_junk_is_counted_and_the_line_is_yielded() {
    let mut lines = AisLines::new();
    let framed = lines.push(b"xx!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n");
    assert_eq!(framed.lines, vec![AIVDM_LINE]);
    assert_eq!(lines.discarded_bytes(), 2);
    assert!(framed.error.is_none());
}

#[test]
fn a_line_with_no_newline_stays_buffered() {
    let mut lines = AisLines::new();
    let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C");
    assert!(framed.lines.is_empty());
    assert!(framed.error.is_none());
    assert_eq!(
        lines.pending_len(),
        b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C".len()
    );
}

#[test]
fn overlong_line_without_newline_errors_and_yields_nothing() {
    let mut lines = AisLines::new();
    let mut payload = vec![b'!'];
    payload.extend(std::iter::repeat(b'X').take(MAX_INCOMPLETE_BYTES));
    assert_eq!(payload.len(), MAX_INCOMPLETE_BYTES + 1);
    let framed = lines.push(&payload);
    assert!(framed.lines.is_empty());
    assert_eq!(
        framed.error,
        Some(FrameError::Overlong {
            len: MAX_INCOMPLETE_BYTES + 1
        })
    );
    assert_eq!(
        framed.error.as_ref().unwrap().to_string(),
        "buffer exceeded 82 bytes without a newline (83 bytes)"
    );
    assert_eq!(lines.pending_len(), 0);
}

#[test]
fn a_later_chunk_after_overlong_starts_a_new_line() {
    let mut lines = AisLines::new();
    let mut payload = vec![b'!'];
    payload.extend(std::iter::repeat(b'X').take(MAX_INCOMPLETE_BYTES));
    assert_eq!(payload.len(), MAX_INCOMPLETE_BYTES + 1);
    let overlong = lines.push(&payload);
    assert!(overlong.lines.is_empty());
    assert_eq!(
        overlong.error,
        Some(FrameError::Overlong {
            len: MAX_INCOMPLETE_BYTES + 1
        })
    );
    assert_eq!(lines.pending_len(), 0);

    let later = lines.push(AIVDM);
    assert_eq!(later.lines, vec![AIVDM_LINE]);
    assert!(later.error.is_none());
    assert_eq!(lines.pending_len(), 0);
}

#[test]
fn dollar_line_is_not_yielded_as_an_ais_line() {
    let mut lines = AisLines::new();
    let framed = lines.push(DPT);
    assert!(framed.lines.is_empty());
    assert!(framed.error.is_none());
    assert_eq!(lines.skipped_dollar_lines(), 1);
}

#[test]
fn yielded_line_is_one_fragment_not_a_decoded_message() {
    let mut lines = AisLines::new();
    let framed = lines.push(b"!AIVDM,2,1,3,A,55?MbV02;H;s<HtKR20EHE:0@T4@Dn2222222216L961O5Gf0NSQEp6ClRp8,0*1C\r\n");
    assert_eq!(
        framed.lines,
        vec!["!AIVDM,2,1,3,A,55?MbV02;H;s<HtKR20EHE:0@T4@Dn2222222216L961O5Gf0NSQEp6ClRp8,0*1C"]
    );
    assert!(framed.error.is_none());
    assert!(framed.lines[0].starts_with("!AIVDM,2,1,"));
}

#[test]
fn non_ascii_payload_is_refused() {
    let mut lines = AisLines::new();
    let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?\xfffbE`FepT@3n@,0*5C\r\n");
    assert!(framed.lines.is_empty());
    assert_eq!(framed.error, Some(FrameError::NonAscii { byte: 0xff }));
    assert_eq!(lines.pending_len(), 0);
}
