use std::io::Read;
#[path = "appearance.rs"]
pub(crate) mod appearance;
pub fn compare_entry_frame(mut actual: Vec<u8>, expected: Vec<u8>, label: &str) {
    assert_eq!(&actual[..3], &expected[..3], "entry kind {label}");
    let opcode = u16::from_le_bytes(actual[1..3].try_into().unwrap());
    if actual[0] == 0 && opcode == 342 {
        assert_eq!(
            &actual[7..16],
            &expected[7..16],
            "compressed header {label}"
        );
        let mut rust = Vec::new();
        let mut csharp = Vec::new();
        flate2::read::ZlibDecoder::new(&actual[16..])
            .read_to_end(&mut rust)
            .unwrap();
        flate2::read::ZlibDecoder::new(&expected[16..])
            .read_to_end(&mut csharp)
            .unwrap();
        assert_eq!(rust, csharp, "compressed quest content {label}");
        return;
    }
    assert_eq!(
        actual.len(),
        expected.len(),
        "entry size {label} opcode {opcode}"
    );
    if actual[0] == 0 && opcode == 1 {
        let time = |frame: &[u8]| {
            let raw = frame[29..34]
                .iter()
                .map(|b| b.rotate_right(2) ^ 0xb5)
                .collect::<Vec<_>>();
            raw.iter()
                .enumerate()
                .fold(0u64, |n, (i, b)| n | (u64::from(*b & 127) << (i * 7)))
        };
        assert!(
            time(&actual).abs_diff(time(&expected)) <= 3,
            "entry channel timestamp {label}"
        );
        actual[29..34].copy_from_slice(&expected[29..34]);
        // The timestamp participates in native integrity; its encoder has
        // independent original-source vectors in the transport suite.
        actual[7..11].copy_from_slice(&expected[7..11]);
    }
    if actual[0] == 0 && matches!(opcode, 2 | 13) && actual.get(16) == Some(&1) {
        let before = dof100_wire::checksum(&actual[11..]);
        assert_eq!(
            before,
            u32::from_le_bytes(actual[7..11].try_into().unwrap()),
            "native appearance frame checksum"
        );
        if appearance::normalize(&mut actual[16..], &expected[16..], opcode == 2) {
            actual[7..11].copy_from_slice(&expected[7..11]);
        }
    }
    if actual[0] == 0 && matches!(opcode, 1755 | 66) {
        assert_eq!(
            dof100_wire::checksum(&actual[11..]),
            u32::from_le_bytes(actual[7..11].try_into().unwrap()),
            "native premium frame checksum {label}"
        );
        let offsets = if opcode == 1755 {
            assert_eq!(actual[16], expected[16], "active contract count {label}");
            assert_eq!(actual.len(), 17 + usize::from(actual[16]) * 9);
            (0..usize::from(actual[16]))
                .map(|index| 18 + index * 9)
                .collect::<Vec<_>>()
        } else {
            assert_eq!(actual.len(), 27);
            assert_eq!(
                &actual[16..19],
                &expected[16..19],
                "contract update selector {label}"
            );
            vec![19]
        };
        for at in offsets {
            let seconds = u64::from_le_bytes(actual[at..at + 8].try_into().unwrap());
            let original = u64::from_le_bytes(expected[at..at + 8].try_into().unwrap());
            if original == u64::from(u32::MAX) {
                assert_eq!(seconds, original, "solo perk sentinel {label}");
            } else {
                assert!(
                    seconds.abs_diff(original) <= 3,
                    "contract countdown {label}"
                );
            }
            actual[at..at + 8].copy_from_slice(&expected[at..at + 8]);
        }
        actual[7..11].copy_from_slice(&expected[7..11]);
    }
    for (at, (&a, &e)) in actual.iter().zip(&expected).enumerate().skip(16) {
        assert_eq!(a, e, "entry byte {at} {label} opcode {opcode}");
    }
    assert_eq!(
        &actual[..16],
        &expected[..16],
        "entry header {label} opcode {opcode}"
    );
}
