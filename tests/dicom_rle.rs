//! RLE Lossless DICOM images (PS3.5, annex G), encoded by hand.

use dataviz::plot::dicom::{write_test_slice, Slice};

const EXPLICIT_LE: &[u8] = b"1.2.840.10008.1.2.1";
const RLE: &[u8] = b"1.2.840.10008.1.2.5";

/// A 4 × 2 file of RLE Lossless frames, and where its pixel data starts.
fn rle_file(frames: &[Vec<u8>]) -> (Vec<u8>, usize) {
    let mut b = write_test_slice(2, 4, 0.0, &[0; 8], 2.0, -1.0);
    // Drop the uncompressed pixel data (12-byte head, 8 × 2 bytes).
    b.truncate(b.len() - 28);
    let uid = b
        .windows(EXPLICIT_LE.len())
        .position(|w| w == EXPLICIT_LE)
        .unwrap();
    b[uid..uid + RLE.len()].copy_from_slice(RLE);
    // Number of frames.
    b.extend([0x28, 0x00, 0x08, 0x00]);
    b.extend(b"IS\x02\x00");
    b.extend(format!("{} ", frames.len()).as_bytes());
    let start = b.len();
    b.extend([0xE0, 0x7F, 0x10, 0x00]);
    b.extend(b"OB");
    b.extend([0, 0, 0xFF, 0xFF, 0xFF, 0xFF]);
    // An empty basic offset table, the frames, the delimiter.
    b.extend([0xFE, 0xFF, 0x00, 0xE0, 0, 0, 0, 0]);
    for f in frames {
        b.extend([0xFE, 0xFF, 0x00, 0xE0]);
        b.extend((f.len() as u32).to_le_bytes());
        b.extend(f);
    }
    b.extend([0xFE, 0xFF, 0xDD, 0xE0, 0, 0, 0, 0]);
    (b, start)
}

/// An RLE frame of two segments: the high bytes, then the low bytes.
fn rle_frame(high: &[u8], low: &[u8]) -> Vec<u8> {
    let mut f: Vec<u8> = Vec::new();
    for word in [2, 64, 64 + high.len() as u32] {
        f.extend(word.to_le_bytes());
    }
    f.resize(64, 0);
    f.extend(high);
    f.extend(low);
    f
}

fn rle_frames() -> Vec<Vec<u8>> {
    vec![
        // 1, 1, 1, 1, -2, 300, 5, 258: runs, literals, a pad byte in the
        // first segment and a no-op (0x80) in the second.
        rle_frame(
            &[0xFD, 0x00, 0x03, 0xFF, 0x01, 0x00, 0x01, 0x00],
            &[0xFD, 0x01, 0x80, 0x03, 0xFE, 0x2C, 0x05, 0x02],
        ),
        // Eight times 7.
        rle_frame(&[0xF9, 0x00], &[0xF9, 0x07]),
    ]
}

#[test]
fn reads_rle_lossless_frames() {
    let (b, _) = rle_file(&rle_frames());
    let s = Slice::parse(&b).unwrap();
    assert_eq!((s.size, s.frames), ([4, 2], 2));
    // Rescaled: value * 2 - 1.
    let first = [1.0, 1.0, 1.0, 1.0, -5.0, 599.0, 9.0, 515.0];
    assert_eq!(s.values[..8], first);
    assert_eq!(s.values[8..], [13.0; 8]);
}

#[test]
fn bad_rle_is_an_error_not_a_panic() {
    let (b, start) = rle_file(&rle_frames());
    for cut in 0..b.len() {
        assert!(Slice::parse(&b[..cut]).is_err(), "cut at {cut}");
    }
    for i in start..b.len() {
        let mut bad = b.clone();
        bad[i] ^= 0xFF;
        let _ = Slice::parse(&bad);
    }
    // A segment that ends before the image does.
    let (b, _) = rle_file(&[rle_frame(&[0xF9, 0x00], &[0xFA, 0x07])]);
    assert!(Slice::parse(&b).is_err());
}
