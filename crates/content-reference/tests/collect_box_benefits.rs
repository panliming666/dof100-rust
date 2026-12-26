use dof100_content_reference::collect_box_benefits::{
    CollectionBoxBonus, effect_bonus, observed_benefits, positive_slots,
};

fn fields(bonus: CollectionBoxBonus) -> [u32; 6] {
    [
        bonus.stats,
        bonus.attack,
        bonus.independent,
        bonus.element,
        bonus.resist,
        bonus.fame,
    ]
}

#[test]
fn all_twelve_source_groups_match_six_panel_totals() {
    let expected = [
        [150, 0, 0, 0, 0, 0],
        [0, 96, 144, 0, 0, 0],
        [0, 88, 132, 0, 0, 0],
        [0, 72, 108, 0, 0, 0],
        [0, 72, 108, 0, 0, 0],
        [0, 72, 108, 0, 0, 0],
        [50, 0, 0, 10, 0, 0],
        [0, 108, 108, 0, 0, 0],
        [50, 0, 0, 10, 10, 0],
        [50, 50, 50, 10, 0, 175],
        [25, 25, 25, 5, 0, 90],
        [50, 50, 50, 10, 0, 175],
    ];
    for group in 1..=12 {
        let ids: Vec<_> = positive_slots(group).iter().map(|&(id, _)| id).collect();
        let actual = fields(observed_benefits(group, &ids));
        assert_eq!(actual, expected[usize::from(group - 1)]);
    }
}

#[test]
fn exact_source_positive_slots_and_effect_fingerprint() {
    let mut hash = 0x811c9dc5u32;
    let mut feed = |value: u32| {
        for byte in value.to_le_bytes() {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x01000193);
        }
    };
    let lengths = [15, 12, 11, 9, 9, 9, 10, 9, 10, 10, 10, 10];
    for group in 1..=12 {
        let slots = positive_slots(group);
        assert_eq!(slots.len(), lengths[usize::from(group - 1)]);
        feed(u32::from(group));
        feed(u32::try_from(slots.len()).unwrap());
        for &(id, index) in slots {
            assert!(id > 0);
            feed(id);
            feed(u32::try_from(index).unwrap());
            for field in fields(effect_bonus(index).unwrap()) {
                feed(field);
            }
        }
    }
    assert_eq!(hash, 0xb536121a);
    assert_eq!(fields(effect_bonus(0).unwrap()), [0; 6]);
    assert_eq!(effect_bonus(12), None);
}

#[test]
fn supplied_ids_are_set_like_and_only_selected_group_contributes() {
    let ids = [10007322, 10007322, 10007327, 490710450, 0, u32::MAX];
    let group_one = fields(observed_benefits(1, &ids));
    let group_twelve = fields(observed_benefits(12, &ids));
    assert_eq!(group_one, [18, 0, 0, 0, 0, 0]);
    assert_eq!(group_twelve, [0, 10, 10, 0, 0, 15]);
    assert_eq!(fields(observed_benefits(2, &ids)), [0; 6]);
}

#[test]
fn empty_and_unknown_groups_or_ids_produce_no_values() {
    let zero = CollectionBoxBonus::default();
    for group in [0, 13, u8::MAX] {
        assert!(positive_slots(group).is_empty());
        assert_eq!(observed_benefits(group, &[10007322]), zero);
    }
    for group in 1..=12 {
        assert_eq!(observed_benefits(group, &[]), zero);
        assert_eq!(observed_benefits(group, &[0, u32::MAX]), zero);
    }
}
