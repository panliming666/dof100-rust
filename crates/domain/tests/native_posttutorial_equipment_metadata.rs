use dof100_domain::native_posttutorial_rewards::{
    FIRST_STORY_QUEST, RewardCatalogCategory, job9_3145_equipment_metadata, job9_reward_layout,
};
use std::collections::BTreeSet;

#[test]
fn six_catalog_rows_have_exact_source_worn_sale_repair_and_durability_values() {
    // item, worn slot, sell price, repair price, maximum/initial durability.
    let expected = [
        (101010438, 11, 720, 4000, 45),
        (400080187, 13, 648, 3600, 40),
        (400130184, 15, 576, 3200, 34),
        (400180184, 12, 504, 2800, 32),
        (400230182, 14, 432, 2400, 26),
        (400280189, 16, 432, 2400, 26),
    ];
    let layout = job9_reward_layout(FIRST_STORY_QUEST, 9, 0).unwrap();
    let known: Vec<_> = layout
        .fixed
        .iter()
        .filter(|row| row.category == RewardCatalogCategory::Equipment)
        .map(|row| row.amount.item)
        .collect();
    assert_eq!(known, expected.map(|row| row.0));
    let mut keys = BTreeSet::new();
    let mut slots = BTreeSet::new();
    for (id, slot, sale, repair, maximum) in expected {
        let meta = job9_3145_equipment_metadata(9, 0, id).unwrap();
        assert!(keys.insert(meta.template));
        assert!(slots.insert(meta.worn_slot.internal_slot()));
        assert_eq!(meta.template, id);
        assert_eq!(meta.worn_slot.internal_slot(), slot);
        assert_eq!(
            (meta.rarity, meta.required_level, meta.repair_grade),
            (1, 5, 5)
        );
        assert_eq!(
            (meta.sell_price, meta.repair_price, meta.max_durability),
            (sale, repair, maximum)
        );
        assert_eq!(meta.new_item_durability(), maximum);
    }
    assert_eq!(keys.len(), 6);
    assert_eq!(
        slots.into_iter().collect::<Vec<_>>(),
        vec![11, 12, 13, 14, 15, 16]
    );
}

#[test]
fn no_equipment_metadata_is_inferred_for_other_careers_or_seventh_reward() {
    for (job, growth, item) in [
        (9, 0, 10165055),
        (9, 0, 1),
        (9, 0, 101010439),
        (9, 0, 400280188),
        (0, 0, 101010438),
        (10, 0, 101010438),
        (9, 1, 101010438),
    ] {
        assert_eq!(job9_3145_equipment_metadata(job, growth, item), None);
    }
}
