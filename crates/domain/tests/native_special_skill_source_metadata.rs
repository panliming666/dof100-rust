use dof100_domain::native_special_skill_source_metadata::{
    raw_awakening_retired_skill_list, raw_awakening_sp_source, raw_skill_switch_source_list,
    RawAwakeningSpSource,
};

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
}

#[test]
fn exact_retired_source_ids() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut total = 0;
    let counts = [15, 12, 15, 17, 12, 12, 12, 12, 15, 3, 3, 15, 12, 12, 12, 12];
    for job in 0..=u8::MAX {
        if let Some(ids) = raw_awakening_retired_skill_list(job) {
            assert_eq!(ids.len(), counts[usize::from(job)]);
            total += ids.len();
            hash_bytes(&mut hash, &[job, ids.len() as u8]);
            for &id in ids {
                hash_bytes(&mut hash, &id.to_le_bytes());
            }
        } else {
            assert!(job >= 16);
        }
    }
    assert_eq!(total, 191);
    assert_eq!(hash, 0x582f_083e_201e_defd);
}

#[test]
fn exact_switch_source_keys_and_ids() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let (mut groups, mut total) = (0, 0);
    for job in 0..=u8::MAX {
        for branch in 0..=u8::MAX {
            if let Some(ids) = raw_skill_switch_source_list(job, branch) {
                groups += 1;
                total += ids.len();
                hash_bytes(&mut hash, &[job, branch, ids.len() as u8]);
                for &id in ids {
                    hash_bytes(&mut hash, &id.to_le_bytes());
                }
            }
        }
    }
    assert_eq!((groups, total), (63, 65));
    assert_eq!(hash, 0x0ced_a0a7_88c5_25fa);
    assert_eq!(raw_skill_switch_source_list(4, 1), Some(&[45, 258][..]));
    assert_eq!(raw_skill_switch_source_list(4, 3), Some(&[47, 48][..]));
    assert_eq!(raw_skill_switch_source_list(9, 0), Some(&[262][..]));
    assert_eq!(raw_skill_switch_source_list(10, 0), Some(&[267][..]));
    assert_eq!(raw_skill_switch_source_list(255, 255), None);
}

#[test]
fn exact_awakening_sp_source_numbers_and_shapes() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut counts = [0; 5];
    for job in 0..16 {
        for skill in 0..=u16::MAX {
            if let Some(row) = raw_awakening_sp_source(job, skill) {
                hash_bytes(&mut hash, &[job]);
                hash_bytes(&mut hash, &skill.to_le_bytes());
                hash_bytes(&mut hash, &[u8::from(row.separate_first_value)]);
                hash_bytes(&mut hash, &row.first.to_le_bytes());
                hash_bytes(&mut hash, &row.subsequent.to_le_bytes());
                let index = match (row.separate_first_value, row.first, row.subsequent) {
                    (false, 5, 5) => 0,
                    (false, 15, 15) => 1,
                    (false, 35, 35) => 2,
                    (true, 200, 100) => 3,
                    (true, 150, 100) => 4,
                    other => panic!("unexpected source row: {other:?}"),
                };
                counts[index] += 1;
            }
        }
    }
    assert_eq!(counts, [1, 63, 62, 61, 2]);
    assert_eq!(hash, 0xf371_cb0c_669d_b30a);
    assert_eq!(
        raw_awakening_sp_source(9, 257),
        Some(RawAwakeningSpSource {
            first: 5,
            subsequent: 5,
            separate_first_value: false,
        })
    );
    assert_eq!(raw_awakening_sp_source(255, 65535), None);
}
