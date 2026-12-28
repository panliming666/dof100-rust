//! Original C239 profession relinquishment, without deleting unrelated role
//! quests, skills, items, or replacing the historical teaching-tool receipt.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const ROUTES: [&[u32]; 4] = [
    &[2702, 11007, 11019, 11009],
    &[2708, 11013, 11014, 11015],
    &[2710, 10020, 10021],
    &[2712, 11016, 11017, 11018],
];
const SKILLS: [u32; 4] = [191, 193, 194, 192];
const TOOLS: [i64; 4] = [2600482, 2600463, 0, 2600474];
const FEEDBACK: &str = "放弃副职业失败。请检查金币是否足够、教学赠送的提取器是否已解锁。";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}
fn profession(state: &Value) -> Option<usize> {
    let id = state.get("expert_job")?.get("id")?.as_u64()?;
    if (1..=4).contains(&id) {
        Some((id - 1) as usize)
    } else {
        None
    }
}
fn expert_quest(id: u32) -> bool {
    ROUTES.iter().any(|r| r.contains(&id))
}
fn plan(row: &CharacterRecord, now: i64) -> Result<Option<CharacterRecord>, StoreError> {
    let mut state = row.state()?;
    let prior = state.clone();
    let Some(index) = profession(&state) else {
        return Ok(None);
    };
    let job = &state["expert_job"];
    let Some(changes) = job
        .get("giveups")
        .filter(|v| !v.is_null())
        .map_or(Some(0), Value::as_i64)
        .filter(|n| (0..255).contains(n))
    else {
        return Ok(None);
    };
    let price = match changes {
        0 => 1000,
        1 => 10000,
        2 => 100000,
        _ => 1000000,
    };
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    if gold < price {
        return Ok(None);
    }
    let mut active = crate::quests::accepted_ids(&state)?;
    let mut done = crate::quests::ids(&state, "completed_quests")?;
    let tool = TOOLS[index];
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let mut removed = false;
    if tool != 0
        && done.contains(&ROUTES[index][1])
        && let Some(slot) = job
            .get("lesson_tool_slot")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
        && let Some(at) = bag
            .iter()
            .position(|e| e.0 == slot && e.1 == tool && e.2 == 1)
    {
        if !(3..=i32::from(u16::MAX)).contains(&slot)
            || crate::tutorial_flags::locked(&state, slot)
            || bag.iter().filter(|e| e.0 == slot).count() != 1
            || (9..=64).contains(&slot)
                && state
                    .get("equipment_craft")
                    .and_then(|v| v.get(slot.to_string()))
                    .and_then(|v| v.get("Fusion"))
                    .is_some_and(|v| !v.is_null())
        {
            return Ok(None);
        }
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &prior, slot, false, now) {
            return Ok(None);
        }
        removed = true;
    }
    active.retain(|id| !expert_quest(*id));
    done.retain(|id| !expert_quest(*id));
    if let Some(ready) = state
        .get_mut("npc_quest_ready")
        .and_then(Value::as_object_mut)
    {
        for id in ROUTES.iter().flat_map(|r| r.iter()) {
            ready.shift_remove(&id.to_string());
        }
    }
    state["expert_job"] = json!({"id":0,"giveups":changes+1});
    let mut skills = crate::skills::learned_skills(row)?;
    skills.retain(|e| e.0 != SKILLS[index]);
    skills.sort_by_key(|e| e.0);
    state["skills"] = json!(
        skills
            .iter()
            .map(|(id, level, slot)| [*id, *level, *slot])
            .collect::<Vec<_>>()
    );
    state["sp_spent"] = json!(
        prior
            .get("sp_spent")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0)
    );
    if removed {
        state = crate::period_inventory::write_remaining_inventory(&state, &bag, now)?;
    }
    state["accepted_quests"] = json!(active);
    state["completed_quests"] = json!(done);
    state["gold"] = json!(gold - price);
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
    pub(crate) environment: &'a crate::quests::QuestEnvironment<'a>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let deny = |feedback: bool| -> Result<Outcome, StoreError> {
        let mut packets = vec![packet(1, 239, vec![0, 20, 0], false)];
        if feedback {
            for short in [false, true] {
                packets.push(packet(
                    0,
                    488,
                    crate::town_entry::activity_body(FEEDBACK, short)?,
                    false,
                ));
            }
        }
        Ok(Outcome {
            prepared: None,
            packets,
        })
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town" && body.is_empty())
    else {
        return deny(false);
    };
    if profession(&selected.state()?).is_none() {
        return deny(false);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return deny(true);
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return deny(true);
    }
    let before = row.state()?;
    let Some(next) = plan(&row, c.now)? else {
        return deny(true);
    };
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &next).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now)
        })?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            return deny(true);
        }
        Err(e) => return Err(e),
    };
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let old = crate::tutorial_flags::inventory(&before, c.now);
    let new = crate::tutorial_flags::inventory(&after, c.now);
    let mut packets = Vec::new();
    for slot in old.iter().chain(&new).map(|e| e.0).collect::<BTreeSet<_>>() {
        let a = old.iter().find(|e| e.0 == slot);
        let b = new.iter().find(|e| e.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |e| (e.1, e.2));
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, item, count, 0)?,
            false,
        ));
    }
    let gold = crate::ordinary3_pickup::wallet(&after, "gold");
    if gold != crate::ordinary3_pickup::wallet(&before, "gold") {
        packets.push(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold as u32)
                .map_err(|_| invalid())?
                .encode()
                .to_vec(),
            false,
        ));
    }
    let mut ack = vec![1];
    ack.extend((gold as u32).to_le_bytes());
    ack.push(
        after["expert_job"]["giveups"]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(invalid)?,
    );
    packets.push(packet(1, 239, ack, false));
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&saved.snapshot, c.now)?;
    let premium = crate::premium_state::PremiumView::read(
        &saved.snapshot.globals,
        &saved.character.account_id,
    )?;
    let facts = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(c.now),
        speech_standing: crate::social_state::standing(
            &saved.snapshot.globals,
            &saved.character.account_id,
            i32::from(saved.character.id),
        )?,
        guild_id: c.guild.0,
        guild_group: c.guild.1,
    };
    let scene = crate::entry_actor::scene_actor(&saved.character, &facts, c.now)?;
    packets.push(packet(0, 2, scene.clone(), false));
    packets.push(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(&saved.character, &facts, true, c.now)?,
        false,
    ));
    for body in crate::medal_rune::worn_updates(&saved.character)? {
        packets.push(packet(0, 14, body, false));
    }
    packets.push(packet(
        0,
        19,
        crate::skills::skill19_body(
            &saved.character,
            crate::skills::NativeTpCatalog::pinned()?,
            facts.skill_contract,
        )?,
        false,
    ));
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    packets.push(packet(
        0,
        342,
        quests.completed342_body(&saved.character)?,
        true,
    ));
    packets.push(packet(
        0,
        21,
        quests
            .entry_view(&runtime, c.environment)?
            .available_quest21()
            .to_vec(),
        false,
    ));
    if before["expert_job"].get("exp") != after["expert_job"].get("exp") {
        packets.push(packet(0, 2, scene, false));
    }
    packets.push(packet(
        0,
        205,
        crate::expert_machine::details(&after)?,
        false,
    ));
    packets.push(packet(
        0,
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &runtime,
            quests,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            c.now,
        )?
        .active561()?,
        false,
    ));
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}
