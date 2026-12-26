use dof100_domain::native_awakening_source_metadata::{
    NativeAwakeningSourceError as E, raw_awakening_profile, raw_awakening_skill_cell,
    raw_awakening_skill_vector,
};

// Independently derived from exact source JSON. Profile digest order:
// raw key, skill triples/Selectable/Quests lengths and values, MinLevel,
// explicit absent/present Routes and ordered route lengths/values.
// Vector digest order: skill ID (LE u16), all 18 original bytes.
// FNV-1a64 is a regression checksum, not authentication.
const SOURCE_SUMMARY: [(u8, usize, usize, usize, u64, usize, u64); 16] = [
    (
        0,
        15,
        20,
        10,
        0xdf0a_1917_ab3f_bf3a,
        71,
        0x7b48_5b29_431f_6820,
    ),
    (
        1,
        12,
        16,
        8,
        0x8d09_811d_c32a_ca3c,
        60,
        0x5dd5_e89d_d881_2ea0,
    ),
    (
        2,
        15,
        21,
        10,
        0x8bdc_83b1_b337_f14e,
        73,
        0x8bb4_e4b1_2a2f_5b12,
    ),
    (
        3,
        15,
        26,
        10,
        0xccf6_39a8_d064_f327,
        88,
        0xab9e_eb94_e01b_da44,
    ),
    (
        4,
        14,
        19,
        8,
        0x7f20_5d1a_04ea_413e,
        62,
        0x945c_d00f_f3ba_029f,
    ),
    (
        5,
        14,
        16,
        8,
        0x11d0_4a5d_1d2f_cf61,
        57,
        0xd514_7986_f22f_3ae8,
    ),
    (
        6,
        14,
        17,
        8,
        0x8ca7_10a8_b9d5_6056,
        60,
        0x91f1_f163_996c_79eb,
    ),
    (
        7,
        12,
        18,
        8,
        0x93aa_e5a5_b9e5_2c83,
        58,
        0x4099_85e9_02bc_94d0,
    ),
    (
        8,
        15,
        20,
        10,
        0xf920_b8d2_0b51_2ec2,
        70,
        0xd404_8503_4e3d_b0ec,
    ),
    (9, 3, 3, 2, 0x64ea_26bc_7fc4_b6ae, 14, 0x317a_53fd_5ebc_a0fa),
    (
        10,
        3,
        4,
        2,
        0x7af5_0160_e838_3b97,
        21,
        0xc9c3_0f6f_27a2_fd8a,
    ),
    (
        11,
        15,
        20,
        10,
        0x140c_2595_60aa_0b02,
        71,
        0x1a79_6120_4431_bbd3,
    ),
    (
        12,
        12,
        16,
        8,
        0x695b_0f74_45c7_4e9e,
        57,
        0xace3_9df7_ae7e_7c65,
    ),
    (
        13,
        12,
        16,
        8,
        0x29c8_c331_7bd6_9649,
        56,
        0xed47_28b3_df03_25a8,
    ),
    (
        14,
        12,
        16,
        8,
        0x896a_9dd0_2232_05b0,
        58,
        0x7967_9ce1_89d3_5c5f,
    ),
    (
        15,
        12,
        16,
        8,
        0x3ea1_913e_7015_e531,
        56,
        0xea4c_6e2f_ad75_9087,
    ),
];

fn hash_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

fn hash_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = hash_byte(hash, byte);
    }
    hash
}

#[test]
fn all_raw_profile_keys_and_original_fields_match_independent_source_digest() {
    let mut total_profiles = 0;
    let mut total_skills = 0;
    let mut total_routes_present = 0;
    for (job, expected_count, expected_skills, expected_routes, expected_hash, _, _) in
        SOURCE_SUMMARY
    {
        let mut profiles = 0;
        let mut skills = 0;
        let mut routes_present = 0;
        let mut hash = 0xcbf2_9ce4_8422_2325;
        for branch in 0..=255 {
            for stage in 0..=255 {
                match raw_awakening_profile(job, branch, stage) {
                    Ok(row) => {
                        profiles += 1;
                        skills += row.skills.len();
                        assert_eq!((row.job, row.branch, row.stage), (job, branch, stage));
                        hash = hash_bytes(hash, &[row.job, row.branch, row.stage]);
                        hash = hash_byte(hash, u8::try_from(row.skills.len()).unwrap());
                        for triple in row.skills {
                            for value in triple {
                                hash = hash_bytes(hash, &value.to_le_bytes());
                            }
                        }
                        hash = hash_byte(hash, u8::try_from(row.selectable.len()).unwrap());
                        for value in row.selectable {
                            hash = hash_bytes(hash, &value.to_le_bytes());
                        }
                        hash = hash_byte(hash, u8::try_from(row.quests.len()).unwrap());
                        for value in row.quests {
                            hash = hash_bytes(hash, &value.to_le_bytes());
                        }
                        hash = hash_byte(hash, row.raw_min_level);
                        if let Some(routes) = row.routes {
                            routes_present += 1;
                            hash = hash_byte(hash, 1);
                            hash = hash_byte(hash, u8::try_from(routes.len()).unwrap());
                            for route in routes {
                                hash = hash_byte(hash, u8::try_from(route.len()).unwrap());
                                for value in *route {
                                    hash = hash_bytes(hash, &value.to_le_bytes());
                                }
                            }
                        } else {
                            hash = hash_byte(hash, 0);
                        }
                    }
                    Err(error) => assert_eq!(error, E::UnknownRawProfile),
                }
            }
        }
        assert_eq!(
            (profiles, skills, routes_present, hash),
            (
                expected_count,
                expected_skills,
                expected_routes,
                expected_hash
            )
        );
        total_profiles += profiles;
        total_skills += skills;
        total_routes_present += routes_present;
    }
    assert_eq!(
        (total_profiles, total_skills, total_routes_present),
        (195, 264, 126)
    );
    assert_eq!(total_profiles - total_routes_present, 69);
}

#[test]
fn all_eighteen_value_original_vectors_match_independent_source_digest() {
    let mut count = 0;
    for (job, _, _, _, _, expected_rows, expected_hash) in SOURCE_SUMMARY {
        let mut rows = 0;
        let mut hash = 0xcbf2_9ce4_8422_2325;
        for skill in 0..=u16::MAX {
            match raw_awakening_skill_vector(job, skill) {
                Ok(vector) => {
                    rows += 1;
                    hash = hash_bytes(hash, &skill.to_le_bytes());
                    hash = hash_bytes(hash, vector);
                    for (index, &value) in vector.iter().enumerate() {
                        let raw_stage = (index / 6 + 1) as u8;
                        let raw_branch = (index % 6) as u8;
                        assert_eq!(
                            raw_awakening_skill_cell(job, skill, raw_branch, raw_stage),
                            Some(value)
                        );
                    }
                }
                Err(error) => assert_eq!(error, E::UnknownSkillVector),
            }
        }
        assert_eq!((rows, hash), (expected_rows, expected_hash));
        count += rows;
    }
    assert_eq!(count, 932);
}

#[test]
fn raw_missing_routes_and_isolated_empty_profile_rows_do_not_become_requirements() {
    // Original source distinguishes the skill triple's raw 95 and the
    // profile's raw 100. No eligibility or route is inferred from either.
    let third = raw_awakening_profile(0, 1, 3).unwrap();
    assert_eq!(third.skills, &[[112, 1, 95]]);
    assert_eq!(third.raw_min_level, 100);
    assert_eq!(third.quests, &[6413, 6420, 6421, 6422, 6423, 12313]);
    assert_eq!(third.routes, None);
    let first = raw_awakening_profile(0, 1, 1).unwrap();
    assert_eq!(first.skills, &[[86, 1, 50], [91, 1, 48]]);
    assert_eq!(first.selectable, &[86, 245]);
    assert_eq!(
        first.routes,
        Some(&[&[974, 975, 976, 977][..], &[3368][..]][..])
    );
    // Preserve all six genuinely recorded empty rows; this is not a claim
    // that the raw career/branch/stage key is valid in gameplay.
    for job in [4, 5, 6] {
        for stage in [1, 2] {
            let row = raw_awakening_profile(job, 5, stage).unwrap();
            assert!(row.skills.is_empty());
            assert!(row.selectable.is_empty());
            assert!(row.quests.is_empty());
            assert_eq!(row.routes, None);
        }
        assert_eq!(raw_awakening_profile(job, 5, 3), Err(E::UnknownRawProfile));
    }
    assert_eq!(
        raw_awakening_skill_vector(0, 85).unwrap(),
        &[0, 0, 0, 30, 0, 0, 0, 0, 0, 30, 0, 0, 0, 0, 0, 30, 0, 0]
    );
    for job in 16..=255 {
        assert_eq!(raw_awakening_profile(job, 0, 1), Err(E::UnknownCareer));
        assert_eq!(raw_awakening_skill_vector(job, 1), Err(E::UnknownCareer));
    }
    assert_eq!(raw_awakening_profile(9, 1, 1), Err(E::UnknownRawProfile));
    assert_eq!(
        raw_awakening_skill_vector(0, u16::MAX),
        Err(E::UnknownSkillVector)
    );
}

#[test]
fn raw_cell_source_stage_order_and_zero_are_not_missing() {
    // From C# 246b876 awakening-skill-caps.json 7e7fcd95:
    // job0 skill112 has its only 30 at stage3/branch1, while skill319
    // has its only 30 at stage2/branch1. These are raw source numbers.
    for (skill, expected) in [(112, [0, 0, 30]), (319, [0, 30, 0])] {
        for (offset, value) in expected.into_iter().enumerate() {
            let stage = (offset + 1) as u8;
            assert_eq!(raw_awakening_skill_cell(0, skill, 1, stage), Some(value));
            assert_eq!(raw_awakening_skill_cell(0, skill, 0, stage), Some(0));
            assert_eq!(raw_awakening_skill_cell(0, skill, 5, stage), Some(0));
        }
    }
    for stage in [0, 4, u8::MAX] {
        assert_eq!(raw_awakening_skill_cell(0, 112, 1, stage), None);
    }
    for branch in [6, u8::MAX] {
        assert_eq!(raw_awakening_skill_cell(0, 112, branch, 3), None);
    }
    assert_eq!(raw_awakening_skill_cell(16, 112, 1, 3), None);
    assert_eq!(raw_awakening_skill_cell(0, u16::MAX, 1, 3), None);
}
