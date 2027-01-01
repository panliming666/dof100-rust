//! Stage newcomer C160. Match the held child against its own pinned choices,
//! then commit the debit and the new specialty inventory as one candidate.
use super::*;
use crate::{
    avatar_inventory, pet_inventory, skill_switch_projection::SkillSwitchCatalog,
    town_entry::EntryPacket,
};
use std::collections::{BTreeMap, BTreeSet};

const CLONE: u32 = 498000101;
const SUMMER: u32 = 498000102;

fn selection(body: &[u8], n: usize) -> Option<(Vec<u32>, BTreeMap<u32, u8>)> {
    let at = 8 + 4 * n;
    let options = usize::from(*body.get(at)?);
    if body.len() != at + 2 + 5 * options || body.last() != Some(&0) || options > n {
        return None;
    }
    let id = |r: &[u8]| u32::from_le_bytes(r[..4].try_into().unwrap());
    let items = body[8..at].chunks_exact(4).map(id).collect::<Vec<_>>();
    let mut abilities = BTreeMap::new();
    for pair in body[at + 1..body.len() - 1].chunks_exact(5) {
        let item = id(pair);
        if !items.contains(&item) || pair[4] == 255 || abilities.insert(item, pair[4]).is_some() {
            return None;
        }
    }
    Some((items, abilities))
}

fn add_avatars(state: &mut Value, rewards: &[Reward], now: i64) -> Option<Vec<i32>> {
    let end = 119 + i32::from(avatar_inventory::extra_slots(state));
    let existing = avatar_inventory::read_bag(state);
    let occupied = existing.iter().map(|v| v.slot).collect::<BTreeSet<_>>();
    if state["avatar_inventory"].is_null() {
        state["avatar_inventory"] = json!([]);
    }
    let rows = state["avatar_inventory"].as_array_mut()?;
    if existing.len() != rows.len()
        || occupied.len() != rows.len()
        || occupied.iter().any(|&p| p > end)
    {
        return None;
    }
    let slots = (0..=end)
        .filter(|p| !occupied.contains(p))
        .take(rewards.len())
        .collect::<Vec<_>>();
    if slots.len() != rewards.len() {
        return None;
    }
    for (&slot, r) in slots.iter().zip(rewards) {
        rows.push(json!([slot, r.item, r.model, now, 1, r.ability]));
    }
    rows.sort_by_key(|v| v[0].as_i64());
    Some(slots)
}

pub(super) fn gift(
    row: &CharacterRecord,
    body: &[u8],
    source: u32,
    expires: Option<i64>,
    now: i64,
) -> Result<Option<(GiftPlan, CharacterRecord)>, StoreError> {
    let (n, kind) = match source {
        CLONE => (8, "avatar"),
        SUMMER => (1, "creature"),
        _ => return Ok(None),
    };
    let Some((ids, abilities)) = selection(body, n) else {
        return Ok(None);
    };
    let Some(choice) =
        catalog()?.appearance_choice(source, expires, row.job, now, [body[6], body[7]], &ids)
    else {
        return Ok(None);
    };
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let state = row.state()?;
    let mut inventory = tutorial_flags::inventory(&state, now);
    if inventory.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != inventory.len() {
        return Ok(None);
    }
    let Some(at) = inventory
        .iter()
        .position(|v| *v == (i32::from(slot), i64::from(source), 1))
    else {
        return Ok(None);
    };
    inventory.remove(at);
    inventory.sort_by_key(|r| r.0);
    let Some(mut next) = write_spend(&state, &inventory, now)? else {
        return Ok(None);
    };
    if !tutorial_flags::clear_position(&mut next, &state, slot.into(), false, now) {
        return Ok(None);
    }
    let mut rewards = Vec::with_capacity(n);
    let mut parts = BTreeSet::new();
    for g in choice.grants {
        let item = i64::from(g.id);
        let ability = i32::from(abilities.get(&g.id).copied().unwrap_or_default());
        if source == CLONE {
            let catalog = SkillSwitchCatalog::pinned()?;
            let Some(part) = catalog.avatar_slot(item) else {
                return Ok(None);
            };
            if !parts.insert(part) || !catalog.avatar_allowed(row, item, part, ability) {
                return Ok(None);
            }
        } else if !abilities.is_empty() {
            return Ok(None);
        }
        rewards.push(Reward {
            item,
            count: 1,
            kind: kind.into(),
            model: 3,
            ability,
            upgrade: 0,
            forge: 0,
        });
    }
    let new_avatar_slots = if source == CLONE {
        let Some(added) = add_avatars(&mut next, &rewards, now) else {
            return Ok(None);
        };
        added
    } else {
        let Some(pets) = crate::dark_remodel::summer_pet(&next, ids[0]) else {
            return Ok(None);
        };
        next["pet_inventory"] = pets;
        Vec::new()
    };
    let plan = GiftPlan {
        slot,
        source: source.into(),
        open_count: 1,
        inventory,
        rewards,
        new_avatar_slots,
    };
    let mut candidate = row.clone();
    candidate.state_json = crate::source_state_json::state(&next)?;
    // Preflight the same native notifications before persistence. A bad old
    // pet name or an unreadable slot must not spend the selected gift.
    if additions(&candidate, &plan, now).is_err() {
        return Ok(None);
    }
    Ok(Some((plan, candidate)))
}

pub(crate) fn additions(
    row: &CharacterRecord,
    plan: &GiftPlan,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let notice = |opcode, body| EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    };
    match u32::try_from(plan.source).ok() {
        Some(CLONE) => {
            let bag = avatar_inventory::read_bag(&row.state()?);
            if plan.new_avatar_slots.len() != 8 || plan.rewards.len() != 8 {
                return Err(StoreError::InvalidRecord);
            }
            plan.new_avatar_slots
                .iter()
                .zip(&plan.rewards)
                .map(|(&slot, reward)| {
                    let av = bag
                        .iter()
                        .find(|v| {
                            v.slot == slot
                                && v.item == reward.item
                                && v.ability == reward.ability
                                && v.period == 3
                        })
                        .ok_or(StoreError::InvalidRecord)?;
                    Ok(notice(916, avatar_inventory::bag_row(av, now)?))
                })
                .collect()
        }
        Some(SUMMER) => {
            let pets = pet_inventory::read_pets(row)?;
            // SendPetsAsync also reconciles the worn pet and native weapon cache.
            let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?;
            Ok(vec![
                notice(105, pet_inventory::pet_details_body(&pets)?),
                notice(13, pet_inventory::pet_bag_body(&pets)?),
                notice(13, worn),
                notice(14, weapon),
            ])
        }
        _ => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_resources::{Binding, Choice};

    const NOW: i64 = 1798300000;

    fn role(item: u32) -> CharacterRecord {
        crate::ordinary_hell::tests::fixture(json!([[65, item, 1]]))
            .characters
            .remove(0)
    }
    fn body(tab: u8, ids: &[u32], options: &[(u32, u8)]) -> Vec<u8> {
        let mut b = vec![65, 0, 1, 0, 0, 0, tab, 0];
        for i in ids {
            b.extend(i.to_le_bytes());
        }
        b.push(options.len() as u8);
        for &(id, opt) in options {
            b.extend(id.to_le_bytes());
            b.push(opt);
        }
        b.push(0);
        b
    }
    fn open(row: &CharacterRecord, b: &[u8]) -> Option<(GiftPlan, CharacterRecord)> {
        crate::starter86::gift(row, b, 160, NOW).unwrap()
    }
    #[test]
    fn options_are_bounded_unique_and_refer_to_selected_ids() {
        let b = body(0, &[20, 30], &[(30, 3), (20, 1)]);
        assert_eq!(selection(&b, 2).unwrap().1[&20], 1);
        for i in 0..b.len() {
            assert!(selection(&b[..i], 2).is_none());
        }
        for opt in [
            &[(20, 1), (20, 3)],
            &[(10, 2), (30, 0)],
            &[(20, 255), (30, 1)],
        ] {
            assert!(selection(&body(0, &[20, 30], opt), 2).is_none());
        }
    }
    #[test]
    #[ignore = "requires independent private stage starter index"]
    fn clone_all_classes_exact_bundle_or_no_spend() {
        let source = Grant {
            id: CLONE,
            count: 1,
            binding: Binding::Character,
            expires_at: None,
            upgrade: 0,
            separate: 0,
            extra: vec![],
            flag: 0,
        };
        for (job, tab) in [0, 2, 3, 4, 5, 6, 7, 8, 9, 0, 4, 1, 10, 11, 12, 13]
            .into_iter()
            .enumerate()
        {
            let mut row = role(CLONE);
            row.job = job as u8;
            let mut state = row.state().unwrap();
            state["job"] = json!(job);
            state["avatar_inventory"] = json!([[1, 104550654, 3, NOW, 1, 0]]);
            row.state_json = state.to_string();
            let mut ids = catalog()
                .unwrap()
                .open(
                    &source,
                    row.job,
                    Choice::Category([tab, 0]),
                    NOW,
                    &mut |_| 0,
                )
                .unwrap()
                .grants
                .into_iter()
                .map(|g| g.id)
                .collect::<Vec<_>>();
            ids.reverse();
            let b = body(tab, &ids, &[(ids[0], 3)]);
            let (p, after) = open(&row, &b).unwrap_or_else(|| panic!("clone job {job} tab {tab}"));
            assert_eq!(p.new_avatar_slots, [0, 2, 3, 4, 5, 6, 7, 8]);
            let state = after.state().unwrap();
            assert_eq!(
                state["avatar_inventory"][0],
                json!([0, ids[0], 3, NOW, 1, 3])
            );
            assert!(tutorial_flags::inventory(&state, NOW).is_empty());
            assert!(open(&after, &b).is_none());
            assert!(open(&row, &body((tab + 1) % 14, &ids, &[])).is_none());
            assert!(open(&row, &body(tab, &ids[..7], &[])).is_none());
            let mut wrong = row.clone();
            wrong.job = (row.job + 1) % 16;
            assert!(open(&wrong, &b).is_none());
            ids[0] = ids[1];
            assert!(open(&row, &body(tab, &ids, &[])).is_none());
            let mut full = row.state().unwrap();
            full["avatar_inventory"] = Value::Array(
                (0..113)
                    .map(|i| json!([i, 104550654, 3, NOW, 1, 0]))
                    .collect(),
            );
            row.state_json = full.to_string();
            assert!(open(&row, &b).is_none());
        }
    }
    #[test]
    #[ignore = "requires independent private stage starter index"]
    fn summer_pet_one_choice_or_keep_box() {
        let mut row = role(SUMMER);
        let mut s = row.state().unwrap();
        s["pet_inventory"] = json!([
            {"Slot":0,"Item":400990077,"Serial":3,"Locked":true},
            {"Slot":1001,"Item":400990078,"Serial":5},
            {"Slot":216,"Item":12345,"Serial":200}
        ]);
        row.state_json = s.to_string();
        for pet in [400990077, 400990078] {
            let b = body(0, &[pet], &[]);
            let (_, after) = open(&row, &b).unwrap();
            let pets = pet_inventory::read_pets(&after).unwrap();
            assert_eq!(pets.len(), 4);
            assert_eq!(
                after.state().unwrap()["pet_inventory"][0],
                s["pet_inventory"][0]
            );
            let p = pets.iter().find(|v| v.slot == 1).unwrap();
            assert_eq!((p.item, p.serial, p.level, p.satiety), (pet, 6, 1, 100));
            assert!(open(&after, &b).is_none());
            assert!(open(&row, &body(0, &[pet], &[(pet, 1)])).is_none());
            assert!(open(&row, &body(1, &[pet], &[])).is_none());
            assert!(
                crate::starter86::gift(&row, &b, 510, NOW)
                    .unwrap()
                    .is_none()
            );
        }
        for ids in [vec![], vec![400990079], vec![400990077, 400990078]] {
            assert!(open(&row, &body(0, &ids, &[])).is_none());
        }
        let b = body(0, &[400990077], &[]);
        s["pet_inventory"][1]["Serial"] = json!(u32::MAX);
        row.state_json = s.to_string();
        assert!(open(&row, &b).is_none());
        s["pet_inventory"] = Value::Array(
            (0..160)
                .map(|i| json!({"Slot":i,"Item":400990077,"Serial":i+1}))
                .collect(),
        );
        row.state_json = s.to_string();
        assert!(open(&row, &b).is_none());
    }
}
