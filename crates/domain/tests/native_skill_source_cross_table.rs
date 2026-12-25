//! Read-only cross-table source observations. These literal arrays do not
//! determine training, stages, points, character state or content access.
//! C# a29b631: all-job-skills.json 88fc139f, AwakeningRetiredSkills.cs
//! c60e784e, SkillSwitchCN.Pvf.cs 74fdb33f, AwakeningSp.Pvf.cs b88c3eb6.

use dof100_domain::{
    native_skill_source_metadata::{
        NativeSkillSourceMetadataError, original_skill_source_metadata,
    },
    native_special_skill_source_metadata::{
        raw_awakening_retired_skill_list, raw_awakening_sp_source, raw_skill_switch_source_list,
    },
};
use std::collections::BTreeMap;

type LiteralHistogram = BTreeMap<&'static [u16], usize>;

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
}

#[test]
fn original_skill_required_vectors_are_literal_values_including_empty_and_zero() {
    let mut counts = LiteralHistogram::new();
    for job in 0..16 {
        for skill in 0..=u16::MAX {
            match original_skill_source_metadata(job, skill) {
                Ok(row) => *counts.entry(row.required).or_default() += 1,
                Err(NativeSkillSourceMetadataError::UnknownSkill) => {}
                Err(other) => panic!("unexpected source error {other:?}"),
            }
        }
    }
    let expected = LiteralHistogram::from([
        (&[][..], 6),
        (&[0][..], 15),
        (&[1][..], 454),
        (&[2][..], 16),
        (&[5][..], 52),
        (&[10][..], 84),
        (&[14][..], 1),
        (&[15][..], 288),
        (&[18][..], 2),
        (&[20][..], 289),
        (&[22][..], 2),
        (&[25][..], 157),
        (&[30][..], 167),
        (&[35][..], 137),
        (&[40][..], 90),
        (&[45][..], 80),
        (&[48][..], 64),
        (&[50][..], 362),
        (&[55][..], 545),
        (&[60][..], 134),
        (&[65][..], 12),
        (&[70][..], 131),
        (&[75][..], 150),
        (&[80][..], 65),
        (&[85][..], 69),
        (&[95][..], 253),
        (&[99][..], 2),
        (&[100][..], 128),
    ]);
    assert_eq!(counts, expected);
    assert_eq!(counts.len(), 28);
    assert_eq!(counts.values().sum::<usize>(), 3755);
}

fn join_literal(
    hash: &mut u64,
    counts: &mut LiteralHistogram,
    group: u8,
    job: u8,
    branch: u8,
    skill: u16,
) {
    let row = original_skill_source_metadata(job, skill).unwrap();
    *counts.entry(row.required).or_default() += 1;
    hash_bytes(hash, &[group, job, branch]);
    hash_bytes(hash, &skill.to_le_bytes());
    hash_bytes(hash, &[row.required.len() as u8]);
    for &literal in row.required {
        hash_bytes(hash, &literal.to_le_bytes());
    }
}

#[test]
fn all_445_auxiliary_source_id_records_join_by_exact_job_and_skill() {
    let mut hashes = [0xcbf2_9ce4_8422_2325; 3];
    let mut counts: [LiteralHistogram; 3] = std::array::from_fn(|_| LiteralHistogram::new());
    let mut groups = 0;
    for job in 0..16 {
        for &skill in raw_awakening_retired_skill_list(job).unwrap() {
            join_literal(&mut hashes[0], &mut counts[0], 0, job, 0, skill);
        }
        for branch in 0..=u8::MAX {
            if let Some(skills) = raw_skill_switch_source_list(job, branch) {
                groups += 1;
                for &skill in skills {
                    join_literal(&mut hashes[1], &mut counts[1], 1, job, branch, skill);
                }
            }
        }
        for skill in 0..=u16::MAX {
            if raw_awakening_sp_source(job, skill).is_some() {
                join_literal(&mut hashes[2], &mut counts[2], 2, job, 0, skill);
            }
        }
    }
    assert_eq!(groups, 63);
    assert_eq!(
        counts[0],
        LiteralHistogram::from([
            (&[50][..], 1),
            (&[85][..], 1),
            (&[95][..], 126),
            (&[100][..], 63)
        ])
    );
    assert_eq!(
        counts[1],
        LiteralHistogram::from([
            (&[15][..], 12),
            (&[20][..], 16),
            (&[25][..], 14),
            (&[30][..], 21),
            (&[35][..], 2),
        ])
    );
    assert_eq!(
        counts[2],
        LiteralHistogram::from([(&[48][..], 63), (&[75][..], 63), (&[85][..], 63)])
    );
    assert_eq!(counts.iter().flat_map(|h| h.values()).sum::<usize>(), 445);
    assert_eq!(
        hashes,
        [
            0xb0f8_f590_a578_cc27,
            0x31c7_d604_710e_ea85,
            0x8fed_2aff_ea4a_e944
        ]
    );
    // Preserve both unusual raw source rows; don't replace them with a guessed category.
    assert!(raw_awakening_retired_skill_list(3).unwrap().contains(&83));
    assert!(raw_awakening_retired_skill_list(3).unwrap().contains(&247));
    assert_eq!(
        original_skill_source_metadata(3, 83).unwrap().required,
        &[50]
    );
    assert_eq!(
        original_skill_source_metadata(3, 247).unwrap().required,
        &[85]
    );
}
