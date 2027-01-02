//! Native player death and self-revival for source-approved single-player routes.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::NativeTutorialCatalog,
};

pub struct TutorialLifePlan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
}
fn known(runtime: &RoomRuntime) -> Result<(), StoreError> {
    if runtime.dungeon_id == crate::wisdom_pillar::DUNGEON && runtime.wisdom.is_some() {
        return Ok(());
    }
    if crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
        && runtime.active_dungeon_route.is_none()
        && runtime.siroco_chain_quest == 0
    {
        return Ok(());
    }
    NativeTutorialCatalog::pinned()?;
    if NativeTutorialCatalog::metadata()?["Routes"]
        .as_array()
        .ok_or(StoreError::InvalidRecord)?
        .iter()
        .any(|route| route["Dungeon"].as_u64() == Some(u64::from(runtime.dungeon_id)))
    {
        Ok(())
    } else {
        Err(StoreError::InvalidRecord)
    }
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) fn life(row: &CharacterRecord, dead: bool) -> EntryPacket {
    let mut body = row.id.to_le_bytes().to_vec();
    body.extend([u8::from(!dead), 0]);
    packet(0, 32, body)
}

/// Gitee LocalRevivalRules.Due for an ordinary solo dungeon. Session-only:
/// no persisted wall clock and no timer task racing a coin or a room change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SoloDeath {
    actor: u16,
    dungeon: u32,
    entered: i64,
    due: i64,
}

impl SoloDeath {
    fn active(rt: &RoomRuntime) -> bool {
        rt.phase == "Dungeon"
            && rt.player_dead
            && rt.dungeon_entered_at_ticks != 0
            && !rt.settlement_started
            && !rt.settlement_published
            && !rt.op31_sent
            && rt.active_dungeon_route.is_none()
            && rt.siroco_chain_quest == 0
            && crate::ordinary_catalog::native_ordinary(rt.dungeon_id)
    }

    pub(crate) fn observe(
        previous: Option<Self>,
        actor: u16,
        rt: &RoomRuntime,
        solo: bool,
        tick: i64,
    ) -> Option<Self> {
        if !solo || !Self::active(rt) {
            return None;
        }
        // Repeated C40 and rejected C41 leave the first deadline intact.
        Some(
            previous
                .filter(|clock| clock.matches(actor, rt))
                .unwrap_or(Self {
                    actor,
                    dungeon: rt.dungeon_id,
                    entered: rt.dungeon_entered_at_ticks,
                    due: tick.saturating_add(10_000),
                }),
        )
    }

    fn matches(self, actor: u16, rt: &RoomRuntime) -> bool {
        self.actor == actor
            && self.dungeon == rt.dungeon_id
            && self.entered == rt.dungeon_entered_at_ticks
    }

    pub(crate) fn poll(
        slot: &mut Option<Self>,
        actor: Option<u16>,
        rt: &RoomRuntime,
        solo: bool,
        tick: i64,
    ) -> bool {
        let Some(clock) = *slot else { return false };
        if !solo || !Self::active(rt) || !actor.is_some_and(|id| clock.matches(id, rt)) {
            *slot = None;
            return false;
        }
        tick >= clock.due && slot.take().is_some()
    }
}

/// C40 payload contents are ignored. The source repeats the life notification
/// for a repeated six-byte report and clears every existing potion cooldown.
pub fn plan40(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
) -> Result<TutorialLifePlan, StoreError> {
    let mut plan = TutorialLifePlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
    };
    if !current_owner {
        plan.packets.push(packet(1, 40, vec![0, 20, 0]));
        return Ok(plan);
    }
    known(runtime)?;
    if runtime.phase == "Dungeon" && !runtime.settlement_started && body.len() == 6 {
        plan.runtime.player_dead = true;
        plan.runtime.potion_ready_at.clear();
        plan.packets.push(life(row, true));
    }
    Ok(plan)
}

fn item_update(slot: i32, item: u32, count: i64) -> EntryPacket {
    let mut body = vec![0; 156];
    body[1] = 1;
    body[3..5].copy_from_slice(&(slot.clamp(0, 65535) as u16).to_le_bytes());
    body[5..9].copy_from_slice(&item.to_le_bytes());
    body[9..13].copy_from_slice(&(count.clamp(0, i64::from(u32::MAX)) as u32).to_le_bytes());
    packet(0, 14, body)
}

/// This is the single-player self-rescue branch. The original actor target,
/// coin aggregation, durable write and packet order remain authoritative.
pub fn plan41(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
    now: i64,
) -> Result<TutorialLifePlan, StoreError> {
    let mut plan = TutorialLifePlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
    };
    if !current_owner {
        plan.packets.push(packet(1, 41, vec![0, 20, 0]));
        return Ok(plan);
    }
    known(runtime)?;
    let reject = |mut plan: TutorialLifePlan| {
        plan.packets.push(packet(1, 41, vec![0, 0, 0]));
        plan
    };
    if body.len() != 2
        || runtime.phase != "Dungeon"
        || runtime.settlement_started
        || !runtime.player_dead
        || u16::from_le_bytes([body[0], body[1]]) != row.id
    {
        return Ok(reject(plan));
    }
    let state = row.state()?;
    let before = crate::period_inventory::effective_inventory(&state, now);
    let coins = before
        .iter()
        .filter(|item| item.1 == 1)
        .try_fold(0i64, |sum, item| sum.checked_add(item.2))
        .ok_or(StoreError::InvalidRecord)?;
    if coins <= 0 {
        return Ok(reject(plan));
    }
    let next = crate::period_inventory::write_revival_inventory(&state, now)?;
    let next = crate::skill_switch_projection::prune_missing_on_commit(row, &next, now)?;
    if next != state {
        plan.character.state_json = if runtime.dungeon_id == crate::wisdom_pillar::DUNGEON {
            crate::source_state_json::state(&next)?
        } else {
            next.to_string()
        };
    }
    let remaining = crate::period_inventory::effective_inventory(&next, now)
        .iter()
        .filter(|item| item.1 == 1)
        .try_fold(0i64, |sum, item| sum.checked_add(item.2))
        .ok_or(StoreError::InvalidRecord)?;
    plan.runtime.player_dead = false;
    plan.runtime.paid_revival_entry_ticks = runtime.dungeon_entered_at_ticks;
    plan.packets
        .push(packet(1, 41, vec![1, body[0], body[1], 0]));
    plan.packets.push(life(row, false));
    plan.packets.push(item_update(1, 1, remaining));
    for (slot, _, _) in before.iter().filter(|item| item.1 == 1 && item.0 != 1) {
        plan.packets.push(item_update(*slot, u32::MAX, 0));
    }
    Ok(plan)
}
