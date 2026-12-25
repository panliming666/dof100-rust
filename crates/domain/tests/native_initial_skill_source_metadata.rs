use dof100_domain::native_initial_skill_source_metadata::{
    NativeInitialSkillSourceError as E, raw_initial_skill_source_group,
};

// Independent original JSON source row counts and FNV-1a64 digest:
// original job/branch, row count u8, each ordered source triple LE u16.
// Regression checksum only, not authentication or role authorization.
const SOURCE_SUMMARY: [(u8, usize, usize, usize, u64); 16] = [
    (0, 6, 58, 0, 0x6f68_cf63_8dec_f167),
    (1, 5, 40, 0, 0x197b_8bc8_c7e3_caf7),
    (2, 6, 44, 0, 0x5a7c_3eba_b971_2e2c),
    (3, 6, 56, 0, 0x8d46_55f3_81fe_f441),
    (4, 6, 58, 0, 0x8bbb_95f6_518d_3174),
    (5, 6, 39, 1, 0xe40b_a82d_9fc7_b148),
    (6, 6, 43, 1, 0x84a2_98f6_cba0_63fa),
    (7, 5, 41, 0, 0xdab7_ba39_d255_1d61),
    (8, 6, 45, 0, 0x92a0_294b_2f11_8e12),
    (9, 1, 22, 0, 0x201d_cf7e_5647_e2af),
    (10, 1, 10, 0, 0x57a7_de9a_cf2d_7747),
    (11, 6, 50, 0, 0xa92d_bcb7_2a0c_b681),
    (12, 5, 38, 0, 0xcd0c_4aa2_cf43_17b8),
    (13, 5, 32, 0, 0xf0de_0fd7_bcab_332d),
    (14, 5, 31, 0, 0x57cb_d116_c161_b0ae),
    (15, 5, 29, 0, 0x782a_818b_e461_4f69),
];

fn hash_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

#[test]
fn complete_raw_group_keys_and_all_ordered_triples_match_independent_source_digests() {
    let mut all_groups = 0;
    let mut all_rows = 0;
    let mut all_empty = 0;
    let mut all_later = 0;
    let mut all_zero_rank = 0;
    for (job, expected_groups, expected_rows, expected_empty, expected_hash) in SOURCE_SUMMARY {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        let mut groups = 0;
        let mut rows = 0;
        let mut empty = 0;
        for branch in 0..=255 {
            match raw_initial_skill_source_group(job, branch) {
                Ok(group) => {
                    assert_eq!((group.job, group.branch), (job, branch));
                    groups += 1;
                    rows += group.triples.len();
                    empty += group.triples.is_empty() as usize;
                    hash = hash_byte(hash, group.job);
                    hash = hash_byte(hash, group.branch);
                    hash = hash_byte(hash, u8::try_from(group.triples.len()).unwrap());
                    for triple in group.triples {
                        assert!(matches!(triple[2], 1 | 5 | 10 | 15));
                        all_later += (triple[2] > 1) as usize;
                        all_zero_rank += (triple[1] == 0) as usize;
                        for value in triple {
                            for byte in value.to_le_bytes() {
                                hash = hash_byte(hash, byte);
                            }
                        }
                    }
                }
                Err(error) => assert_eq!(error, E::UnknownRawGroup),
            }
        }
        assert_eq!(
            (groups, rows, empty, hash),
            (
                expected_groups,
                expected_rows,
                expected_empty,
                expected_hash
            )
        );
        all_groups += groups;
        all_rows += rows;
        all_empty += empty;
    }
    assert_eq!((all_groups, all_rows, all_empty), (80, 636, 2));
    assert_eq!(all_later, 76);
    assert_eq!(all_rows - all_later, 560);
    assert_eq!(all_zero_rank, 1);
}

#[test]
fn original_later_level_values_and_zero_rank_row_remain_ordered_raw_data() {
    // No level filter: source has later-level triples interleaved with
    // level-one triples. The original ordered source values are retained.
    let group = raw_initial_skill_source_group(0, 1).unwrap();
    assert_eq!(
        group.triples,
        &[
            [94, 1, 1],
            [197, 1, 1],
            [501, 1, 1],
            [37, 1, 1],
            [33, 1, 1],
            [27, 1, 1],
            [25, 1, 5],
            [65, 1, 10],
            [8, 1, 15],
            [67, 1, 1],
            [12, 1, 1],
            [13, 1, 1],
            [15, 1, 1],
            [14, 1, 1],
            [4, 1, 1],
        ]
    );
    let original_zero = raw_initial_skill_source_group(11, 5).unwrap();
    assert_eq!(
        original_zero.triples,
        &[
            [1, 0, 1],
            [197, 1, 1],
            [501, 1, 1],
            [273, 1, 1],
            [272, 1, 1],
            [274, 1, 1],
        ]
    );
}

#[test]
fn explicit_empty_and_isolated_source_groups_are_not_missing_or_actual_eligibility() {
    for job in [5, 6] {
        assert!(
            raw_initial_skill_source_group(job, 5)
                .unwrap()
                .triples
                .is_empty()
        );
        assert_eq!(
            raw_initial_skill_source_group(job, 6),
            Err(E::UnknownRawGroup)
        );
    }
    // This actual raw source group is present, even though the separate
    // original base-growth table has no matching branch5. Raw lookup
    // does not promote that discrepancy to actual role validity.
    let isolated = raw_initial_skill_source_group(4, 5).unwrap();
    assert_eq!(
        isolated.triples,
        &[
            [54, 1, 1],
            [34, 1, 1],
            [43, 1, 1],
            [61, 1, 1],
            [11, 1, 1],
            [64, 1, 1],
            [68, 1, 1],
            [92, 1, 1],
            [96, 1, 1],
            [67, 1, 1],
        ]
    );
    assert_eq!(
        raw_initial_skill_source_group(1, 5),
        Err(E::UnknownRawGroup)
    );
    assert_eq!(
        raw_initial_skill_source_group(9, 1),
        Err(E::UnknownRawGroup)
    );
    for job in 16..=255 {
        assert_eq!(
            raw_initial_skill_source_group(job, 0),
            Err(E::UnknownCareer)
        );
    }
}
