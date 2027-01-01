//! Operation Hope: use original item IDs throughout the staged rollout.
//! Job/branch is a drop-pool key. Wearability follows [usable job], not
//! that branch. Native booster tabs have a separate ordering from job IDs.
use crate::{ordinary_armor_catalog::ArmorRule, skill_switch_projection::SkillSwitchCatalog};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub(crate) const FRAGMENT: u32 = 10307438;
pub(crate) const BRIGHT: u32 = 10307917;
pub(crate) const BOXES: [u32; 6] = [10307547, 10307548, 10307549, 10307684, 10307685, 10307918];
#[derive(serde::Deserialize)]
struct Group(u8, u8, Vec<[u32; 6]>);
#[derive(Clone, Copy, PartialEq, Eq)]
struct Piece {
    job: u8,
    slot: u8,
    set: u16,
    source: u32,
    tab: u8,
    sub: u8,
}
struct Index {
    personal: BTreeMap<(u8, u8), Vec<u32>>,
    ordinary: Vec<u32>,
    pieces: BTreeMap<u32, Piece>,
}
fn load() -> Option<Index> {
    let groups: Vec<Group> =
        serde_json::from_slice(include_bytes!("../resources/native-entry/hope-gear86.json"))
            .ok()?;
    let mut personal = BTreeMap::new();
    let mut ordinary = BTreeSet::new();
    let mut pieces = BTreeMap::new();
    let rules = SkillSwitchCatalog::pinned().ok()?;
    for Group(job, branch, group) in groups {
        let mut pool = Vec::new();
        for [item, slot, set, source, tab, sub] in group {
            let [part, minimum, start, end, _] = rules.known_equipment_rule(item.into())?;
            let piece = Piece {
                job,
                slot: slot.try_into().ok()?,
                set: set.try_into().ok()?,
                source,
                tab: tab.try_into().ok()?,
                sub: sub.try_into().ok()?,
            };
            if job >= 16
                || set == 0
                || !BOXES.contains(&source)
                || (part, minimum, start, end) != (i32::from(piece.slot), 95, 9, 64)
                || pieces
                    .insert(item, piece)
                    .is_some_and(|other| other != piece)
            {
                return None;
            }
            if !matches!((job, branch), (2 | 11, 5)) {
                ordinary.insert(item);
            }
            pool.push(item);
        }
        if pool.is_empty() || personal.insert((job, branch), pool).is_some() {
            return None;
        }
    }
    (pieces.len() == 1152 && personal.len() == 64 && ordinary.len() == 1116).then(|| Index {
        personal,
        ordinary: ordinary.into_iter().collect(),
        pieces,
    })
}
fn index() -> Option<&'static Index> {
    static INDEX: OnceLock<Option<Index>> = OnceLock::new();
    INDEX.get_or_init(load).as_ref()
}
pub(crate) fn gear_pool(job: u8, branch: u8) -> Option<&'static [u32]> {
    index()?.personal.get(&(job, branch)).map(Vec::as_slice)
}
pub(crate) fn all_pool() -> &'static [u32] {
    index().map_or(&[], |i| i.ordinary.as_slice())
}
pub(crate) fn is_gear(item: i64) -> bool {
    piece(item).is_some()
}
fn piece(item: i64) -> Option<Piece> {
    index()?.pieces.get(&u32::try_from(item).ok()?).copied()
}
pub(crate) fn wear(item: i64) -> Option<ArmorRule> {
    if !crate::campaign86::j_profile() {
        return None;
    }
    let p = piece(item)?;
    let actor = (12..=25).find(|&a| crate::worn_inventory::internal_slot(a) == p.slot)?;
    Some(ArmorRule {
        internal: p.slot.into(),
        actor: actor.into(),
    })
}
pub(crate) fn wearable(item: i64, slot: i32, job: u8, level: u8) -> bool {
    level >= 86 && piece(item).is_some_and(|p| p.job == job && i32::from(p.slot) == slot)
}
pub(crate) fn options(source: u32) -> impl Iterator<Item = (u32, u8, u8)> {
    index()
        .into_iter()
        .flat_map(|i| i.pieces.iter())
        .filter(move |(_, p)| p.source == source)
        .map(|(&id, p)| (id, p.tab, p.sub))
}
pub(crate) fn set_tiers(state: &serde_json::Value, now: i64) -> BTreeMap<u16, u8> {
    let mut sets = BTreeMap::<u16, BTreeSet<i32>>::new();
    for (slot, item) in crate::skill_switch_projection::equipment(state, now) {
        if let Some(p) = piece(item)
            && slot == i32::from(p.slot)
        {
            sets.entry(p.set).or_default().insert(slot);
        }
    }
    sets.into_iter()
        .filter_map(|(id, parts)| {
            // 192 special sets have one tier. The other 64 sets have
            // two, so reaching 6 or 9 pieces must refresh worn rows.
            match parts.len() {
                3 if parts.iter().all(|slot| (18..=20).contains(slot)) => Some((id, 3)),
                6..=8 => Some((id, 6)),
                9 => Some((id, 9)),
                _ => None,
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn hope_pool_is_complete_and_deduplicated() {
        assert_eq!(all_pool().len(), 1116);
        assert_eq!(gear_pool(14, 0), gear_pool(14, 1));
        assert_eq!(gear_pool(4, 3).unwrap().len(), 36);
        assert!(gear_pool(255, 0).is_none());
        assert!(!is_gear(-1));
        for job in [2, 11] {
            assert!(
                gear_pool(job, 5)
                    .unwrap()
                    .iter()
                    .all(|i| !all_pool().contains(i))
            );
        }
        assert_eq!(BOXES.into_iter().flat_map(options).count(), 1152);
        let items = gear_pool(0, 1)
            .unwrap()
            .iter()
            .map(|&i| json!([piece(i.into()).unwrap().slot, i]))
            .collect::<Vec<_>>();
        for n in 5..=8 {
            let tiers = set_tiers(&json!({"equipment":items[..n]}), 0);
            assert_eq!(tiers.get(&12806).copied(), (n >= 6).then_some(6));
        }
        assert_eq!(
            set_tiers(&json!({"equipment":items}), 0),
            BTreeMap::from([(12806, 9), (13000, 3), (13001, 3), (13120, 3)])
        );
    }
    #[test]
    #[ignore = "private J profile"]
    fn hope_switch_respects_job_level_and_ear_unlock() {
        use crate::skill_switch_projection::{SwitchSetPlan, active_switch, can_put_on, plan_set};
        let mut snapshot =
            crate::ordinary_hell::tests::fixture(json!([[9, 100070640, 1], [10, 100390061, 1]]));
        let row = &mut snapshot.characters[0];
        let now = 1798300000;
        assert!(!can_put_on(row, 100070640, 13, true).unwrap());
        row.job = 0;
        let mut s = row.state().unwrap();
        s["job"] = json!(0);
        s["grow_type"] = json!(1);
        s["skills"] = json!([[38, 1, 1]]);
        row.state_json = s.to_string();
        row.level = 85;
        assert!(!can_put_on(row, 100070640, 13, true).unwrap());
        row.level = 86;
        assert!(can_put_on(row, 100070640, 13, false).unwrap());
        assert!(!can_put_on(row, 100390061, 20, false).unwrap());
        s["ex_equip_slot_stat"] = json!(19);
        row.state_json = s.to_string();
        assert!(can_put_on(row, 100390061, 20, false).unwrap());
        assert!(!can_put_on(row, 100390061, 13, false).unwrap());
        assert!(!can_put_on(row, 100390001, 20, true).unwrap());
        for b in [
            [38, 0, 38, 49, 255, 255],
            [38, 0, 14, 0, 9, 0],
            [38, 0, 25, 0, 10, 0],
        ] {
            match plan_set(row, &b, now, false).unwrap() {
                SwitchSetPlan::Changed(next) => *row = next,
                SwitchSetPlan::Rejected(reason) => panic!("{reason}"),
                SwitchSetPlan::Unchanged(_) => panic!(),
            }
        }
        let active = active_switch(row, now, false).unwrap();
        assert_eq!(active.skill, 38);
        assert_eq!(active.parts.len(), 2);
    }
}
