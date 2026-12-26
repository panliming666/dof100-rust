use dof100_domain::native_collection_quests::project_npc_missing_count;

#[test]
fn original_independent_deficits_are_summed_then_capped() {
    for (required, held, expected) in [
        (&[][..], &[][..], 0),
        (&[1][..], &[1][..], 0),
        (&[3, 2][..], &[1, 9][..], 2),
        (&[3, 2][..], &[9, 1][..], 1),
        (&[3, 2][..], &[0, 0][..], 5),
        (&[510, 1][..], &[0, 0][..], 511),
        (&[511, 1][..], &[0, 0][..], 511),
        (&[511, 1][..], &[511, 2][..], 0),
    ] {
        assert_eq!(project_npc_missing_count(required, held), Some(expected));
    }
}

#[test]
fn source_width_and_complete_input_are_checked_even_after_the_cap() {
    let max_required = i32::MAX as u32;
    let max_held = i64::MAX as u64;
    assert_eq!(
        project_npc_missing_count(&[max_required; 3], &[0; 3]),
        Some(511)
    );
    assert_eq!(
        project_npc_missing_count(&[max_required], &[max_held]),
        Some(0)
    );
    assert_eq!(
        project_npc_missing_count(&[max_required, 1], &[max_held, 0]),
        Some(1)
    );
    assert_eq!(project_npc_missing_count(&[1], &[]), None);
    assert_eq!(project_npc_missing_count(&[], &[0]), None);
    assert_eq!(project_npc_missing_count(&[0], &[0]), None);
    assert_eq!(project_npc_missing_count(&[max_required + 1], &[0]), None);
    assert_eq!(project_npc_missing_count(&[1], &[max_held + 1]), None);
    assert_eq!(project_npc_missing_count(&[1], &[u64::MAX]), None);
    assert_eq!(
        project_npc_missing_count(&[max_required, 0], &[0, 0]),
        None
    );
    assert_eq!(
        project_npc_missing_count(&[max_required, 1], &[0, u64::MAX]),
        None
    );
}
