use super::*;
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    store::NativeAccountSnapshot,
    town_entry::EntryPacket,
    tutorial_flags,
};
use serde_json::json;

const YELLOW_POOL: [(u32, u16); 15] = [
    (56048, 900),
    (56047, 300),
    (56461, 900),
    (56043, 900),
    (59022, 600),
    (56463, 600),
    (59024, 300),
    (56046, 300),
    (59021, 900),
    (59020, 600),
    (56458, 600),
    (56041, 300),
    (56040, 300),
    (56465, 300),
    (59027, 300),
];
const BLUE_POOL: [(u32, u16); 15] = [
    (56156, 900),
    (56045, 600),
    (56044, 900),
    (63471, 900),
    (63467, 600),
    (56462, 600),
    (59023, 300),
    (56042, 600),
    (56155, 900),
    (56727, 600),
    (56460, 300),
    (56459, 300),
    (56464, 300),
    (56729, 600),
    (59026, 300),
];

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

fn bracket(d: u32, rng: &mut impl LootRandom) -> Result<Vec<u8>, StoreError> {
    let mut b = d.to_le_bytes().to_vec();
    b.extend([2, 1]);
    let mut pool = match d {
        YELLOW => YELLOW_POOL,
        BLUE => BLUE_POOL,
        _ => return Err(INVALID),
    }
    .to_vec();
    pool.push((0, 0));
    for i in (1..pool.len()).rev() {
        let j = rng.draw(DrawKind::NextMax, 0, (i + 1) as i64)? as usize;
        pool.swap(i, j);
    }
    let mut fights = Vec::new();
    for round in 0..4u8 {
        b.extend([round, pool.len() as u8]);
        for (seat, (id, w)) in pool.iter().enumerate() {
            b.push(seat as u8);
            b.extend(id.to_le_bytes());
            b.extend(w.to_le_bytes());
        }
        let mut winners = Vec::new();
        for pair in pool.chunks_exact(2) {
            let (l, r) = (pair[0], pair[1]);
            if l.0 == 0 || r.0 == 0 {
                fights.push(round);
                fights.extend((401 + u16::from(round)).to_le_bytes());
                fights.extend((l.0 + r.0).to_le_bytes());
                fights.extend([75, 0]);
                winners.push((0, 0));
            } else {
                let choice = rng.draw(DrawKind::NextMax, 0, i64::from(l.1 + r.1))?;
                winners.push(if choice < i64::from(l.1) { l } else { r });
            }
        }
        pool = winners;
    }
    b.extend(fights);
    Ok(b)
}

fn material(d: u32) -> Result<i64, StoreError> {
    match d {
        YELLOW => Ok(3329),
        BLUE => Ok(3323),
        _ => Err(INVALID),
    }
}

fn prize(row: &CharacterRecord, d: u32, now: i64) -> Result<Option<CharacterRecord>, StoreError> {
    let item = material(d)?;
    let state = row.state()?;
    let mut bag = tutorial_flags::inventory(&state, now);
    let mut slots = 121..=152 + tutorial_flags::expansion(&state);
    if let Some(entry) = bag.iter_mut().find(|(s, i, c)| {
        *i == item
            && *c > 0
            && *c < i64::from(i32::MAX)
            && slots.contains(s)
            && !tutorial_flags::locked(&state, *s)
    }) {
        entry.2 += 1;
    } else if let Some(slot) =
        slots.find(|s| !tutorial_flags::locked(&state, *s) && !bag.iter().any(|r| r.0 == *s))
    {
        bag.push((slot, item, 1));
    } else {
        return Ok(None);
    }
    tutorial_flags::write_received_untimed(row, state, &bag, now, |id| {
        crate::repair_catalog::max_durability(id as u32).ok()
    })
}

pub(crate) fn start(
    r: &mut RoomRuntime,
    row: &CharacterRecord,
    now: i64,
    packets: &mut Vec<EntryPacket>,
) -> Result<bool, StoreError> {
    if prize(row, r.dungeon_id, now)?.is_none() {
        return Ok(false);
    }
    let mut random = TrustedLootRandom;
    let seed = random.draw(DrawKind::NextMax, 0, i64::from(i32::MAX))? as u32;
    let mut map = vec![0, 0];
    map.extend(seed.to_le_bytes());
    map.extend([0, 1]);
    map.extend(r.map_id.to_le_bytes());
    map.extend([0; 3]);
    packets.push(packet(0, 372, bracket(r.dungeon_id, &mut random)?));
    packets.push(packet(0, 373, map));
    r.pending_room = Some([0, 0, r.map_id]);
    r.tournament_choices = None;
    Ok(true)
}

fn cards(r: &mut RoomRuntime, op: u16, b: &[u8]) -> Vec<u8> {
    if r.settlement_published && r.kills == 4 {
        if op == 449 && b.is_empty() {
            r.tournament_choices.get_or_insert([255; 2]);
            return vec![1, 0, 0, 0, 0, 0, 0, 0, 0];
        }
        if op == 450
            && let &[row @ 0..=1, index @ 0..=1] = b
            && let Some(c) = r.tournament_choices.as_mut()
        {
            let at = &mut c[usize::from(row)];
            if *at == 255 {
                *at = index;
            }
            let owner = |row: usize, i| if c[row] == i { 0 } else { 255 };
            return vec![1, 2, owner(0, 0), owner(0, 1), 2, owner(1, 0), owner(1, 1)];
        }
    }
    let mut fail = vec![0, 7, 0];
    if op == 449 {
        fail.extend([0; 8]);
    }
    fail
}

impl Campaign {
    pub(crate) fn tournament_command(
        &self,
        r: &mut RoomRuntime,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        op: u16,
        b: &[u8],
        now: i64,
    ) -> Result<(CharacterRecord, Vec<EntryPacket>), StoreError> {
        let q = r.siroco_chain_quest;
        let ignore = || Ok((row.clone(), vec![]));
        if !r.campaign86
            || r.phase != "Dungeon"
            || r.pending_room.is_some()
            || r.player_dead
            || snapshot.account.id != row.account_id
            || !self.in_tournament(q, r.dungeon_id)
            || self.second.arenas[&q].first != r.map_id
            || !r.accepted_quests.contains(&q)
        {
            return ignore();
        }
        if matches!(op, 449 | 450) {
            return Ok((row.clone(), vec![packet(1, op, cards(r, op, b))]));
        }
        if op != 39
            || r.settlement_started
            || !(0..4).contains(&r.kills)
            || b.len() < 4
            || crate::ordinary3_object::is_object_report(b)
            || !self.current_second_step(row, q)?
            || row.state()?["wisdom_map_ready"][q.to_string()] == true
        {
            return ignore();
        }
        let uid = u32::from_le_bytes(b[..4].try_into().map_err(|_| INVALID)?);
        if uid != 401 + r.kills as u32 {
            return ignore();
        }
        let mut packets = vec![packet(
            0,
            38,
            crate::ordinary3_combat::encode_ground_death(uid as u16, &[], |_| None)?,
        )];
        if uid != 404 {
            r.kills += 1;
            return Ok((row.clone(), packets));
        }
        let Some(mut next) = prize(row, r.dungeon_id, now)? else {
            crate::ordinary3_entry::feedback(&mut packets, "请整理材料栏后重试。")?;
            packets.remove(0);
            return Ok((row.clone(), packets));
        };
        let mut state = next.state()?;
        if !state["wisdom_map_ready"].is_null() && !state["wisdom_map_ready"].is_object() {
            return Err(INVALID);
        }
        state["wisdom_map_ready"][q.to_string()] = json!(true);
        next.state_json = crate::source_state_json::state(&state)?;
        packets.extend(crate::quest_complete::quest_item_changes(row, &next, now)?);
        let view = crate::inventory::runtime_row(snapshot, &next, now)?;
        packets.push(packet(
            0,
            561,
            NativeQuestProgressView::new(
                &view,
                NativeQuestCatalog::pinned()?,
                NativeQuestProgressCatalog::pinned()?,
                now,
            )?
            .active561()?,
        ));
        let mut result = vec![4, 0, 0, 0, 0, 0, 0, 2];
        for _ in 0..2 {
            result.extend((material(r.dungeon_id)? as u32).to_le_bytes());
            result.extend(1u32.to_le_bytes());
            result.extend([0; 2]);
        }
        packets.push(packet(0, 374, result));
        packets.push(packet(0, 261, vec![1]));
        r.kills = 4;
        r.settlement_started = true;
        r.settlement_published = true;
        r.cards.free_card_claimed = true;
        Ok((next, packets))
    }
}
