//! Fixed fd72 Grave Tower room ordinal observation. This is not a run,
//! actor, route entry, movement command, quest fact, reward or authority.
//! Source: GraveTowerCN.cs RoomIndex, GraveTowerCN.Pvf.cs Max=100.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GraveTowerFloorDisplay {
    pub observed_floor: u8,
    pub room_ordinal: u8,
}

/// Accept only a previously observed floor. No next floor is produced.
pub fn observed_floor_display(floor: Option<u8>) -> Option<GraveTowerFloorDisplay> {
    let floor = floor?;
    let room_ordinal = match floor {
        0 => 0,
        1..=99 => (floor - 1) % 10 + 1,
        100 => 11,
        _ => return None,
    };
    Some(GraveTowerFloorDisplay {
        observed_floor: floor,
        room_ordinal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_original_grave_ordinary_floor_ordinals() {
        let original_group = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        for (i, &ordinal) in original_group.iter().cycle().take(99).enumerate() {
            let floor = u8::try_from(i + 1).unwrap();
            assert_eq!(
                observed_floor_display(Some(floor)),
                Some(GraveTowerFloorDisplay {
                    observed_floor: floor,
                    room_ordinal: ordinal,
                })
            );
        }
    }

    #[test]
    fn fixed_original_opening_summit_and_adjacent_boundaries() {
        for (floor, ordinal) in [
            (0, 0),
            (1, 1),
            (10, 10),
            (11, 1),
            (90, 10),
            (91, 1),
            (99, 9),
            (100, 11),
        ] {
            assert_eq!(
                observed_floor_display(Some(floor)),
                Some(GraveTowerFloorDisplay {
                    observed_floor: floor,
                    room_ordinal: ordinal,
                })
            );
        }
        assert!(observed_floor_display(None).is_none());
        assert!(observed_floor_display(Some(101)).is_none());
        assert!(observed_floor_display(Some(u8::MAX)).is_none());
    }
}
