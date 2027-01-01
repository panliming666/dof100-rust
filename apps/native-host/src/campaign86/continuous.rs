//! Each objective uses encounter / movement fixtures. The character, quest
//! state and reward balances carry forward, never synthesizing completions.
use super::*;
use crate::store::NativeAccountSnapshot;
const NOW: i64 = 1798300000;
fn done(row: &CharacterRecord, id: u32) -> bool {
    quests::ids(&row.state().unwrap(), "completed_quests")
        .unwrap()
        .contains(&id)
}
fn remaining(s: &NativeAccountSnapshot, row: &CharacterRecord, id: u32) -> u32 {
    let r = crate::inventory::runtime_row(s, row, NOW).unwrap();
    crate::quest_progress::NativeQuestProgressView::new(
        &r,
        NativeQuestCatalog::pinned().unwrap(),
        crate::quest_progress::NativeQuestProgressCatalog::pinned().unwrap(),
        NOW,
    )
    .unwrap()
    .remaining(id)
    .unwrap()
}
#[derive(Default)]
struct Loot {
    seed: u64,
    kills: usize,
    pickups: usize,
}
impl crate::ordinary3_combat::LootRandom for Loot {
    fn draw(
        &mut self,
        _: crate::ordinary3_combat::DrawKind,
        min: i64,
        max: i64,
    ) -> Result<i64, StoreError> {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        Ok(min + ((u128::from(self.seed) * (max - min) as u128) >> 64) as i64)
    }
}
impl Loot {
    fn kill(
        &mut self,
        s: &mut NativeAccountSnapshot,
        row: &mut CharacterRecord,
        room: &mut RoomRuntime,
        uid: u32,
    ) {
        let book = configured().unwrap().unwrap();
        self.kills += 1;
        if room.dungeon_entered_at_ticks == 0 {
            room.dungeon_entered_at_ticks = NOW * 10000000 + self.kills as i64;
        }
        let first = 202000 + room.ground_drops.len() as u32;
        book.world_loot(room, uid, self).unwrap();
        let keys = room
            .ground_drops
            .range(first..)
            .filter_map(|(&key, d)| {
                ((self.kills < 9000 && matches!(d.item, 3027 | 3020))
                    || Campaign::story_gear(d.item).is_some())
                .then_some(key)
            })
            .collect::<Vec<_>>();
        for key in keys {
            s.characters[0] = row.clone();
            let p = book
                .pickup_story(s, row, room, &key.to_le_bytes(), NOW, &json!([]))
                .unwrap();
            assert!(
                p.candidate.is_some(),
                "pickup {} in {} at {}",
                room.ground_drops[&key].item,
                room.map_id,
                room.siroco_chain_quest
            );
            *room = p.runtime;
            *row = p.character;
            s.characters[0] = row.clone();
            self.pickups += 1;
        }
    }
    fn provision(&mut self, s: &mut NativeAccountSnapshot, row: &mut CharacterRecord, id: u32) {
        let bag = crate::tutorial_flags::inventory(&row.state().unwrap(), NOW);
        if bag.iter().filter(|r| (9..=40).contains(&r.0)).count() >= 14
            || matches!(id, 3209 | 3270 | 3346 | 3622 | 3729)
        {
            crate::ordinary_starter_disassembly::recycle_loot(s, row, NOW, self);
        }
        if matches!(id, 3346 | 3622 | 3617 | 3729) {
            eprintln!(
                "provision {id} kills={} pool={} materials={:?}",
                self.kills,
                s.globals["AccountFixedMaterials"][&row.account_id]["Counts"],
                crate::tutorial_flags::inventory(&row.state().unwrap(), NOW)
                    .iter()
                    .filter(|b| matches!(b.1, 3166 | 3020 | 3027))
                    .collect::<Vec<_>>()
            );
        }
        if id == 3617 {
            *row = crate::roger_ordinary::quest_material(row, NOW);
            s.characters[0] = row.clone();
        }
        let needs: &[u32] = match id {
            3346 => &[30],
            3729 => &[200, 200, 200, 200],
            _ => &[],
        };
        for (idx, &amount) in needs.iter().enumerate() {
            let pool = &s.globals["AccountFixedMaterials"][&row.account_id]["Counts"];
            let deficit = amount.saturating_sub(pool[idx].as_u64().unwrap() as u32);
            assert!(
                pool[4].as_u64().unwrap() >= u64::from(deficit) * 5,
                "exchange {id} pool {pool}"
            );
            if deficit > 0 {
                crate::seria_gold_shop::quest_exchange(s, row, 3033 + idx as u32, deficit);
            }
        }
    }
}
fn objectives(
    s: &mut NativeAccountSnapshot,
    mut row: CharacterRecord,
    parent: u32,
    id: u32,
    loot: &mut Option<Loot>,
) -> CharacterRecord {
    let book = configured().unwrap().unwrap();
    let n = &book.nodes[&id];
    let active = quests::accepted_ids(&row.state().unwrap()).unwrap();
    assert!(
        active.contains(&id),
        "inactive {id} after {parent} active={active:?}"
    );
    let body = [33, 0, id as u8, (id >> 8) as u8, 0, 0];
    let mut town = RoomRuntime {
        phase: "Town".into(),
        accepted_quests: active.clone(),
        ..Default::default()
    };
    let mut dungeon = None;
    if !awakening_cost(id)
        && n.kind != "[quest clear]"
        && let Some(l) = book.layout(id).or_else(|| book.layout(parent))
    {
        // Re-run the Energy Center layout while its quest remains active.
        // Only use the regular monster rolls and C43 receipts. Like the other
        // encounter fixtures this does not simulate a calendar or fatigue.
        if id == 3708
            && let Some(source) = loot
        {
            for run in 0..1000 {
                let pool = &s.globals["AccountFixedMaterials"][&row.account_id]["Counts"];
                let cost = (0..4)
                    .map(|i: usize| 200_u64.saturating_sub(pool[i].as_u64().unwrap()) * 5)
                    .sum::<u64>();
                if pool[4].as_u64().unwrap() >= cost {
                    eprintln!("supplemental runs {run}");
                    break;
                }
                let mut farm = runtime(l);
                farm.accepted_quests = active.clone();
                for (index, cell) in l.rooms.iter().enumerate() {
                    farm.map_id = cell.id;
                    farm.room = index as i32;
                    for &uid in &book.rooms[&cell.id].enemies {
                        let Some(updated) = book.record(&mut farm, &row, Some(uid)).unwrap() else {
                            continue;
                        };
                        row = updated;
                        source.kill(s, &mut row, &mut farm, uid);
                    }
                }
                source.provision(s, &mut row, id);
            }
        }
        for _ in 0..30 {
            let mut room = runtime(l);
            room.accepted_quests = active.clone();
            // Layout order is not movement order. Full clear maps require
            // all side rooms before entering the boss. Gather side drops too.
            let mut cells = l.rooms.iter().enumerate().collect::<Vec<_>>();
            if n.kind == "[condition under clear]" && n.sub == 11
                || l.quest == 3553
                || matches!(
                    n.kind.as_str(),
                    "[seeking]" | "[hunt enemy]" | "[hunt monster]"
                )
            {
                cells.sort_by_key(|(_, cell)| cell.id == l.boss);
            }
            for (idx, cell) in cells {
                room.map_id = cell.id;
                room.room = idx as i32;
                for code in book
                    .objects
                    .iter()
                    .filter(|o| o[1] == cell.id && o[3] == id)
                    .flat_map(|o| std::iter::repeat_n(o[2], o[4] as usize))
                    .chain([80459, 69291, 69292])
                {
                    if let Some(updated) = book.object(&mut room, &row, code, NOW).unwrap() {
                        row = updated;
                    }
                }
                for uid in book.rooms[&cell.id]
                    .enemies
                    .iter()
                    .copied()
                    .chain((id == 3265 && cell.id == 70174).then_some(417))
                {
                    let Some(r) = book.record(&mut room, &row, Some(uid)).unwrap() else {
                        continue;
                    };
                    row = r;
                    if let Some(loot) = loot {
                        loot.kill(s, &mut row, &mut room, uid);
                    }
                    if let Some(m) = book.rooms[&cell.id].monsters.iter().find(|m| m[0] == uid) {
                        row = book
                            .collect(&room, &row, m[1], if m[3] == 5 { 2 } else { 1 }, NOW)
                            .unwrap();
                    }
                }
                if book.rooms[&cell.id].enemies.is_empty()
                    && let Some(r) = book.record(&mut room, &row, None).unwrap()
                {
                    row = r;
                }
                if room.settlement_started {
                    break;
                }
            }
            dungeon = Some(room);
            if remaining(s, &row, id) == 0
                || !matches!(
                    n.kind.as_str(),
                    "[seeking]" | "[hunt enemy]" | "[hunt monster]"
                )
            {
                break;
            }
        }
    }
    s.characters[0] = row.clone();
    if matches!(n.kind.as_str(), "[meet npc]" | "[seek n meet npc]") {
        let sites = if id == 3287 {
            &[(43, 0)][..]
        } else {
            crate::quest_arrival::npc_locations(id).unwrap_or(&[])
        };
        let mut locations = vec![];
        for &(t, a) in sites {
            town.town = t;
            town.area = a;
            locations.push(town.clone());
        }
        if let Some(r) = dungeon.as_mut() {
            for (idx, c) in book
                .layout(r.siroco_chain_quest)
                .unwrap()
                .rooms
                .iter()
                .enumerate()
            {
                r.map_id = c.id;
                r.room = idx as i32;
                locations.push(r.clone());
            }
        }
        row = locations
            .iter()
            .find_map(|r| crate::quest_arrival::plan_story_arrival(s, &row, r, &body, NOW).unwrap())
            .unwrap_or_else(|| {
                panic!(
                    "npc {id} sites {sites:?} remaining {}",
                    remaining(s, &row, id)
                )
            });
    } else if book.has_report(id) || book.rectangle(id).is_some() {
        if let Some(&[_, t, a, x, y, _, _]) = book.destinations.iter().find(|p| p[0] == id as i32) {
            town.town = t as u32;
            town.area = a as u32;
            town.x = x;
            town.y = y;
        }
        match id {
            3158 | 3187 => {
                town.town = 39;
                town.area = u32::from(id == 3187);
            }
            3868 | 3869 => {
                town.town = 22;
                town.area = 3;
            }
            _ => {}
        }
        let r = if matches!(id, 3272 | 3599 | 3817 | 3858) {
            let mut r = dungeon.unwrap();
            r.map_id = match id {
                3272 => 70147,
                3599 => 76114,
                3817 => 91597,
                _ => 70487,
            };
            r.room = book
                .layout(r.siroco_chain_quest)
                .unwrap()
                .rooms
                .iter()
                .position(|c| c.id == r.map_id)
                .unwrap() as i32;
            r
        } else {
            town
        };
        row = crate::quest_arrival::campaign_report(s, &row, r, &body, NOW)
            .unwrap()
            .unwrap_or_else(|| panic!("report {id}"));
    }
    s.characters[0] = row.clone();
    if id != parent && !done(&row, id) {
        row = crate::quest_complete::advance_story_step(s, &row, parent, NOW)
            .unwrap()
            .or_else(|| crate::quest_complete::campaign_handin(s, &row, id).unwrap())
            .unwrap_or_else(|| panic!("child {id} remaining {}", remaining(s, &row, id)));
    }
    row
}
#[test]
#[ignore = "requires private AradForge story86 index"]
fn gunner_full_chain() {
    chain(false, None);
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn blank_account_pays_3209_from_quest_equipment() {
    chain(true, None);
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn gunner_from_drops_and_recipes() {
    chain(true, Some(Loot::default()));
}

fn chain(blank: bool, mut loot: Option<Loot>) {
    let mut row = starter_gunner();
    let mut s = snapshot(&row);
    if !blank {
        // The story does not supply these ordinary tradeable materials.
        // Seed their exact totals only; every quest-specific item must be earned.
        let mut state = row.state().unwrap();
        state["inventory"].as_array_mut().unwrap().extend([
            json!([145, 3166, 10]),
            json!([146, 3150, 50]),
            json!([147, 3020, 30]),
        ]);
        row.state_json = state.to_string();
        s.characters[0] = row.clone();
        s.globals["AccountFixedMaterials"][&row.account_id]["Counts"] = json!([
            230,
            200,
            200,
            200,
            if single_awakening() { 720 } else { 620 },
            0,
            0,
            0,
            0,
            0,
            0,
            0
        ]);
    }
    let catalog = NativeQuestCatalog::pinned().unwrap();
    let path = gunner_path();
    for &id in path.iter().skip(9) {
        eprintln!("C31 {id} lv {}", row.level);
        if let Some(source) = &mut loot {
            s.characters[0] = row.clone();
            source.provision(&mut s, &mut row, id);
        } else if blank
            && (id == 3209
                || crate::tutorial_flags::inventory(&row.state().unwrap(), NOW)
                    .iter()
                    .filter(|v| (9..=40).contains(&v.0))
                    .count()
                    >= 18)
        {
            crate::ordinary_starter_disassembly::recycle_story_fixture(&mut s, &mut row, NOW);
        }
        let state = row.state().unwrap();
        let mut bag = crate::tutorial_flags::inventory(&state, NOW);
        // The fixture periodically empties only un-equipped gear slots.
        if !blank && bag.iter().filter(|b| (9..=40).contains(&b.0)).count() > 24 {
            let mut next = state.clone();
            for b in &bag {
                if (9..=40).contains(&b.0) {
                    assert!(crate::tutorial_flags::clear_position(
                        &mut next, &state, b.0, false, NOW
                    ));
                }
            }
            bag.retain(|b| !(9..=40).contains(&b.0));
            row.state_json = crate::period_inventory::write_remaining_inventory(&next, &bag, NOW)
                .unwrap()
                .to_string();
        }
        row = accept(&row, id).unwrap_or_else(|| panic!("accept {id}"));
        for &step in catalog.all_steps(id).iter().chain([&id]) {
            if done(&row, step) {
                continue;
            }
            s.characters[0] = row.clone();
            row = objectives(&mut s, row, id, step, &mut loot);
            s.characters[0] = row.clone();
            if crate::quest_shared_cube::delta(step).is_some() {
                let globals = crate::quest_shared_cube::updated_globals(&s, &row.account_id, step)
                    .unwrap()
                    .unwrap();
                if step == id {
                    row = crate::quest_complete::campaign_handin(&s, &row, id)
                        .unwrap()
                        .unwrap_or_else(|| panic!("shared {id}"));
                }
                s.globals = globals;
            }
        }
        if !done(&row, id) {
            row = crate::quest_complete::campaign_handin(&s, &row, id)
                .unwrap()
                .unwrap_or_else(|| panic!("handin {id} remaining {}", remaining(&s, &row, id)));
        }
        assert!(done(&row, id));
        if blank && loot.is_none() && id == 3209 {
            return;
        }
    }
    assert!(!blank || loot.is_some());
    assert_eq!(row.level, 86);
    let pool = &s.globals["AccountFixedMaterials"][&row.account_id];
    if let Some(loot) = loot {
        assert!(loot.pickups > 0);
        eprintln!(
            "campaign end kills {} picked {} fixed {}",
            loot.kills, loot.pickups, pool
        );
    } else {
        assert_eq!(pool["Counts"], json!(vec![0; 12]));
        assert_eq!(pool["Revision"], 7 + u64::from(single_awakening()));
    }
    for id in path {
        assert!(done(&row, id));
    }
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn four_colours_require_a_single_funded_transition() {
    use crate::quest_shared_cube::{payment, updated_globals};
    let row = fixture(
        81,
        json!({"job":2,"grow_type":17,"level":81,"tutorial_finished":true,"accepted_quests":[3729,3763],"completed_quests":[3710,3762],"inventory":[],"gold":0}),
    );
    let mut s = snapshot(&row);
    let key = &row.account_id;
    let location = RoomRuntime {
        phase: "Town".into(),
        town: 14,
        area: 0,
        accepted_quests: vec![3729, 3763],
        ..Default::default()
    };
    let body = [33, 0, 3763u32 as u8, (3763u32 >> 8) as u8, 0, 0];
    s.globals["AccountFixedMaterials"][key]["Counts"] =
        json!([200, 201, 200, 199, 1, 0, 0, 0, 0, 0, 0, 0]);
    let waiting = crate::quest_arrival::plan_story_arrival(&s, &row, &location, &body, NOW)
        .unwrap()
        .unwrap();
    assert!(!done(&waiting, 3763));
    assert_eq!(payment(&row, &waiting).unwrap(), None);
    assert_eq!(updated_globals(&s, key, 3763).unwrap(), None);
    s.characters[0] = waiting.clone();
    s.globals["AccountFixedMaterials"][key]["Counts"][3] = json!(200);
    let candidate = crate::quest_arrival::plan_story_arrival(&s, &waiting, &location, &body, NOW)
        .unwrap()
        .unwrap();
    assert!(done(&candidate, 3763));
    assert_eq!(payment(&waiting, &candidate).unwrap(), Some(3763));
    assert_eq!(payment(&candidate, &candidate).unwrap(), None);
    let new = updated_globals(&s, key, 3763).unwrap().unwrap();
    assert_eq!(
        new["AccountFixedMaterials"][key]["Counts"],
        json!([0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0])
    );
    assert_eq!(new["AccountFixedMaterials"][key]["Revision"], 1);
    assert!(crate::tutorial_flags::inventory(&candidate.state().unwrap(), NOW).is_empty());
    let mut stale = s.clone();
    stale.globals["AccountFixedMaterials"][key]["Revision"] = json!(1);
    assert!(matches!(
        crate::quest_shared_cube::physical_selected(&stale, &s, &waiting),
        Err(StoreError::RevisionConflict)
    ));
}
