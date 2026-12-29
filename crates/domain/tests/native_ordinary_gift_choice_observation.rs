//! Fixed-source choice membership observations only.
//! This integration-test fixture is not a runtime gift catalog or grant path.

#[derive(Clone, Copy)]
struct Group {
    parent: i64,
    category: u8,
    color: u8,
    options: &'static [i64],
}

const GROUPS: [Group; 4] = [
    Group {
        parent: 10_155_152,
        category: 0,
        color: 0,
        options: &[10_155_197],
    },
    Group {
        parent: 10_155_152,
        category: 1,
        color: 0,
        options: &[10_155_198],
    },
    Group {
        parent: 10_304_847,
        category: 0,
        color: 0,
        options: &[10_304_375, 10_304_376],
    },
    Group {
        parent: 10_304_848,
        category: 0,
        color: 0,
        options: &[10_304_375, 10_304_376],
    },
];

// Detached membership predicate. It returns no item or entitlement, and is
// never compiled into the runtime host. The original planner's owner, level,
// slot, capacity, and transaction checks are deliberately outside this test.
fn matches_choice(parent: i64, category: u8, color: u8, selected: &[i64]) -> bool {
    selected.len() == 1
        && GROUPS.iter().any(|group| {
            (group.parent, group.category, group.color) == (parent, category, color)
                && group.options.contains(&selected[0])
        })
}

#[test]
fn exact_three_parent_choice_membership_matches_fixed_source() {
    let mut digest = 0xcbf29ce484222325u64;
    let mut valid = 0;
    let mut parents = std::collections::BTreeSet::new();
    let mut children = std::collections::BTreeSet::new();
    for group in GROUPS {
        parents.insert(group.parent);
        for byte in group.parent.to_le_bytes().into_iter().chain([
            group.category,
            group.color,
            1,
            group.options.len() as u8,
        ]) {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
        for &child in group.options {
            children.insert(child);
            for byte in child.to_le_bytes() {
                digest = (digest ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
            assert!(matches_choice(
                group.parent,
                group.category,
                group.color,
                &[child]
            ));
            valid += 1;
        }
    }
    let rejected: [(i64, u8, u8, &[i64]); 10] = [
        (0, 0, 0, &[10_304_375]),
        (10_304_847, 1, 0, &[10_304_375]),
        (10_304_848, 0, 1, &[10_304_375]),
        (10_304_847, 0, 0, &[]),
        (10_304_847, 0, 0, &[10_304_375, 10_304_375]),
        (10_304_848, 0, 0, &[10_304_375, 10_304_376]),
        (10_155_152, 0, 0, &[10_155_198]),
        (10_155_152, 1, 0, &[10_155_197]),
        (10_304_847, 0, 0, &[10_155_197]),
        (10_304_848, 0, 0, &[0]),
    ];
    for (parent, category, color, choices) in rejected {
        assert!(!matches_choice(parent, category, color, choices));
    }
    assert_eq!(
        (parents.len(), GROUPS.len(), children.len(), valid),
        (3, 4, 4, 6)
    );
    assert_eq!(digest, 0x68cd28caea7d7250);
    println!(
        "NATIVE_ORDINARY_GIFT_CHOICE_OBSERVATION_PASS parents=3 categories=4 children=4 valid={valid} rejected={} digest={digest:016x} writes=0",
        rejected.len()
    );
}

// Abstract rejection categories observed in the original detached preflight.
// A missing rejection is NOT an admission decision or permission to open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BulkReject {
    Count,
    Held,
    Missing,
    Locked,
}

fn early_bulk_reject(count: u32, original: Option<(u32, bool)>) -> Option<BulkReject> {
    if !(1..=100).contains(&count) {
        return Some(BulkReject::Count);
    }
    if count > 1 && original.is_none_or(|(held, _)| held < count) {
        return Some(BulkReject::Held);
    }
    let Some((held, locked)) = original else {
        return Some(BulkReject::Missing);
    };
    if held == 0 {
        return Some(BulkReject::Missing);
    }
    if locked {
        return Some(BulkReject::Locked);
    }
    None
}

#[test]
fn exact_three_parent_bulk_rejects_before_any_choice() {
    let parents = GROUPS
        .iter()
        .map(|group| group.parent)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(parents.len(), 3);
    let mut count_reject = 0;
    let mut held_reject = 0;
    let mut missing_reject = 0;
    let mut lock_reject = 0;
    for parent in parents {
        assert!(GROUPS.iter().any(|group| group.parent == parent));
        // The only detached original hold has quantity one. Empty slot
        // and locked slot cases cannot reach a positive branch.
        for (count, original, expected) in [
            (0, Some((1, false)), BulkReject::Count),
            (101, Some((1, false)), BulkReject::Count),
            (2, Some((1, false)), BulkReject::Held),
            (2, None, BulkReject::Held),
            (1, None, BulkReject::Missing),
            (1, Some((1, true)), BulkReject::Locked),
        ] {
            assert_eq!(early_bulk_reject(count, original), Some(expected));
            match expected {
                BulkReject::Count => count_reject += 1,
                BulkReject::Held => held_reject += 1,
                BulkReject::Missing => missing_reject += 1,
                BulkReject::Locked => lock_reject += 1,
            }
        }
    }
    assert_eq!(
        (count_reject, held_reject, missing_reject, lock_reject),
        (6, 6, 3, 3)
    );
    println!(
        "NATIVE_ORDINARY_GIFT_BULK_REJECT_PASS parents=3 rejected=18 count=6 held=6 missing=3 locked=3 outputs=0 writes=0"
    );
}
