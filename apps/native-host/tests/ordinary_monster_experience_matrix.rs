//! Ordinary numerical comparison only. The input is the existing fixed
//! C# tutorial-combat metadata (original base table, difficulty multipliers
//! and direct Packets.LevelPenalty observations). No role, route, runtime,
//! event, settlement, asset write or experience award is constructed.
use dof100_native_host::tutorial_combat::monster_experience;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[test]
fn ordinary_monster_experience_matches_fixed_source_full_normal_matrix() {
    let pinned = include_bytes!("../resources/native-entry/tutorial-combat-catalog.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(pinned)),
        "6216bc68ea93c2c27f37bca341f33bc62475fc1b40731d82d6d5901e1d024de2"
    );
    let source: Value = serde_json::from_slice(pinned).unwrap();
    assert_eq!(source["Schema"], 1);
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let base = source["MonsterExperience"].as_array().unwrap();
    let difficulty = source["DifficultyRates"].as_array().unwrap();
    let penalties = source["LevelPenalties"].as_array().unwrap();
    assert_eq!(
        (base.len(), difficulty.len(), penalties.len()),
        (301, 5, 41)
    );
    let penalty = penalties
        .iter()
        .map(|row| {
            let difference = i32::try_from(row["Difference"].as_i64().unwrap()).unwrap();
            let rate = row["Rate"].as_f64().unwrap();
            assert!(rate.is_finite() && rate >= 0.0);
            (difference, rate)
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        penalty.keys().copied().collect::<Vec<_>>(),
        (-20..=20).collect::<Vec<_>>()
    );
    // Restrict this matrix to the original direct C# observations.
    // No extrapolated penalty outside the exported difference range is used.

    let mut count = 0usize;
    for monster_level in 1u8..=100 {
        let original_base = base[usize::from(monster_level)].as_u64().unwrap();
        let original_base = u32::try_from(original_base).unwrap();
        for character_level in 1u8..=100 {
            let difference = i32::from(monster_level) - i32::from(character_level);
            let Some(&rate) = penalty.get(&difference) else {
                continue;
            };
            for (index, difficulty_rate) in difficulty.iter().enumerate() {
                let difficulty_rate = difficulty_rate.as_f64().unwrap();
                assert!(difficulty_rate.is_finite() && difficulty_rate >= 0.0);
                // Original Packets.MonsterKillExp with ordinary multiplier
                // 1.0: truncate base*multiplier, truncate difficulty product,
                // then truncate the level penalty product.
                let first = (f64::from(original_base) * 1.0).trunc();
                let second = (first * difficulty_rate * 1.0).trunc();
                let expected = (second * rate).trunc() as u32;
                assert_eq!(
                    monster_experience(
                        monster_level,
                        character_level,
                        u8::try_from(index).unwrap(),
                    )
                    .unwrap(),
                    expected,
                    "original ordinary level/difficulty numerical mismatch: monster={monster_level}, character={character_level}, difficulty={index}"
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 18_400);
}
