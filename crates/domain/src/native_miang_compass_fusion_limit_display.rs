//! Fixed fd72 compass fusion-limit description (not a fusion operation).
//! MiangCatalog.cs FusionLimit uses existing floor descriptor NormalCount
//! times FollowerCount. The eighteen pairs are from the pinned public
//! miang-catalog.json.gz table. This neither generates nor changes attributes.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedFloorCounts {
    pub floor: u8,
    pub normal_count: u8,
    pub follower_count: u8,
}

const SOURCE_FLOOR_COUNTS: [(u8, u8); 18] = [
    (32, 1),
    (38, 1),
    (45, 1),
    (47, 2),
    (49, 3),
    (52, 4),
    (53, 5),
    (56, 6),
    (57, 7),
    (58, 8),
    (59, 9),
    (61, 10),
    (64, 11),
    (67, 12),
    (70, 13),
    (73, 14),
    (76, 15),
    (79, 16),
];

/// Describe a source bound only for an independently observed matching
/// descriptor. Does not compute a new current power, credit, monster
/// quantity, ticket, outcome, or indication that fusion is permitted.
pub fn describe_observed_fusion_limit(observed: Option<ObservedFloorCounts>) -> Option<u16> {
    let observed = observed?;
    let expected = SOURCE_FLOOR_COUNTS.get(usize::from(observed.floor.checked_sub(1)?))?;
    if *expected != (observed.normal_count, observed.follower_count) {
        return None;
    }
    Some(u16::from(observed.normal_count) * u16::from(observed.follower_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_source_all_eighteen_descriptor_limits() {
        let original = [
            (1, 32, 1, 32),
            (2, 38, 1, 38),
            (3, 45, 1, 45),
            (4, 47, 2, 94),
            (5, 49, 3, 147),
            (6, 52, 4, 208),
            (7, 53, 5, 265),
            (8, 56, 6, 336),
            (9, 57, 7, 399),
            (10, 58, 8, 464),
            (11, 59, 9, 531),
            (12, 61, 10, 610),
            (13, 64, 11, 704),
            (14, 67, 12, 804),
            (15, 70, 13, 910),
            (16, 73, 14, 1022),
            (17, 76, 15, 1140),
            (18, 79, 16, 1264),
        ];
        for (floor, normal_count, follower_count, expected) in original {
            assert_eq!(
                describe_observed_fusion_limit(Some(ObservedFloorCounts {
                    floor,
                    normal_count,
                    follower_count
                })),
                Some(expected)
            );
        }
    }

    #[test]
    fn unknown_floor_or_mismatching_descriptor_is_not_inferred() {
        assert!(describe_observed_fusion_limit(None).is_none());
        for (floor, normal_count, follower_count) in [
            (0, 32, 1),
            (19, 79, 16),
            (255, 79, 16),
            (1, 38, 1),
            (1, 32, 2),
            (18, 79, 15),
            (18, 79, 0),
            (18, 255, 255),
        ] {
            assert!(
                describe_observed_fusion_limit(Some(ObservedFloorCounts {
                    floor,
                    normal_count,
                    follower_count
                }))
                .is_none()
            );
        }
    }
}
