//! Test-only literal joins of fixed CN100 source data.
//! C# dcaab226: initial-job-skills ed772037, awakening-profiles 2a27044d,
//! awakening-skill-caps 7e7fcd95, FixedSkillLevels.Pvf 95936480,
//! all-job-skills 88fc139f. These comparisons do not interpret any field.

use dof100_domain::{
    native_awakening_source_metadata::{
        NativeAwakeningSourceError, raw_awakening_profile, raw_awakening_skill_vector,
    },
    native_fixed_skill_display::{FixedDisplayError, first_awakening_skill},
    native_initial_skill_source_metadata::{
        NativeInitialSkillSourceError, raw_initial_skill_source_group,
    },
    native_skill_source_metadata::{
        NativeSkillSourceMetadataError, original_skill_source_metadata,
    },
};

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
}

fn hash_words(hash: &mut u64, words: &[u16]) {
    for &word in words {
        hash_bytes(hash, &word.to_le_bytes());
    }
}

fn raw_required(job: u8, skill: u16) -> Option<&'static [u16]> {
    match original_skill_source_metadata(job, skill) {
        Ok(row) => Some(row.required),
        Err(NativeSkillSourceMetadataError::UnknownSkill) => None,
        Err(e) => panic!("unexpected source lookup error {e:?}"),
    }
}

fn hash_required(hash: &mut u64, required: Option<&[u16]>) {
    if let Some(words) = required {
        hash_bytes(hash, &[1, words.len() as u8]);
        hash_words(hash, words);
    } else {
        hash_bytes(hash, &[0]);
    }
}

#[test]
fn initial_triples_and_master_literals_preserve_differences() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let (mut groups, mut rows, mut equal, mut empty) = (0, 0, 0, 0);
    for job in 0..16 {
        for branch in 0..=u8::MAX {
            let group = match raw_initial_skill_source_group(job, branch) {
                Ok(group) => group,
                Err(NativeInitialSkillSourceError::UnknownRawGroup) => continue,
                Err(e) => panic!("unexpected source group error {e:?}"),
            };
            groups += 1;
            for triple in group.triples {
                let required = raw_required(job, triple[0]).unwrap();
                rows += 1;
                equal += usize::from(required == &triple[2..]);
                empty += usize::from(required.is_empty());
                hash_bytes(&mut hash, &[job, branch]);
                hash_words(&mut hash, triple);
                hash_required(&mut hash, Some(required));
            }
        }
    }
    assert_eq!(
        (groups, rows, equal, rows - equal, empty),
        (80, 636, 432, 204, 7)
    );
    assert_eq!(hash, 0xf3fa_7825_4ca1_b887);
}

#[test]
fn awakening_triples_and_selectable_literals_preserve_zero_references() {
    let mut skill_hash = 0xcbf2_9ce4_8422_2325;
    let mut selectable_hash = 0xcbf2_9ce4_8422_2325;
    let (mut profiles, mut triples, mut selectable, mut matched_50, mut matched_85) =
        (0, 0, 0, 0, 0);
    let mut missing = Vec::new();
    for job in 0..16 {
        for branch in 0..=u8::MAX {
            for stage in 1..=3 {
                let row = match raw_awakening_profile(job, branch, stage) {
                    Ok(row) => row,
                    Err(NativeAwakeningSourceError::UnknownRawProfile) => continue,
                    Err(e) => panic!("unexpected raw profile error {e:?}"),
                };
                profiles += 1;
                for triple in row.skills {
                    triples += 1;
                    let raw = raw_required(job, triple[0]).unwrap();
                    assert_eq!(raw, &triple[2..]);
                    hash_bytes(&mut skill_hash, &[job, branch, stage]);
                    hash_words(&mut skill_hash, triple);
                    hash_required(&mut skill_hash, Some(raw));
                }
                for &id in row.selectable {
                    selectable += 1;
                    let raw = raw_required(job, id);
                    match raw {
                        Some([50]) => matched_50 += 1,
                        Some([85]) => matched_85 += 1,
                        None => missing.push((job, branch, stage, id)),
                        Some(other) => panic!("unexpected raw vector {other:?}"),
                    }
                    hash_bytes(&mut selectable_hash, &[job, branch, stage]);
                    hash_words(&mut selectable_hash, &[id]);
                    hash_required(&mut selectable_hash, raw);
                }
            }
        }
    }
    assert_eq!((profiles, triples, selectable), (195, 264, 378));
    assert_eq!((matched_50, matched_85), (183, 189));
    assert_eq!(
        missing,
        [
            (9, 0, 1, 0),
            (9, 0, 2, 0),
            (9, 0, 3, 0),
            (10, 0, 1, 0),
            (10, 0, 2, 0),
            (10, 0, 3, 0)
        ]
    );
    assert_eq!(skill_hash, 0x86f0_1fd4_44b3_2ca7);
    assert_eq!(selectable_hash, 0x3dbf_5c0d_7684_5c16);
}

#[test]
fn every_original_18_number_vector_links_to_exact_master_key() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut count = 0;
    for job in 0..16 {
        for id in 0..=u16::MAX {
            let vector = match raw_awakening_skill_vector(job, id) {
                Ok(vector) => vector,
                Err(NativeAwakeningSourceError::UnknownSkillVector) => continue,
                Err(e) => panic!("unexpected raw vector error {e:?}"),
            };
            let raw = raw_required(job, id).unwrap();
            count += 1;
            hash_bytes(&mut hash, &[job]);
            hash_words(&mut hash, &[id]);
            hash_bytes(&mut hash, vector);
            hash_required(&mut hash, Some(raw));
        }
    }
    assert_eq!(count, 932);
    assert_eq!(hash, 0xc3f9_c6b4_3cb9_58d0);
}

#[test]
fn fixed_id_table_and_profile_id_lists_are_distinct_raw_sources() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut count = 0;
    let mut not_in_selectable = Vec::new();
    for job in 0..16 {
        for branch in 0..=5 {
            // Existing static ID lookup only; no rank display or role evaluation.
            let id = match first_awakening_skill(job, 0x10 | branch) {
                Ok(Some(id)) => id,
                Ok(None) | Err(FixedDisplayError::UnsupportedCareer) => continue,
                Err(e) => panic!("unexpected fixed source error {e:?}"),
            };
            count += 1;
            let required = raw_required(job, id).unwrap();
            assert_eq!(required, &[50]);
            let profile = raw_awakening_profile(job, branch, 1).unwrap();
            let in_skills = profile.skills.iter().any(|triple| triple[0] == id);
            let in_selectable = profile.selectable.contains(&id);
            assert!(in_skills);
            if !in_selectable {
                not_in_selectable.push((job, branch, id));
            }
            hash_bytes(&mut hash, &[job, branch]);
            hash_words(&mut hash, &[id]);
            hash_required(&mut hash, Some(required));
            hash_bytes(&mut hash, &[u8::from(in_skills), u8::from(in_selectable)]);
        }
    }
    assert_eq!(count, 61);
    assert_eq!(
        not_in_selectable,
        [(3, 2, 82), (4, 4, 119), (6, 1, 57), (7, 2, 41), (14, 4, 77)]
    );
    assert_eq!(hash, 0xbec8_a991_ef8e_c6f8);
}
