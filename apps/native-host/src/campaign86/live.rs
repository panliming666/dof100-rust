use super::*;
use crate::ordinary3_settlement::{ClearAward, ClearBoosts};
use crate::{room_loading::RoomRuntime, store::NativeAccountSnapshot, town_entry::EntryPacket};

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

pub(crate) fn requested(
    row: &CharacterRecord,
    r: &RoomRuntime,
    dungeon: u32,
) -> Result<bool, StoreError> {
    let Some(book) = configured()? else {
        return Ok(false);
    };
    if r.phase != "Town" || row.level > 86 {
        return Ok(false);
    }
    let active = quests::accepted_ids(&row.state()?)?;
    Ok(book.directory.entries.iter().any(|e| {
        e.dungeon == dungeon
            && e.layouts
                .iter()
                .any(|l| l.quest >= 3151 && active.contains(&l.quest))
    }))
}
pub(crate) fn boss(r: &RoomRuntime) -> Result<bool, StoreError> {
    if !r.campaign86 {
        return crate::ordinary_catalog::base_boss(r.dungeon_id, r.map_id);
    }
    let book = configured()?.ok_or(INVALID)?;
    Ok(book.current(r).is_some_and(|l| {
        (l.boss == r.map_id
            || l.target == r.map_id
            || matches!((l.quest, r.map_id), (3858, 70487) | (3449, 70350)))
            && r.op31_sent
            && r.settlement_started
            && book.cleared(r, r.map_id)
            && book.survivors(l, r)
    }))
}
pub(crate) fn award(
    r: &RoomRuntime,
    row: &CharacterRecord,
    boosts: ClearBoosts,
) -> Result<ClearAward, StoreError> {
    let book = configured()?.ok_or(INVALID)?;
    let basis = *book
        .directory
        .entries
        .iter()
        .find(|e| e.dungeon == r.dungeon_id)
        .and_then(|e| e.clear_experience.get(usize::from(r.dungeon_difficulty)))
        .ok_or(INVALID)?;
    let bonus = 100 + u64::from(boosts.reward_grade) * 20 + u64::from(boosts.black_diamond) * 5;
    let exp = u64::from(basis) * bonus / 100 * if boosts.fruit { 3 } else { 1 };
    Ok(ClearAward {
        basis,
        experience: capped_exp(row, exp.min(u64::from(u32::MAX)) as u32)?,
        used_assault: false,
        used_joann: false,
    })
}
impl Campaign {
    pub(crate) fn objective(
        &self,
        r: &mut RoomRuntime,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        actor: Option<u32>,
        now: i64,
        packets: &mut Vec<EntryPacket>,
    ) -> Result<CharacterRecord, StoreError> {
        let started = r.settlement_started;
        let Some(mut updated) = self.record(r, row, actor)? else {
            return Ok(row.clone());
        };
        if let Some(uid) = actor {
            if let Some(m) = self.rooms[&r.map_id].monsters.iter().find(|m| m[0] == uid) {
                updated = self.collect(r, &updated, m[1], if m[3] == 5 { 2 } else { 1 }, now)?;
            }
            let mut body = (uid as u16).to_le_bytes().to_vec();
            body.extend([0, 0, 0, 0, 255, 0, 0]);
            packets.push(packet(0, 38, body));
        }
        if let Some(advanced) = crate::quest_complete::advance_story_step(
            snapshot,
            &updated,
            r.siroco_chain_quest,
            now,
        )? {
            updated = advanced;
            r.accepted_quests = quests::accepted_ids(&updated.state()?)?;
            packets.push(EntryPacket {
                class: 0,
                opcode: 342,
                body: NativeQuestCatalog::pinned()?.completed342_body(&updated)?,
                compressed: true,
            });
        }
        if &updated != row {
            if crate::tutorial_flags::inventory(&row.state()?, now)
                != crate::tutorial_flags::inventory(&updated.state()?, now)
            {
                packets.push(packet(
                    0,
                    13,
                    crate::inventory::main_bag_body(snapshot, &updated, now)?,
                ))
            }
            let projected = crate::inventory::runtime_row(snapshot, &updated, now)?;
            let active = crate::quest_progress::NativeQuestProgressView::new(
                &projected,
                NativeQuestCatalog::pinned()?,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                now,
            )?
            .active561()?;
            packets.push(packet(0, 561, active));
        }
        if !started && r.settlement_started {
            packets.push(packet(0, 31, vec![0]))
        }
        Ok(updated)
    }
    pub(crate) fn command(
        &self,
        r: &mut RoomRuntime,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        op: u16,
        b: &[u8],
        now: i64,
    ) -> Result<(CharacterRecord, Vec<EntryPacket>), StoreError> {
        let mut packets = vec![];
        let mut next = row.clone();
        if self
            .current(r)
            .is_some_and(|l| r.accepted_quests.contains(&l.quest))
            && quests::accepted_ids(&row.state()?)?.contains(&r.siroco_chain_quest)
        {
            if op == 45 {
                if let Some(body) = self.advance(r, b) {
                    packets.push(packet(1, 45, vec![1]));
                    packets.push(packet(0, 29, body))
                }
            } else if op == 39 && b.len() >= 4 {
                let uid = u32::from_le_bytes(b[..4].try_into().map_err(|_| INVALID)?);
                if b.len() >= 70 && b[4..6] == [255; 2] && b[6..36] == [0; 30] && b[37] == 1 {
                    if let Some(object_row) = self.object(r, row, uid, now)? {
                        next = self.objective(r, snapshot, &object_row, None, now, &mut packets)?;
                        if crate::tutorial_flags::inventory(&row.state()?, now)
                            != crate::tutorial_flags::inventory(&next.state()?, now)
                        {
                            packets.push(packet(
                                0,
                                13,
                                crate::inventory::main_bag_body(snapshot, &next, now)?,
                            ))
                        }
                        if !packets.iter().any(|p| p.opcode == 561) {
                            let projected = crate::inventory::runtime_row(snapshot, &next, now)?;
                            let active = crate::quest_progress::NativeQuestProgressView::new(
                                &projected,
                                NativeQuestCatalog::pinned()?,
                                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                                now,
                            )?
                            .active561()?;
                            packets.push(packet(0, 561, active));
                        }
                    }
                } else {
                    next = self.objective(r, snapshot, row, Some(uid), now, &mut packets)?;
                }
            }
        }
        if packets.is_empty() {
            packets.push(packet(1, op, vec![0, 20, 0]))
        }
        Ok((next, packets))
    }
}
