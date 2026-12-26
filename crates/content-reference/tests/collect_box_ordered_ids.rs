use dof100_content_reference::collect_box_benefits::{observed_ordered_ids, positive_slots};

#[test]
fn source_order_takes_precedence_over_input_order_and_repeats() {
    let ids = [10007336, 10007327, 10007327, 10007322, 490710450];
    let actual = observed_ordered_ids(1, &ids);
    assert_eq!(actual, Some(vec![10007322, 10007327, 10007336]));
}

#[test]
fn source_empty_cells_and_other_groups_do_not_contribute() {
    let ids = [490705993, 490705984, 0, u32::MAX, 490710450, 490705989];
    let actual = observed_ordered_ids(9, &ids);
    assert_eq!(actual, Some(vec![490705984, 490705989, 490705993]));
    assert_eq!(observed_ordered_ids(3, &ids), Some(vec![]));
}

#[test]
fn all_groups_preserve_original_positive_slot_order() {
    for group in 1..=12 {
        let expected: Vec<_> = positive_slots(group).iter().map(|&(id, _)| id).collect();
        let supplied: Vec<_> = expected.iter().rev().copied().collect();
        assert_eq!(observed_ordered_ids(group, &supplied), Some(expected));
    }
}

#[test]
fn empty_group_and_out_of_range_are_distinct() {
    let ids = [10007322, 0];
    assert_eq!(observed_ordered_ids(0, &ids), Some(vec![]));
    assert_eq!(observed_ordered_ids(12, &[]), Some(vec![]));
    assert_eq!(observed_ordered_ids(13, &ids), None);
    assert_eq!(observed_ordered_ids(u8::MAX, &ids), None);
}
