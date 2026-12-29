//! Detached RuneWorkshop descriptor/socket shape only. Not a usability,
//! ownership, material, cooldown, or upgrade authorization check.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RerollShape {
    Unsupported,
    RetuneOnly,
    ReforgeAndRetune,
}

/// Given an observed catalog descriptor and socket bytes, classify the
/// source's static reforge/retune branch. No randomness or result selection.
pub fn observe_reroll_shape(source: Option<&[u32; 8]>, sockets: &[u8]) -> RerollShape {
    let Some(row) = source else {
        return RerollShape::Unsupported;
    };
    if sockets.len() != 3
        || sockets.iter().any(|v| !(1..=5).contains(v))
        || sockets[0] == sockets[1]
        || sockets[0] == sockets[2]
        || sockets[1] == sockets[2]
    {
        return RerollShape::Unsupported;
    }
    match (row[1], row[2]) {
        (1, 2 | 3) => RerollShape::ReforgeAndRetune,
        (2, 2 | 3) => RerollShape::RetuneOnly,
        _ => RerollShape::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_reroll_socket_order_and_cardinality() {
        let source = [1, 1, 3, 0, 1, 7, 95, 0];
        let mut legal = 0;
        for a in 1..=5 {
            for b in 1..=5 {
                for c in 1..=5 {
                    let expected = a != b && b != c && a != c;
                    let result = observe_reroll_shape(Some(&source), &[a, b, c]);
                    assert_eq!(result == RerollShape::ReforgeAndRetune, expected);
                    legal += usize::from(expected);
                }
            }
        }
        assert_eq!(legal, 60);
        for sockets in [
            &[][..],
            &[1, 2][..],
            &[1, 2, 3, 4][..],
            &[0, 1, 2][..],
            &[1, 2, 6][..],
        ] {
            assert_eq!(
                observe_reroll_shape(Some(&source), sockets),
                RerollShape::Unsupported
            );
        }
        assert_eq!(
            observe_reroll_shape(None, &[1, 2, 3]),
            RerollShape::Unsupported
        );
    }
}
