//! Original period-only read projection. Detached calculator inputs are
//! not ownership, qualification, renewal, purchase or a runtime clock change.
use dof100_native_host::avatar_inventory::{Avatar, actor_row, bag_row, expiry};
use sha2::{Digest, Sha256};

#[test]
#[ignore = "requires actual fixed source pure avatar display digest"]
fn actual_source_original_avatar_period_display() {
    let expected = std::env::var("CSHARP_AVATAR_PERIOD_DISPLAY_SHA256").unwrap();
    assert!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()));
    const ITEM: u32 = 39000;
    const NOW: i64 = 1_700_000_000;
    const WEEK: i64 = 7 * 86400;
    const MONTH: i64 = 30 * 86400;
    let cases = [
        (1, NOW, WEEK as u32),
        (1, NOW - WEEK, u32::MAX),
        (1, NOW - WEEK - 1, u32::MAX),
        (2, NOW, MONTH as u32),
        (2, NOW - MONTH, u32::MAX),
        (2, NOW - MONTH - 1, u32::MAX),
        (3, NOW, 0),
        (1, NOW + i64::from(i32::MAX) + 1, i32::MAX as u32),
        (1, i64::MAX, u32::MAX),
        (2, i64::MAX, u32::MAX),
        (1, i64::MIN, u32::MAX),
        (2, NOW + 10, (MONTH + 10) as u32),
    ];
    let mut digest = Sha256::new();
    for (period, started, remaining) in cases {
        let input = Avatar {
            slot: 0,
            item: i64::from(ITEM),
            period,
            started,
            count: 1,
            ability: 1,
        };
        let bag = bag_row(&input, NOW).unwrap();
        let actor = actor_row(0, ITEM, period, started, 1, NOW).unwrap();
        assert_eq!(bag.len(), 168);
        assert_eq!(actor.len(), 123);
        assert_eq!(&bag[9..13], &remaining.to_le_bytes());
        assert_eq!(&actor[5..9], &remaining.to_le_bytes());
        assert_eq!(&bag[59..63], &actor[39..43]);
        if started == i64::MAX {
            // The original wrapped display remains expired and cannot be
            // accepted by the stricter state-changing expiry calculation.
            assert!(expiry(period, started, NOW).is_err());
        }
        assert_eq!(input.started, started);
        digest.update(bag);
        digest.update(actor);
    }
    assert_eq!(format!("{:x}", digest.finalize()), expected);
    println!("NATIVE_AVATAR_PERIOD_DISPLAY_PASS cases=12 no_state=true");
}
