//! I client only. A drop-table entry alone must not authorize a worn slot.
//! Use the intersection with the existing C# slot/level table and PVF jobs.
use super::{ArmorRule, StoreError, Value};
use crate::skill_switch_projection::SkillSwitchCatalog;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

const HASH: &str = "e6ce8ba0c18912fee73330dfc4d345d5e3a47e0ec60a952b77ac6e3a78646df3";
const INVALID: StoreError = StoreError::InvalidRecord;

#[derive(serde::Deserialize)]
struct Index {
    // Internal slot, required level, job mask, part-set index.
    rows: BTreeMap<u32, (i32, i32, u16, u16)>,
    thresholds: BTreeMap<u16, usize>,
}

fn armor(internal: i32) -> Option<ArmorRule> {
    let actor =
        (12..=23).find(|&a| i32::from(crate::worn_inventory::internal_slot(a)) == internal)?;
    Some(ArmorRule {
        internal,
        actor: actor.into(),
    })
}

fn load() -> Result<Index, StoreError> {
    let root = std::env::var_os("DNF100_STORY86_DIR").ok_or(INVALID)?;
    let index: Index =
        crate::stage_resources::read(std::path::Path::new(&root), "epic-wear86.json", HASH)
            .map_err(|_| INVALID)?;
    let pack = crate::stage_resources::configured()?.ok_or(INVALID)?;
    if !index.rows.keys().copied().eq(pack.hell.legacy_equipment()) {
        return Err(INVALID);
    }
    let rules = SkillSwitchCatalog::pinned()?;
    let mut groups = BTreeMap::<u16, BTreeSet<i32>>::new();
    for (&item, &(slot, level, jobs, group)) in &index.rows {
        let item = i64::from(item);
        let [part, minimum, first, last, _] = rules.known_equipment_rule(item).ok_or(INVALID)?;
        if (slot, level, 9, 64) != (part, minimum, first, last)
            || jobs == 0
            || armor(slot).is_none()
            || slot == 11
                && rules
                    .known_weapon_rule(item)
                    .is_none_or(|w| w[2] != i32::from(jobs))
            || group != 0 && !groups.entry(group).or_default().insert(slot)
        {
            return Err(INVALID);
        }
    }
    if groups.len() != index.thresholds.len()
        || groups
            .iter()
            .any(|(id, slots)| index.thresholds.get(id) != Some(&slots.len()))
    {
        return Err(INVALID);
    }
    Ok(index)
}

fn index() -> Result<&'static Index, StoreError> {
    static INDEX: OnceLock<Result<Index, StoreError>> = OnceLock::new();
    INDEX.get_or_init(load).as_ref().map_err(|e| *e)
}

pub(crate) fn validate() -> Result<(), StoreError> {
    index().map(|_| ())
}

pub(crate) fn epic_meta(item: u32) -> Option<(u8, u8, u8)> {
    if !crate::campaign86::single_awakening() {
        return None;
    }
    let &(part, level, _, _) = index().ok()?.rows.get(&item)?;
    Some((part as u8, level as u8, 4))
}

pub(super) fn lookup(item: i64, job: Option<u8>) -> Option<ArmorRule> {
    if !crate::campaign86::single_awakening() {
        return None;
    }
    let item = u32::try_from(item).ok()?;
    // The new character may still be wearing the original six creation
    // pieces. Do not require an unrelated NPC purchase before the first swap.
    if let Some(template) =
        dof100_domain::native_starter_equipment::starter_equipment_metadata(item)
    {
        if let (Some(job), Some(rule)) = (job, template.weapon_rule)
            && !rule.allows_job(job)
        {
            return None;
        }
        return armor(i32::from(template.slot.internal_slot()));
    }
    let &(part, _, mask, _) = index().ok()?.rows.get(&item)?;
    if let Some(job) = job
        && (job >= 16 || (mask & (1 << job)) == 0)
    {
        return None;
    }
    armor(part)
}

// Compare only effective equipped pieces. Never persist a second copy of
// client stats, elemental procs or effects. The client's set EQU scripts
// evaluate the complete worn view at the corresponding piece thresholds.
pub(crate) fn active_sets(state: &Value, now: i64) -> Result<BTreeSet<u16>, StoreError> {
    Ok(matching(index()?, state, now))
}

fn matching(book: &Index, state: &Value, now: i64) -> BTreeSet<u16> {
    let mut groups = BTreeMap::<u16, BTreeSet<i32>>::new();
    for (slot, item) in crate::skill_switch_projection::equipment(state, now) {
        if let Some(&(part, _, _, group)) = book.rows.get(&(item as u32))
            && group != 0
            && slot == part
        {
            groups.entry(group).or_default().insert(slot);
        }
    }
    groups
        .into_iter()
        .filter_map(|(id, parts)| (book.thresholds.get(&id) == Some(&parts.len())).then_some(id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{
        Context, EntryPacket, NativeAccountSnapshot, Plan, Request, parse, plan, replies,
    };
    use super::*;
    use crate::ordinary_hell::tests::fixture;
    use serde_json::json;
    const NOW: i64 = 1798300000;

    #[test]
    fn duplicates_bag_wrong_part_and_expiry_never_fill_a_set() {
        let book = Index {
            rows: BTreeMap::from([
                (1, (21, 85, 65535, 3)),
                (2, (22, 85, 65535, 3)),
                (3, (23, 85, 65535, 3)),
            ]),
            thresholds: BTreeMap::from([(3, 3)]),
        };
        let mut state = json!({"equipment":[[21,1],[22,2],[21,1],[23,2]],"inventory":[[9,3,1]]});
        assert!(matching(&book, &state, NOW).is_empty());
        state["equipment"] = json!([[21, 1], [22, 2], [23, 3]]);
        state["equipment_craft"] = json!({"65559":{"Item":3,"GrowthUntil":NOW+1}});
        assert_eq!(matching(&book, &state, NOW), BTreeSet::from([3]));
        assert!(matching(&book, &state, NOW + 1).is_empty());
    }

    fn request(bag: u16, item: u32, actor: u16, prior: u32) -> Request {
        let mut body = [0; 28];
        body[1..3].copy_from_slice(&bag.to_le_bytes());
        body[3..7].copy_from_slice(&item.to_le_bytes());
        body[7] = 1;
        body[11] = 3;
        body[12..14].copy_from_slice(&actor.to_le_bytes());
        body[14..18].copy_from_slice(&prior.to_le_bytes());
        parse(&body).unwrap()
    }
    fn wear(
        s: &mut NativeAccountSnapshot,
        bag: u16,
        item: u32,
        actor: u16,
        prior: u32,
    ) -> Vec<EntryPacket> {
        let req = request(bag, item, actor, prior);
        let before = &s.characters[0];
        let Plan::Changed { row, result } = plan(s, before, req, NOW).unwrap() else {
            panic!("wear rejected: {item} -> {actor}")
        };
        let packets = replies(
            s,
            &row,
            before,
            req,
            result,
            &Context {
                current: true,
                phase: "Town",
                now: NOW,
                fixed_revision: Some(0),
                guild: (0, 0),
            },
        )
        .unwrap();
        let update = worn(&packets, 14).unwrap();
        let relog = crate::worn_inventory::ordinary_worn13(&row, NOW).unwrap();
        let saved = relog[3..]
            .chunks_exact(153)
            .find(|r| r[0] == actor as u8)
            .unwrap();
        assert_eq!(update, saved);
        s.characters[0] = row;
        packets
    }

    fn worn(packets: &[EntryPacket], opcode: u16) -> Option<&[u8]> {
        packets
            .iter()
            .find(|p| p.class == 0 && p.opcode == opcode && p.body[0] == 3)
            .map(|p| &p.body[3..])
    }

    #[test]
    #[ignore = "requires J profile and private epic index"]
    fn hope_three_piece_wear_refreshes_set_and_ear_on_relog() {
        let mut s = fixture(json!([
            [9, 100344958, 1],
            [10, 100353139, 1],
            [11, 100390093, 1]
        ]));
        let mut state = s.characters[0].state().unwrap();
        state["ex_equip_slot_stat"] = json!(19);
        s.characters[0].state_json = state.to_string();
        for (bag, item, actor) in [(9, 100344958, 22), (10, 100353139, 23), (11, 100390093, 25)] {
            let packets = wear(&mut s, bag, item, actor, 0);
            assert_eq!(worn(&packets, 13).is_some(), bag == 11);
        }
        assert!(
            crate::hope_gear::set_tiers(&s.characters[0].state().unwrap(), NOW)
                .contains_key(&13032)
        );
    }

    #[test]
    #[ignore = "requires I profile and private epic index"]
    fn exchange_amplified_coat_completes_and_breaks_set() {
        let mut s = fixture(json!([
            [9, 100070158, 1],
            [10, 100170142, 1],
            [11, 100120151, 1],
            [12, 100220137, 1],
            [13, 100270134, 1]
        ]));
        let mut st = s.characters[0].state().unwrap();
        st["equipment"] = json!([[13, 400080184]]);
        st["equipment_craft"] = json!({"9":{"Item":100070158,"Type":1,"Upgrade":12,"Value":145,"Myth":"","Quality":99}, "65549":{"Item":400080184,"Upgrade":5,"Myth":""}});
        s.characters[0].state_json = st.to_string();
        let p = wear(&mut s, 9, 100070158, 14, 400080184);
        let r = worn(&p, 14).unwrap();
        assert_eq!(r[10], 12);
        assert_eq!(r[19], 1);
        assert_eq!(&r[20..22], &145u16.to_le_bytes());
        assert_eq!(&r[6..10], &99u32.to_le_bytes());
        assert!(worn(&p, 13).is_none());
        for (bag, item, actor) in [
            (10, 100170142, 15),
            (11, 100120151, 16),
            (12, 100220137, 18),
            (13, 100270134, 17),
        ] {
            let p = wear(&mut s, bag, item, actor, 0);
            let active = active_sets(&s.characters[0].state().unwrap(), NOW).unwrap();
            assert_eq!(worn(&p, 13).is_some(), bag == 13);
            assert_eq!(active.contains(&11469), bag == 13);
        }
        let p = wear(&mut s, 9, 400080184, 14, 100070158);
        assert!(worn(&p, 13).is_some());
        assert_eq!(worn(&p, 14).unwrap()[10], 5);
        let after = s.characters[0].state().unwrap();
        assert!(active_sets(&after, NOW).unwrap().is_empty());
        assert_eq!(after["equipment_craft"], st["equipment_craft"]);
    }

    #[test]
    #[ignore = "requires I profile and private epic index"]
    fn weapon_forge_relog_and_job_checks() {
        let mut s = fixture(json!([
            [9, 104000153, 1],
            [10, 100340239, 1],
            [11, 101000017, 1]
        ]));
        let mut st = s.characters[0].state().unwrap();
        st["equipment_craft"] = json!({"9":{"Item":104000153,"Upgrade":11,"Forge":8,"Myth":""}});
        st["ex_equip_slot_stat"] = json!(1);
        s.characters[0].state_json = st.to_string();
        for req in [
            request(10, 100340239, 22, 0),
            request(11, 101000017, 12, 0),
            request(9, 104000153, 14, 0),
        ] {
            assert!(matches!(
                plan(&s, &s.characters[0], req, NOW).unwrap(),
                Plan::Reject(_)
            ));
        }
        let p = wear(&mut s, 9, 104000153, 12, 0);
        let r = worn(&p, 14).unwrap();
        assert_eq!((r[10], r[87]), (11, 8));
    }

    #[test]
    #[ignore = "requires I profile and private epic index"]
    fn every_pvf_set_needs_its_distinct_worn_pieces() {
        let book = index().unwrap();
        assert_eq!((book.rows.len(), book.thresholds.len()), (599, 23));
        for (&id, &count) in &book.thresholds {
            let items = book
                .rows
                .iter()
                .filter_map(|(&item, &(part, _, _, group))| {
                    (id == group).then_some([part, item as i32])
                })
                .collect::<Vec<_>>();
            assert_eq!(items.len(), count);
            let mut state = json!({"equipment":items});
            assert_eq!(active_sets(&state, NOW).unwrap(), BTreeSet::from([id]));
            state["equipment"].as_array_mut().unwrap().pop();
            assert!(active_sets(&state, NOW).unwrap().is_empty());
        }
    }
}
