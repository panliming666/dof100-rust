use dof100_domain::native_other_job_tp_metadata::{
    NativeOtherJobTpClassification as C, NativeOtherJobTpError as E,
    original_other_job_tp_classification, original_other_job_tp_rank_cost,
};

// Independently extracted source row counts, TP row counts and FNV-1a64
// of sorted (skill_id:u16 LE, vector length:u8, exact vector bytes) from
// the actual uncompressed JSON metadata, not from the packed Rust table.
const SOURCE_SUMMARY: [(u8, usize, usize, u64); 14] = [
    (0, 277, 67, 0x10b6_789d_4a07_e741),
    (1, 228, 55, 0xff7a_39c8_13cb_15e9),
    (2, 279, 70, 0x405e_fce9_6446_091d),
    (3, 320, 79, 0x3eb3_d10b_32a5_a93b),
    (4, 256, 62, 0xde8c_a1f4_8a29_cbac),
    (5, 231, 55, 0x7aa5_6227_4119_492b),
    (6, 251, 68, 0x161c_f7a2_078c_512b),
    (7, 241, 64, 0xc982_cccb_6513_3506),
    (8, 269, 70, 0x7392_bfb5_0b5e_4f77),
    (11, 290, 85, 0xb964_cba3_32ba_562c),
    (12, 260, 68, 0x2ce3_ceef_448a_fbb2),
    (13, 214, 55, 0xb1dd_d900_5d4b_195d),
    (14, 222, 58, 0x5213_7dd6_98c9_e2a3),
    (15, 212, 55, 0x3039_4efd_e99b_2b7e),
];

// Every uncommon cost vector, including original zero-cost TP rows and
// multi-index schedules. These values are factual source classifications.
const SOURCE_EXCEPTIONAL: [(u8, u16, &[u8]); 29] = [
    (0, 143, &[2, 1]),
    (0, 149, &[0]),
    (0, 159, &[3]),
    (0, 160, &[3]),
    (2, 141, &[3]),
    (2, 145, &[3]),
    (2, 162, &[3, 2]),
    (2, 163, &[3, 2]),
    (2, 232, &[4]),
    (4, 139, &[5]),
    (5, 141, &[3]),
    (5, 162, &[3, 2]),
    (5, 163, &[3, 2]),
    (5, 198, &[3]),
    (5, 232, &[4]),
    (6, 140, &[3]),
    (6, 232, &[3]),
    (7, 129, &[3]),
    (8, 224, &[5]),
    (11, 121, &[4]),
    (11, 126, &[4]),
    (11, 135, &[4]),
    (11, 211, &[3]),
    (11, 216, &[3]),
    (11, 235, &[4]),
    (12, 230, &[4, 2]),
    (12, 234, &[2, 2]),
    (13, 212, &[2, 1]),
    (14, 259, &[0]),
];

fn digest_byte(current: u64, byte: u8) -> u64 {
    (current ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

#[test]
fn every_other_career_matches_the_independent_exact_source_catalog_digest() {
    let mut all_rows = 0;
    let mut all_tp = 0;
    for (job, expected_rows, expected_tp, expected_digest) in SOURCE_SUMMARY {
        let mut digest = 0xcbf2_9ce4_8422_2325;
        let mut rows = 0;
        let mut tp = 0;
        for skill in 0..=u16::MAX {
            match original_other_job_tp_classification(job, skill) {
                Ok(classification) => {
                    let costs = match classification {
                        C::NonTp => &[][..],
                        C::Tp(vector) => {
                            assert!(!vector.is_empty());
                            tp += 1;
                            vector
                        }
                    };
                    rows += 1;
                    for byte in skill.to_le_bytes() {
                        digest = digest_byte(digest, byte);
                    }
                    digest = digest_byte(digest, costs.len() as u8);
                    for &cost in costs {
                        digest = digest_byte(digest, cost);
                    }
                    for rank in [1, 2, 3, 255, u16::MAX] {
                        let expected = if costs.is_empty() {
                            None
                        } else {
                            Some(costs[usize::from(rank - 1).min(costs.len() - 1)])
                        };
                        assert_eq!(
                            original_other_job_tp_rank_cost(job, skill, rank),
                            Ok(expected)
                        );
                    }
                }
                Err(error) => assert_eq!(error, E::UnknownSkill),
            }
        }
        assert_eq!(
            (rows, tp, digest),
            (expected_rows, expected_tp, expected_digest)
        );
        all_rows += rows;
        all_tp += tp;
    }
    assert_eq!((all_rows, all_tp), (3550, 911));
}

#[test]
fn all_zero_multistep_and_other_uncommon_source_tp_vectors_are_preserved() {
    for (job, skill, expected) in SOURCE_EXCEPTIONAL {
        assert_eq!(
            original_other_job_tp_classification(job, skill),
            Ok(C::Tp(expected))
        );
        for rank in [1, 2, 3, u16::MAX] {
            assert_eq!(
                original_other_job_tp_rank_cost(job, skill, rank),
                Ok(Some(
                    expected[usize::from(rank - 1).min(expected.len() - 1)]
                ))
            );
        }
    }
    // [0] is genuinely TP rather than an empty source vector.
    assert_eq!(
        original_other_job_tp_classification(0, 149),
        Ok(C::Tp(&[0]))
    );
    assert_eq!(original_other_job_tp_rank_cost(14, 259, 5), Ok(Some(0)));
    // Preserve the two-element [2,2] vector even if rank cost happens to agree.
    assert_eq!(
        original_other_job_tp_classification(12, 234),
        Ok(C::Tp(&[2, 2]))
    );
    // Same ID in distinct careers may have different classes or costs.
    assert_eq!(
        original_other_job_tp_classification(2, 149),
        Ok(C::Tp(&[2]))
    );
    assert_eq!(original_other_job_tp_classification(8, 149), Ok(C::NonTp));
}

#[test]
fn unsupported_careers_unknown_skills_and_zero_rank_fail_closed() {
    for job in 0..=255 {
        if job == 9 || job == 10 || job >= 16 {
            assert_eq!(
                original_other_job_tp_classification(job, 1),
                Err(E::UnsupportedCareer)
            );
        }
    }
    for (job, _, _, _) in SOURCE_SUMMARY {
        assert_eq!(
            original_other_job_tp_classification(job, u16::MAX),
            Err(E::UnknownSkill)
        );
    }
    assert_eq!(
        original_other_job_tp_rank_cost(0, 143, 0),
        Err(E::InvalidRank)
    );
}
