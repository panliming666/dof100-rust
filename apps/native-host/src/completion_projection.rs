//! The socket-level completion-ticket projection, before C1715/C485/C29/C31.
use crate::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    premium_reconcile::reconcile_completion,
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment, ids},
    skills::{NativeTpCatalog, skill19_body},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::{
    native_awakening_source_metadata::raw_awakening_profile,
    native_fixed_skill_display::first_awakening_skill,
};
use std::collections::{BTreeMap, BTreeSet};

pub const SLOT_CHAINS: [[u32; 2]; 3] = [[674, 649], [675, 650], [2635, 2636]];
pub struct CompletionProjectionPlan {
    pub character: CharacterRecord,
    pub packets: Vec<EntryPacket>,
    pub marked: bool,
    pub required: bool,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}
pub(crate) fn grow(row: &CharacterRecord) -> Result<u8, StoreError> {
    let state = row.state()?;
    let mut grow = state.get("grow_type").map_or(Ok(0), |value| {
        value
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)
    })?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    Ok(grow)
}
fn ack(quest: u32) -> Vec<u8> {
    let mut body = vec![1];
    body.extend((quest as u16).to_le_bytes());
    body.push(0);
    body.extend(0u32.to_le_bytes());
    body
}
// GetSkills is a dictionary (last duplicate wins). ACK34 casts the original
// int fields unchecked; its count alone is a checked byte conversion.
pub(crate) fn awakening_ack(
    row: &CharacterRecord,
    quest: u32,
    stage: u8,
    contract: bool,
) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let mut skills = BTreeMap::new();
    if let Some(raw) = state.get("skills").and_then(|v| v.as_array()) {
        for raw in raw {
            let Some(cells) = raw.as_array().filter(|v| v.len() == 3) else {
                continue;
            };
            let Some(cells) = cells
                .iter()
                .map(|v| v.as_i64().and_then(|v| i32::try_from(v).ok()))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            if cells[0] > 0 && cells[1] >= 0 && cells[2] >= 0 {
                skills.insert(cells[0], (cells[1], cells[2]));
            }
        }
    }
    let count = u8::try_from(skills.len()).map_err(|_| StoreError::InvalidRecord)?;
    let awakening = first_awakening_skill(row.job, grow(row)?)
        .unwrap_or(None)
        .map(i32::from);
    let mut body = ack(quest);
    body.extend([0, 2, stage]);
    for _ in 0..2 {
        body.push(count);
        for (&id, &(learned, slot)) in &skills {
            let rank = if learned <= 0 {
                0
            } else if id == 174 {
                i32::from(row.level.clamp(1, 100))
            } else if Some(id) == awakening && row.level >= 50 {
                1 + (i32::from(row.level.clamp(1, 100)) + if contract { 5 } else { 0 } - 50) / 5
            } else {
                learned
            };
            body.push(slot as u8);
            body.extend((id as u16).to_le_bytes());
            body.push(rank as u8);
        }
    }
    Ok(body)
}

/// Outer socket guards and the per-session character mark are owned by the
/// caller. A stage-zero character without a completed terminal is marked with
/// no packets and no stored normalization, just as the original early return.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    context: &ActorContext<'_>,
) -> Result<CompletionProjectionPlan, StoreError> {
    if snapshot.account.id != row.account_id {
        return Err(StoreError::InvalidRecord);
    }
    let completed = ids(&row.state()?, "completed_quests")?;
    let events = SLOT_CHAINS
        .iter()
        .filter(|chain| completed.contains(&chain[1]))
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    if grow(row)? >> 4 == 0 && events.is_empty() {
        return Ok(CompletionProjectionPlan {
            character: row.clone(),
            packets: vec![],
            marked: true,
            required: false,
        });
    }
    let character = reconcile_completion(row)?;
    let mut packets = vec![
        packet(0, 2, scene_actor(&character, context, now)?, false),
        packet(0, 2, detailed_actor(&character, context, true, now)?, false),
    ];
    for body in crate::medal_rune::worn_updates(&character)? {
        packets.push(packet(0, 14, body, false));
    }
    packets.push(packet(
        0,
        19,
        skill19_body(
            &character,
            NativeTpCatalog::pinned()?,
            context.skill_contract,
        )?,
        false,
    ));
    let grow = grow(&character)?;
    let stage = grow >> 4;
    let completed = ids(&character.state()?, "completed_quests")?;
    let terminal = raw_awakening_profile(character.job, grow & 15, stage)
        .ok()
        .and_then(|p| p.routes)
        .into_iter()
        .flatten()
        .filter_map(|route| route.last().copied())
        .find(|q| completed.contains(q))
        .unwrap_or(0);
    if terminal != 0 && (1..=2).contains(&stage) {
        packets.push(packet(
            1,
            34,
            awakening_ack(&character, terminal, stage, context.skill_contract)?,
            false,
        ));
    }
    let mut seen = BTreeSet::new();
    for quest in events {
        if seen.insert(quest) && quest != terminal && completed.contains(&quest) {
            let mut body = ack(quest);
            body.extend([0; 3]);
            packets.push(packet(1, 34, body, false));
        }
    }
    let quests = NativeQuestCatalog::pinned()?;
    // Source FindCharacter includes the account's fixed-material cells in its
    // temporary inventory view. Quest collection counts read those cells;
    // only the physical character above is returned for persistence.
    let runtime = crate::inventory::runtime_row(snapshot, &character, now)?;
    packets.push(packet(
        0,
        561,
        NativeQuestProgressView::new(&runtime, quests, NativeQuestProgressCatalog::pinned()?, now)?
            .active561()?,
        false,
    ));
    packets.push(packet(0, 342, quests.completed342_body(&character)?, true));
    let visible_events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &visible_events,
        sanctuary_week: -1,
    };
    packets.push(packet(
        0,
        21,
        quests
            .entry_view(&runtime, &environment)?
            .available_quest21()
            .to_vec(),
        false,
    ));
    Ok(CompletionProjectionPlan {
        character,
        packets,
        marked: true,
        required: true,
    })
}
