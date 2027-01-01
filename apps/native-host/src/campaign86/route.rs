use super::*;
use crate::room_loading::RoomRuntime;
use serde_json::json;

impl Campaign {
    pub(crate) fn current(&self, r: &RoomRuntime) -> Option<&Ordinary3Layout> {
        if !r.campaign86 || !matches!(r.phase.as_str(), "DungeonSelect" | "Dungeon") {
            return None;
        }
        let l = self.layout(r.siroco_chain_quest)?;
        (l.dungeon == r.dungeon_id && l.rooms.get(usize::try_from(r.room).ok()?)?.id == r.map_id)
            .then_some(l)
    }
    fn mask(&self, l: &Ordinary3Layout, c: &Ordinary3Cell) -> Option<u8> {
        self.grids
            .get(&l.quest)?
            .get(c.y as usize)?
            .as_bytes()
            .get(c.x as usize * 2 + usize::from(c.layer))?
            .checked_sub(b'A')
    }
    pub(super) fn cleared(&self, r: &RoomRuntime, id: u32) -> bool {
        let actors = &self.rooms[&id].enemies;
        actors.is_empty()
            || r.killed_by_map
                .get(&id)
                .is_some_and(|kills| actors.is_subset(kills))
    }
    fn full(&self, l: &Ordinary3Layout) -> bool {
        let n = &self.nodes[&l.quest];
        l.quest == 3553 || n.kind == "[condition under clear]" && n.sub == 11
    }
    pub(super) fn survivors(&self, l: &Ordinary3Layout, r: &RoomRuntime) -> bool {
        l.quest != 3851
            || !r.killed_by_map.get(&70451).is_some_and(|dead| {
                self.rooms[&70451]
                    .monsters
                    .iter()
                    .any(|m| m[1] == 56501 && m[3] == 5 && dead.contains(&m[0]))
            })
    }
    pub(super) fn destination(
        &self,
        l: &Ordinary3Layout,
        here: &Ordinary3Cell,
        x: u8,
        y: u8,
        layer: bool,
    ) -> Option<(usize, u8)> {
        let mut at = l
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, c)| c.x == x && c.y == y);
        if (here.x, here.y) == (x, y) {
            let mut overlays = at.clone().filter(|(_, c)| c.layer);
            if layer {
                if here.layer {
                    overlays.find(|(_, c)| c.id == here.id)?;
                }
                if let Some((i, _)) = overlays.next() {
                    return Some((i, 1));
                }
            }
            return here
                .layer
                .then(|| at.find(|(_, c)| !c.layer).map(|(i, _)| (i, 2)))?;
        }
        if layer {
            return None;
        }
        let (i, next) = at.find(|(_, c)| !c.layer)?;
        let (out, back) = match (
            i16::from(x) - i16::from(here.x),
            i16::from(y) - i16::from(here.y),
        ) {
            (1, 0) => (1, 4),
            (0, -1) => (2, 8),
            (-1, 0) => (4, 1),
            (0, 1) => (8, 2),
            _ => return None,
        };
        (self.mask(l, here)? & out != 0 && self.mask(l, next)? & back != 0).then_some((i, 0))
    }
    pub(crate) fn advance(&self, r: &mut RoomRuntime, b: &[u8]) -> Option<Vec<u8>> {
        if !matches!(b.len(), 64 | 100)
            || b[10] > 1
            || r.phase != "Dungeon"
            || r.player_dead
            || r.settlement_started
            || r.pending_room.is_some()
            // The first room has no enemies. The Toby object (3157) must
            // actually complete before moving on to the boss step (3054).
            || (r.siroco_chain_quest == 3146 && r.map_id == 76131
                && r.accepted_quests.contains(&3157))
            || !self.cleared(r, r.map_id)
        {
            return None;
        }
        let l = self.current(r)?;
        let (i, transition) =
            self.destination(l, &l.rooms[r.room as usize], b[0], b[1], b[10] == 1)?;
        let next = &l.rooms[i];
        if self.full(l)
            && next.id == l.boss
            && l.rooms
                .iter()
                .any(|c| c.id != l.boss && !self.cleared(r, c.id))
        {
            return None;
        }
        r.room = i as i32;
        r.map_id = next.id;
        r.room_kills.clear();
        r.phase = "DungeonSelect".into();
        Some(self.packet(r, next, transition))
    }
    pub(crate) fn info(l: &Ordinary3Layout, difficulty: u8) -> Vec<u8> {
        let c = l
            .rooms
            .iter()
            .find(|c| c.id == l.boss)
            .expect("validated boss");
        let mut b = l.dungeon.to_le_bytes().to_vec();
        b.extend([
            difficulty, 0, 0, l.maze, c.x, c.y, 255, 255, 0, 0, 0, 0, 12, 0, 0, 0,
        ]);
        b.extend(u32::MAX.to_le_bytes());
        b.extend([0; 14]);
        b
    }
    pub(crate) fn packet(&self, r: &mut RoomRuntime, c: &Ordinary3Cell, transition: u8) -> Vec<u8> {
        let mut b = vec![c.x, c.y, transition];
        b.extend(523124044u32.to_le_bytes());
        b.extend([2, 0, 1, 0, 0, 0]);
        let cell = [c.x.into(), c.y.into(), c.id];
        r.pending_room = None;
        if transition != 1 && r.loaded_rooms.contains(&cell) {
            b.extend([0, 0, 255]);
            return b;
        }
        if transition != 1 {
            r.pending_room = Some(cell)
        }
        b.push(1);
        b.extend(c.id.to_le_bytes());
        b.push(0);
        let room = &self.rooms[&c.id];
        for (index, &[actor, code, level, kind, trigger, flag]) in room.monsters.iter().enumerate()
        {
            if r.killed_by_map
                .get(&c.id)
                .is_some_and(|s| s.contains(&actor))
            {
                continue;
            }
            b[18] += 1;
            b.extend([0, 0]);
            b.extend(
                room.indexes
                    .get(&actor)
                    .copied()
                    .unwrap_or(index as u32)
                    .to_le_bytes(),
            );
            b.extend((actor as u16).to_le_bytes());
            b.extend(code.to_le_bytes());
            b.extend([level as u8, kind as u8, 0, trigger as u8, flag as u8]);
            b.extend(room.teams.get(&actor).copied().unwrap_or(0).to_le_bytes());
            b.push(u8::from(
                room.teams.get(&actor) == Some(&0) && !room.enemies.contains(&actor),
            ));
        }
        b.extend([0, 0, 0, 255]);
        b
    }
    pub(crate) fn record(
        &self,
        r: &mut RoomRuntime,
        row: &CharacterRecord,
        actor: Option<u32>,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        let l = self.current(r).ok_or(INVALID)?;
        let mut state = row.state()?;
        let active = quests::accepted_ids(&state)?;
        let done = quests::ids(&state, "completed_quests")?
            .into_iter()
            .collect::<BTreeSet<_>>();
        if r.phase != "Dungeon"
            || r.player_dead
            || r.settlement_started
            || r.pending_room.is_some()
            || !active.contains(&l.quest)
            || done.contains(&l.quest)
        {
            return Ok(None);
        }
        let map = r.map_id;
        let room = &self.rooms[&map];
        if let Some(uid) = actor {
            let Some(&[_, code, _, kind, _, _]) = room.monsters.iter().find(|m| m[0] == uid) else {
                return Ok(None);
            };
            if !(room.enemies.contains(&uid)
                || (l.quest == 3851 && code == 56501 && kind == 5)
                || (l.quest == 3265 && map == 70174 && uid == 417 && code == 109012352))
            {
                return Ok(None);
            }
            if !r.killed_by_map.entry(map).or_default().insert(uid) {
                return Ok(None);
            }
            r.room_kills.insert(uid);
            r.kills += 1;
            let catalog = NativeQuestCatalog::pinned()?;
            for &q in &active {
                if done.contains(&q) || q != l.quest && catalog.parent_id(q) != Some(l.quest) {
                    continue;
                }
                let Some(n) = self.nodes.get(&q) else {
                    continue;
                };
                for (i, t) in n.hunt.iter().enumerate() {
                    if t.kind != if kind == 5 { 2 } else { 1 }
                        || t.dungeon != l.dungeon as i32
                        || t.difficulty > i32::from(r.dungeon_difficulty)
                        || t.area != -1
                        || t.dungeons.is_some()
                        || t.boss_only && kind != 3
                        || !(t.monster == code as i32
                            || t.monster == -5 && room.enemies.contains(&uid))
                    {
                        continue;
                    }
                    if !state["epic_hunt_counts"].is_null()
                        && !state["epic_hunt_counts"].is_object()
                    {
                        return Err(INVALID);
                    }
                    let counts = &mut state["epic_hunt_counts"][q.to_string()];
                    if counts.is_null() {
                        *counts = json!(vec![0u32; n.hunt.len()])
                    }
                    let a = counts.as_array_mut().ok_or(INVALID)?;
                    if a.len() != n.hunt.len() {
                        return Err(INVALID);
                    }
                    let count = a[i].as_u64().ok_or(INVALID)?;
                    if count < u64::from(t.count) {
                        a[i] = json!(count + 1)
                    }
                }
            }
        }
        if self.cleared(r, map)
            && self.survivors(l, r)
            && (!self.full(l) || l.rooms.iter().all(|c| self.cleared(r, c.id)))
        {
            if !state["wisdom_map_ready"].is_null() && !state["wisdom_map_ready"].is_object() {
                return Err(INVALID);
            }
            if (map == l.target && !matches!(l.quest, 3214 | 3265 | 3447 | 3449))
                || (matches!(l.quest, 3214 | 3265 | 3447 | 3449) && self.terminal(l, r, &state))
            {
                state["wisdom_map_ready"][l.quest.to_string()] = json!(true)
            }
            for s in self.steps.iter().filter(|s| {
                s.parent == l.quest
                    && s.map_id == map
                    && active.contains(&s.sub_quest)
                    && !done.contains(&s.sub_quest)
            }) {
                state["wisdom_map_ready"][s.sub_quest.to_string()] = json!(true)
            }
            if self.terminal(l, r, &state) {
                r.settlement_started = true;
                r.op31_sent = true
            }
        }
        let mut next = row.clone();
        if state != row.state()? {
            next.state_json = crate::source_state_json::state(&state)?;
        }
        Ok(Some(next))
    }
}
