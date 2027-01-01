//! Fixed public fd72 GrowthDungeons.Fame.cs set-link contribution only.
//! No current character, inventory, ownership, equip operation, attribute
//! write, complete fame, admission, or route permission is produced.

/// An independently observed worn-template row in original source order.
/// A complete ordered list is necessary for the original first-slot rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornSetTemplate {
    pub slot: u8,
    pub template: u32,
}

// Original [add equiped value] groups. Multiple pants in one group
// satisfy its pants component only once.
const LINKS: [(u32, u32, [u32; 5]); 5] = [
    (
        100322828,
        100345354,
        [100120733, 100130754, 100100848, 100140565, 100110797],
    ),
    (
        100322827,
        100345353,
        [100140566, 100100849, 100120739, 100130753, 100110791],
    ),
    (
        100322829,
        100345355,
        [100140567, 100100850, 100120740, 100130747, 100110798],
    ),
    (
        100322826,
        100345352,
        [100140564, 100100843, 100120738, 100130752, 100110796],
    ),
    (
        100322830,
        100345356,
        [100140559, 100100851, 100120741, 100130755, 100110799],
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSetLinkFame {
    pub matched_links: u8,
    pub link_fame_only: u16,
}

/// The source filters positive worn template IDs in slots 11..23 and
/// retains the first row per slot. It then checks each of three links
/// independently (pants-ring, ring-support, support-pants) for each group.
/// An unavailable snapshot is not a known zero contribution. This is
/// only one additive branch, not complete current fame or qualification.
pub fn observe_worn_set_link_fame(
    observed: Option<&[ObservedWornSetTemplate]>,
) -> Option<ObservedSetLinkFame> {
    let rows = observed?;
    let mut seen = [false; 13];
    let mut worn = Vec::with_capacity(13);
    for row in rows {
        if row.template == 0 || !(11..=23).contains(&row.slot) {
            continue;
        }
        let index = usize::from(row.slot - 11);
        if !seen[index] {
            seen[index] = true;
            worn.push(row.template);
        }
    }
    let mut matched_links = 0;
    for (ring, support, pants) in LINKS {
        let a = pants.iter().any(|item| worn.contains(item));
        let b = worn.contains(&ring);
        let c = worn.contains(&support);
        matched_links += u8::from(a && b) + u8::from(b && c) + u8::from(c && a);
    }
    Some(ObservedSetLinkFame {
        matched_links,
        link_fame_only: u16::from(matched_links) * 58,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(slot: u8, template: u32) -> ObservedWornSetTemplate {
        ObservedWornSetTemplate { slot, template }
    }

    #[test]
    fn all_five_source_groups_count_each_pair_once() {
        for (ring, support, pants) in LINKS {
            for mask in 0u8..8 {
                let mut rows = Vec::new();
                for (bit, template) in [(0, pants[0]), (1, ring), (2, support)] {
                    if mask & (1 << bit) != 0 {
                        rows.push(row(11 + bit, template));
                    }
                }
                let expected = match mask.count_ones() {
                    2 => 1,
                    3 => 3,
                    _ => 0,
                };
                assert_eq!(
                    observe_worn_set_link_fame(Some(&rows)),
                    Some(ObservedSetLinkFame {
                        matched_links: expected,
                        link_fame_only: u16::from(expected) * 58,
                    })
                );
            }
            assert_eq!(
                observe_worn_set_link_fame(Some(&[
                    row(11, pants[0]),
                    row(12, pants[1]),
                    row(13, ring)
                ]))
                .unwrap()
                .link_fame_only,
                58
            );
        }
    }

    #[test]
    fn independent_group_source_order_and_unknown_snapshot_boundaries() {
        let (r1, s1, p1) = LINKS[0];
        let (r2, s2, p2) = LINKS[1];
        assert_eq!(observe_worn_set_link_fame(None), None);
        assert_eq!(
            observe_worn_set_link_fame(Some(&[]))
                .unwrap()
                .link_fame_only,
            0
        );
        assert_eq!(
            observe_worn_set_link_fame(Some(&[row(11, p1[0]), row(12, r2)]))
                .unwrap()
                .link_fame_only,
            0
        );
        assert_eq!(
            observe_worn_set_link_fame(Some(&[
                row(11, p1[0]),
                row(12, r1),
                row(13, s1),
                row(14, p2[0]),
                row(15, r2),
                row(16, s2)
            ]))
            .unwrap()
            .link_fame_only,
            348
        );
        assert_eq!(
            observe_worn_set_link_fame(Some(&[
                row(10, p1[0]),
                row(24, s1),
                row(11, r1),
                row(11, p1[0])
            ]))
            .unwrap()
            .link_fame_only,
            0
        );
        assert_eq!(
            observe_worn_set_link_fame(Some(&[row(11, 0), row(11, p1[0]), row(12, r1)]))
                .unwrap()
                .link_fame_only,
            58
        );
    }
}
