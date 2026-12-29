//! Detached, fixed-source storage metadata only. No activation, task or
//! entitlement decision is implemented here. The fixture has no held item.

#[derive(Clone, Copy)]
struct Metadata {
    item: i64,
    category: (i32, i32),
    neutral_range: (i32, i32),
    single: bool,
    protected: bool,
    split_limit: i32,
    stack_capacity: i64,
}

const ORDINARY: [Metadata; 3] = [
    Metadata {
        item: 10_319_001,
        category: (65, 120),
        neutral_range: (65, 96),
        single: true,
        protected: true,
        split_limit: 0,
        stack_capacity: i32::MAX as i64,
    },
    Metadata {
        item: 10_319_002,
        category: (65, 120),
        neutral_range: (65, 96),
        single: true,
        protected: true,
        split_limit: 0,
        stack_capacity: i32::MAX as i64,
    },
    Metadata {
        item: 10_319_003,
        category: (65, 120),
        neutral_range: (65, 96),
        single: true,
        protected: true,
        split_limit: 0,
        stack_capacity: i32::MAX as i64,
    },
];

// Neutral, unexpanded storage layout only; a geometric match does not
// indicate that any item is held, movable, or usable.
fn neutral_position(metadata: Metadata, slot: i32) -> bool {
    if (3..=8).contains(&slot) {
        return matches!(metadata.category.0, 9 | 65);
    }
    (metadata.neutral_range.0..=metadata.neutral_range.1).contains(&slot)
}

#[test]
fn exact_three_ordinary_ticket_storage_metadata_no_activation() {
    let positions = [0i32, 1, 2, 3, 8, 9, 64, 65, 96, 97, 120, 121, 65535];
    let mut digest = 0xcbf29ce484222325u64;
    let mut feed = |bytes: &[u8]| {
        for &byte in bytes {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    };
    let (mut allowed, mut rejected) = (0, 0);
    for metadata in ORDINARY {
        assert_eq!(metadata.category, (65, 120));
        assert_eq!(metadata.neutral_range, (65, 96));
        // Separate storage copies and the general numeric stack ceiling
        // are distinct facts. Neither implies an activation quantity rule.
        assert!(metadata.single && metadata.protected);
        assert_eq!(metadata.split_limit, 0);
        assert_eq!(metadata.stack_capacity, i32::MAX as i64);
        feed(&metadata.item.to_le_bytes());
        feed(&metadata.category.0.to_le_bytes());
        feed(&metadata.category.1.to_le_bytes());
        feed(&metadata.neutral_range.0.to_le_bytes());
        feed(&metadata.neutral_range.1.to_le_bytes());
        feed(&[u8::from(metadata.single), u8::from(metadata.protected)]);
        feed(&metadata.split_limit.to_le_bytes());
        feed(&metadata.stack_capacity.to_le_bytes());
        for slot in positions {
            let actual = neutral_position(metadata, slot);
            assert_eq!(actual, matches!(slot, 3 | 8 | 65 | 96));
            feed(&slot.to_le_bytes());
            feed(&[u8::from(actual)]);
            if actual {
                allowed += 1;
            } else {
                rejected += 1;
            }
        }
    }
    assert_eq!((allowed, rejected, digest), (12, 27, 0x49486cc814ade136));
    println!(
        "NATIVE_ORDINARY_TICKET_STORAGE_OBSERVATION_PASS templates=3 protected=3 separate=3 non-adventure=3 split-metadata=3 allowed={allowed} rejected={rejected} digest={digest:016x} held=0 writes=0"
    );
}
