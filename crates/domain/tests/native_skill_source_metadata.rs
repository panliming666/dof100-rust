use dof100_domain::native_skill_source_metadata::{
    NativeSkillSourceMetadataError as E, original_skill_source_metadata,
};

// Independent source JSON digest by original career: sorted skill ID LE
// u16; each of the six original vectors length u8 then LE u16 values;
// Active as 0/1. FNV-1a64 is a regression checksum, not authentication.
const SOURCE_SUMMARY: [(u8, usize, usize, u64); 16] = [
    (0, 277, 119, 0x3e69_92d8_64fa_69dc),
    (1, 228, 94, 0xa036_a428_feee_d63c),
    (2, 279, 124, 0x04bb_a8f8_6659_e8b7),
    (3, 320, 151, 0xd0fe_b0f6_f3d2_96b0),
    (4, 256, 114, 0xe82b_1bc6_d699_ff0e),
    (5, 231, 101, 0x8801_f076_35e7_6ee0),
    (6, 251, 110, 0x3124_de55_a406_e45a),
    (7, 241, 98, 0xb517_4584_48f8_674f),
    (8, 269, 117, 0xe67f_2fa0_8168_8e53),
    (9, 119, 50, 0xbe4a_1fb3_3d3f_eccc),
    (10, 86, 20, 0x32ac_9151_391a_293e),
    (11, 290, 121, 0x5643_f980_8e33_fbd0),
    (12, 260, 124, 0xac41_a3a6_e9e8_ddb5),
    (13, 214, 93, 0xdd1c_5548_0f0a_54f4),
    (14, 222, 98, 0x5d54_12ea_276f_77a9),
    (15, 212, 91, 0xf659_43aa_779b_9302),
];

fn digest_byte(current: u64, byte: u8) -> u64 {
    (current ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

#[test]
fn complete_source_fields_and_exact_career_skill_keys_match_independent_digests() {
    let mut all_rows = 0;
    let mut all_active = 0;
    for (job, expected_rows, expected_active, expected_digest) in SOURCE_SUMMARY {
        let mut digest = 0xcbf2_9ce4_8422_2325;
        let mut count = 0;
        let mut active = 0;
        for skill in 0..=u16::MAX {
            match original_skill_source_metadata(job, skill) {
                Ok(row) => {
                    count += 1;
                    active += row.active as usize;
                    for byte in skill.to_le_bytes() {
                        digest = digest_byte(digest, byte);
                    }
                    for values in [
                        row.growth,
                        row.maximum,
                        row.cost,
                        row.required,
                        row.interval,
                        row.prerequisites,
                    ] {
                        digest = digest_byte(digest, u8::try_from(values.len()).unwrap());
                        for &value in values {
                            for byte in value.to_le_bytes() {
                                digest = digest_byte(digest, byte);
                            }
                        }
                    }
                    digest = digest_byte(digest, u8::from(row.active));
                }
                Err(error) => assert_eq!(error, E::UnknownSkill),
            }
        }
        assert_eq!(
            (count, active, digest),
            (expected_rows, expected_active, expected_digest)
        );
        all_rows += count;
        all_active += active;
    }
    assert_eq!((all_rows, all_active), (3755, 1625));
}

#[test]
fn original_empty_vectors_zero_values_and_repeated_costs_remain_distinct() {
    let empty_growth = original_skill_source_metadata(0, 296).unwrap();
    assert!(empty_growth.growth.is_empty());
    assert_eq!(empty_growth.maximum, &[40]);
    assert_eq!(empty_growth.cost, &[45]);
    assert_eq!(empty_growth.required, &[48]);
    assert_eq!(empty_growth.interval, &[3]);
    assert!(empty_growth.prerequisites.is_empty());
    assert!(!empty_growth.active);

    let zero_cost = original_skill_source_metadata(0, 297).unwrap();
    assert!(zero_cost.growth.is_empty());
    assert_eq!(zero_cost.cost, &[0]);
    assert_eq!(zero_cost.maximum, &[40]);
    assert_eq!(zero_cost.required, &[50]);
    assert_eq!(zero_cost.interval, &[5]);
    assert!(zero_cost.active);

    let empty_cost = original_skill_source_metadata(0, 115).unwrap();
    assert_eq!(empty_cost.growth, &[0, 0, 5, 0, 0, 0]);
    assert!(empty_cost.cost.is_empty());
    assert_eq!(empty_cost.prerequisites, &[111, 1]);
    let repeated_cost = original_skill_source_metadata(0, 43).unwrap();
    assert_eq!(repeated_cost.cost, &[20; 20]);
    assert_eq!(repeated_cost.growth, &[0; 6]);

    let empty_required = original_skill_source_metadata(1, 32).unwrap();
    assert!(empty_required.required.is_empty());
    assert!(empty_required.interval.is_empty());
    assert_eq!(empty_required.cost, &[0]);
    assert_eq!(empty_required.growth, &[0, 0, 0, 1, 0, 0]);
}

#[test]
fn original_prerequisite_order_and_career_specific_fields_are_retained_uninterpreted() {
    let male_swordman = original_skill_source_metadata(0, 247).unwrap();
    assert_eq!(male_swordman.prerequisites, &[107, 1, 108, 1, 109, 1]);
    assert_eq!(male_swordman.growth, &[0, 5, 0, 0, 0, 0]);
    assert!(male_swordman.cost.is_empty());
    assert!(!male_swordman.active);
    let male_priest = original_skill_source_metadata(4, 246).unwrap();
    assert_eq!(male_priest.prerequisites, &[56, 1, 57, 1, 58, 1]);
    assert_eq!(male_priest.growth, &[0, 0, 5, 0, 0, 0]);
    assert_ne!(male_swordman, male_priest);
    for job in 16..=255 {
        assert_eq!(
            original_skill_source_metadata(job, 1),
            Err(E::UnknownCareer)
        );
    }
    for job in 0..=15 {
        assert_eq!(
            original_skill_source_metadata(job, u16::MAX),
            Err(E::UnknownSkill)
        );
    }
}
