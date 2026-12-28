//! A small legacy reward/inventory guard for the amended shared catalog.
use super::*;

#[test]
fn ordinary_3147_potions_still_use_original_reward_and_slots() {
    let data = catalog().unwrap();
    let row = CharacterRecord {
        id: 1,
        account_id: "fixture".into(),
        slot: 0,
        name: "fixture".into(),
        level: 5,
        job: 0,
        state_json: json!({"grow_type": 0}).to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    let award = resolve(data, &row, 3147, u16::MAX).unwrap().unwrap();
    assert_eq!(award.exp, 4884);
    assert_eq!(award.gold, 0);
    assert_eq!(award.items, vec![(1107, 5), (1113, 5)]);
    let progress = NativeQuestProgressCatalog::pinned().unwrap();
    let state = row.state().unwrap();
    let mut bag = vec![(65, 1107, 3)];
    for (item, count) in award.items {
        assert!(place(data, progress, &state, &mut bag, item, count).unwrap());
    }
    assert_eq!(bag, vec![(65, 1107, 8), (66, 1113, 5)]);
}

#[test]
fn original_13050_and_new_13053_rewards_have_independent_exp() {
    let data = catalog().unwrap();
    let row = CharacterRecord {
        id: 1,
        account_id: "fixture".into(),
        slot: 0,
        name: "fixture".into(),
        level: 85,
        job: 0,
        state_json: json!({"grow_type": 0}).to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    for (id, exp) in [(13050, 635516), (13053, 724212)] {
        let award = resolve(data, &row, id, u16::MAX).unwrap().unwrap();
        assert_eq!(award.exp, exp);
        assert_eq!(award.gold, 0);
        assert_eq!(award.items, vec![(10163959, 15)]);
    }
}
