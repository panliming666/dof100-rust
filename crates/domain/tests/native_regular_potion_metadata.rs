use dof100_domain::native_regular_potion_metadata::{
    PotionSourceDeclaration, RegularPotionSourceMetadata, potion_source_declaration,
    potion_source_separate_action_rows, regular_potion_source_rows,
};

fn fold(hash: &mut u64, bytes: [u8; 4]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
}

#[test]
fn complete_current_source_regular_and_separate_rows() {
    let rows = regular_potion_source_rows();
    let separate = potion_source_separate_action_rows();
    assert_eq!(rows.len(), 83);
    assert_eq!(separate.len(), 93);
    assert!(rows.windows(2).all(|pair| pair[0].item < pair[1].item));
    assert!(separate.windows(2).all(|pair| pair[0] < pair[1]));
    let mut hash = 0xcbf29ce484222325;
    for row in rows {
        assert_eq!(
            potion_source_declaration(row.item),
            Some(PotionSourceDeclaration::Regular(*row))
        );
        assert!(separate.binary_search(&row.item).is_err());
        for field in [row.item, row.minimum_level, row.delay_ms] {
            fold(&mut hash, field.to_le_bytes());
        }
        fold(&mut hash, row.timer_key.to_le_bytes());
        for field in [if row.keep { 1 } else { 0 }, row.title, row.second_title] {
            fold(&mut hash, field.to_le_bytes());
        }
    }
    // Source-derived canonical fields, independently extracted and sorted.
    assert_eq!(hash, 0x044067757bf506f1);
    let mut separate_hash = 0xcbf29ce484222325;
    for &item in separate {
        assert_eq!(
            potion_source_declaration(item),
            Some(PotionSourceDeclaration::SeparateAction)
        );
        fold(&mut separate_hash, item.to_le_bytes());
    }
    assert_eq!(separate_hash, 0x2e529229cc88b165);
}

fn regular(item: u32) -> RegularPotionSourceMetadata {
    let Some(PotionSourceDeclaration::Regular(row)) = potion_source_declaration(item) else {
        panic!("missing source row");
    };
    row
}

#[test]
fn original_cooldown_groups_keep_zero_negative_and_no_title_distinct() {
    let hp = regular(8474);
    assert_eq!((hp.timer_key, hp.delay_ms), (0, 10000));
    assert_eq!((regular(1107).timer_key, regular(1113).timer_key), (0, 1));
    let jar = regular(10001800);
    assert_eq!(
        (jar.timer_key, jar.delay_ms, jar.title),
        (-10001800, 60000, 0)
    );
    let zero = regular(10007455);
    assert_eq!((zero.timer_key, zero.delay_ms), (-10007455, 0));
    let title = regular(2600655);
    assert_eq!((title.title, title.second_title), (6576, 6579));
    let named = regular(490008903);
    assert_eq!(
        (named.timer_key, named.delay_ms, named.keep),
        (251, 600000, true)
    );
}

#[test]
fn destination_and_supplies_declarations_never_inherit_regular_metadata() {
    for item in [
        2600010, 2600014, 2600017, 2600025, 2600026, 10092741, 10092764, 490710356,
    ] {
        assert_eq!(
            potion_source_declaration(item),
            Some(PotionSourceDeclaration::SeparateAction)
        );
    }
    for item in [0, 26000100, 490703930, u32::MAX] {
        assert_eq!(potion_source_declaration(item), None);
    }
}
