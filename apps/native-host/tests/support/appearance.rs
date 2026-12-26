// Only the original countdown words use the real source clock. Every other
// byte, including absolute expiry, dye lengths, row boundaries and tails,
// remains part of the exact comparison.
fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
fn countdown(actual: &mut [u8], expected: &[u8], at: usize) -> bool {
    let a = word(actual, at);
    let e = word(expected, at);
    if a == e {
        return false;
    }
    assert!(
        !matches!(a, 0 | u32::MAX) && !matches!(e, 0 | u32::MAX),
        "avatar validity changed"
    );
    assert!(a.abs_diff(e) <= 3, "original avatar clock {a} vs {e}");
    actual[at..at + 4].copy_from_slice(&expected[at..at + 4]);
    true
}
pub fn normalize(actual: &mut [u8], expected: &[u8], actor: bool) -> bool {
    assert_eq!(actual.len(), expected.len());
    let mut changed = false;
    if actor {
        assert_eq!(actual[0], 1);
        assert_eq!(expected[0], 1);
        assert_eq!(actual[133], expected[133]);
        let mut at = 134;
        for _ in 0..expected[133] {
            let slot = expected[at];
            assert_eq!(actual[at], slot);
            let length = if slot <= 11 {
                changed |= countdown(actual, expected, at + 5);
                let socket = word(expected, at + 30) as usize;
                let dye = word(expected, at + 34 + socket) as usize;
                123 + socket + dye
            } else if matches!(slot, 26 | 33) {
                119
            } else {
                let emblems = expected[at + 35] as usize * 4;
                let seal = expected[at + 38 + emblems] as usize;
                115 + emblems + if seal > 0 { 3 * seal + 2 } else { 0 }
            };
            at += length;
            assert!(at <= expected.len(), "complete original actor row");
        }
    } else {
        assert_eq!(actual[..5], expected[..5]);
        let count = u16::from_le_bytes(expected[3..5].try_into().unwrap());
        let mut at = 5;
        for _ in 0..count {
            changed |= countdown(actual, expected, at + 6);
            let socket = word(expected, at + 153) as usize;
            let dye = word(expected, at + 157 + socket) as usize;
            at += 165 + socket + dye;
            assert!(at <= expected.len(), "complete original avatar bag row");
        }
        assert_eq!(at, expected.len(), "no unparsed avatar bag suffix");
    }
    changed
}
