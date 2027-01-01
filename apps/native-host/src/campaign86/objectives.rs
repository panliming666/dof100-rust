use super::*;
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    room_loading::RoomRuntime,
    tutorial_flags,
};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Collection {
    requirements: Vec<i64>,
    dungeons: Vec<i64>,
    rules: Vec<[i64; 8]>,
}

impl Campaign {
    pub(crate) fn cinematic_clear(&self, r: &RoomRuntime) -> bool {
        self.cleared(r, r.map_id)
            && self
                .current(r)
                .is_some_and(|l| matches!(l.quest, 3272 | 3599 | 3858))
    }

    pub(crate) fn has_report(&self, id: u32) -> bool {
        self.nodes
            .get(&id)
            .is_some_and(|n| matches!(n.kind.as_str(), "[look cinematic]" | "[question]"))
            || self.destinations.iter().any(|p| p[0] == id as i32)
    }
    pub(crate) fn report_here(&self, id: u32, r: &RoomRuntime, b: &[u8]) -> bool {
        if b.len() != 6 || b[4] != 0 {
            return false;
        }
        if matches!(id, 3868 | 3869) {
            return r.phase == "Town"
                && r.town == 22
                && r.area == 3
                && b[5] <= if id == 3868 { 2 } else { 1 };
        }
        if b[5] != 0 {
            return false;
        }
        if r.phase == "Town" {
            return match id {
                3158 => r.town == 39 && r.area == 0,
                3187 => r.town == 39 && r.area == 1,
                _ => self.destinations.iter().any(|&[q, t, a, x, y, w, h]| {
                    id as i32 == q
                        && r.town as i32 == t
                        && r.area as i32 == a
                        && r.x.abs_diff(x) <= w as u32 + 40
                        && r.y.abs_diff(y) <= h as u32 + 40
                }),
            };
        }
        if r.phase != "Dungeon" || r.player_dead || self.current(r).is_none() {
            return false;
        }
        match (id, r.siroco_chain_quest, r.map_id) {
            (3272, 3272, 70147) | (3599, 3599, 76114) | (3817, 3494, 91597) => true,
            (3858, 3858, 70487) => self.cleared(r, 70484),
            _ => false,
        }
    }
    pub(super) fn terminal(&self, l: &Ordinary3Layout, r: &RoomRuntime, state: &Value) -> bool {
        // Evidence is this visit's room/object, never a ready bit left by a previous entry.
        let destroyed = |map, code| {
            r.destroyed_quest_objects
                .get(&map)
                .is_some_and(|m| m.contains_key(&code))
        };
        match l.quest {
            3205 => r.map_id == 53493 && destroyed(53493, 80458),
            3210 => r.map_id == 53508 && destroyed(53508, 80456),
            3446 => r.map_id == 53627 && destroyed(53627, 80454),
            3214 => r.map_id == 53536 && destroyed(53536, 80459),
            3260 => r.map_id == 70107 && destroyed(70107, 69291),
            3265 => {
                r.map_id == 70174
                    && r.killed_by_map
                        .get(&70174)
                        .is_some_and(|s| s.contains(&417))
            }
            3447 => r.map_id == 70185 && destroyed(70185, 69292),
            3449 => r.map_id == 70350 && destroyed(70350, 69292) && self.cleared(r, 70192),
            3272 | 3599 | 3858 => {
                state["wisdom_map_ready"][l.quest.to_string()] == true
                    && r.map_id == if l.quest == 3858 { 70487 } else { l.boss }
            }
            _ => {
                if l.target == 0 {
                    l.boss == r.map_id
                } else {
                    l.target == r.map_id
                }
            }
        }
    }

    pub(super) fn collect(
        &self,
        r: &RoomRuntime,
        row: &CharacterRecord,
        code: u32,
        kind: i64,
        now: i64,
    ) -> Result<CharacterRecord, StoreError> {
        let state = row.state()?;
        let mut bag = tutorial_flags::inventory(&state, now);
        let mut changed = false;
        let cat = NativeQuestCatalog::pinned()?;
        let done = quests::ids(&state, "completed_quests")?
            .into_iter()
            .collect();
        let active = quests::accepted_ids(&state)?
            .into_iter()
            .collect::<BTreeSet<_>>();
        for &id in &active {
            let Some(def) = self.collections.get(&id) else {
                continue;
            };
            if !(id == r.siroco_chain_quest || cat.parent_id(id) == Some(r.siroco_chain_quest))
                || !cat.finish_step_allowed(id, &active, &done)
                || done.contains(&id)
                || !cat.acceptance_character_eligible(row, id)?
            {
                continue;
            }
            let hit = |d: i64, diff: i64| {
                (d == -1 || d == i64::from(r.dungeon_id)) && diff <= i64::from(r.dungeon_difficulty)
            };
            if !def.dungeons.is_empty() && !def.dungeons.chunks_exact(2).any(|p| hit(p[0], p[1])) {
                continue;
            }
            for &[target, k, d, diff, item, tries, chance, max] in &def.rules {
                if target != i64::from(code) || k != kind || !hit(d, diff) {
                    continue;
                }
                let required = def
                    .requirements
                    .chunks_exact(2)
                    .filter(|a| a[0] == item)
                    .map(|p| p[1])
                    .sum::<i64>();
                let limit = if max < 0 { required } else { required.min(max) };
                let held = bag.iter().filter(|a| a.1 == item).map(|a| a.2).sum::<i64>();
                if held >= limit {
                    continue;
                }
                let mut count = 0;
                for _ in 0..tries {
                    if chance >= 100 || TrustedLootRandom.draw(DrawKind::NextMax, 0, 100)? < chance
                    {
                        count += 1
                    }
                }
                let count = count.min(limit - held);
                if count == 0 {
                    continue;
                }
                let slots = 177..=208 + tutorial_flags::expansion(&state);
                if let Some(old) = bag.iter_mut().find(|v| {
                    slots.contains(&v.0) && v.1 == item && !tutorial_flags::locked(&state, v.0)
                }) {
                    old.2 += count;
                } else if let Some(slot) = slots
                    .into_iter()
                    .find(|s| !tutorial_flags::locked(&state, *s) && !bag.iter().any(|v| v.0 == *s))
                {
                    bag.push((slot, item, count));
                } else {
                    continue;
                }
                changed = true;
            }
        }
        if !changed {
            return Ok(row.clone());
        }
        tutorial_flags::write_received_untimed(row, state, &bag, now, |_| Some(0))?.ok_or(INVALID)
    }
    pub(super) fn object(
        &self,
        r: &mut RoomRuntime,
        row: &CharacterRecord,
        code: u32,
        now: i64,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        if r.phase != "Dungeon" || r.player_dead || r.settlement_started {
            return Ok(None);
        }
        let l = self.current(r).ok_or(INVALID)?;
        let cat = NativeQuestCatalog::pinned()?;
        let mut state = row.state()?;
        let active = quests::accepted_ids(&state)?
            .into_iter()
            .collect::<BTreeSet<_>>();
        let done = quests::ids(&state, "completed_quests")?
            .into_iter()
            .collect::<BTreeSet<_>>();
        let scene = matches!(
            (l.quest, r.map_id, code),
            (3214, 53536, 80459)
                | (3260, 70107, 69291)
                | (3272, 70147, 69292)
                | (3447, 70185, 69292)
                | (3449, 70350, 69292)
                | (3858, 70487, 69292)
        );
        let (q, max) = if scene {
            (l.quest, 1)
        } else if let Some(&[_, _, _, q, max]) = self.objects.iter().find(|&&[d, m, c, q, _]| {
            d == l.dungeon
                && m == r.map_id
                && code == c
                && (q == l.quest || cat.parent_id(q) == Some(l.quest))
                && active.contains(&q)
        }) {
            (q, max)
        } else {
            return Ok(None);
        };
        if done.contains(&q) || !cat.finish_step_allowed(q, &active, &done) {
            return Ok(None);
        }
        let used = r
            .destroyed_quest_objects
            .entry(r.map_id)
            .or_default()
            .entry(code)
            .or_default();
        if *used >= max as i32 {
            return Ok(None);
        }
        *used += 1;
        let hunts = &self.nodes[&q].hunt;
        for (i, t) in hunts.iter().enumerate() {
            if t.kind != 3 || t.monster != code as i32 || t.dungeon != l.dungeon as i32 {
                continue;
            }
            if !state["epic_hunt_counts"].is_null() && !state["epic_hunt_counts"].is_object() {
                return Err(INVALID);
            }
            let counts = &mut state["epic_hunt_counts"][q.to_string()];
            if counts.is_null() {
                *counts = json!(vec![0u32; hunts.len()])
            }
            let at = counts.get_mut(i).ok_or(INVALID)?;
            let n = at.as_u64().ok_or(INVALID)?;
            if n < u64::from(t.count) {
                *at = json!(n + 1)
            }
        }
        let mut next = row.clone();
        next.state_json = crate::source_state_json::state(&state)?;
        self.collect(r, &next, code, 3, now).map(Some)
    }
}
