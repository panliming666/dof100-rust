//! Source C1880 ordinary first branch choice and repeat.
use crate::{
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) struct Scope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub phase: &'a str,
    pub body: &'a [u8],
}
pub(crate) struct Outcome {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub changed: bool,
}
/// A first choice writes the complete source skill/refund candidate once.
/// Re-selecting an already chosen identical branch does not save again.
pub(crate) fn execute(
    store: &crate::store::NativeMysqlStore,
    scope: Scope<'_>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(row) = scope
        .row
        .filter(|row| scope.current && scope.account == Some(row.account_id.as_str()))
    else {
        return Ok(None);
    };
    if scope.phase != "Town" || scope.body.len() != 14 || scope.body[13] == 0 {
        return Ok(None);
    }
    let target = scope.body[13];
    let data = crate::premium_reconcile::ReconcileCatalog::pinned()?;
    if matches!(row.job, 9 | 10) || !data.has_branch(row.job, target) {
        return Ok(None);
    }
    let state = row.state()?;
    // This route does not establish the original event-specific intent and
    // reward-mail transaction; do not open that event character path.
    if state
        .get("blade_song")
        .is_some_and(|v| v.is_object() && v.get("converted").and_then(Value::as_bool) != Some(true))
    {
        return Ok(None);
    }
    let old = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or(StoreError::InvalidRecord)?;
    if old != 0 && old != target {
        return Ok(None);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if !snapshot.characters.iter().any(|r| r == row) {
            return Err(StoreError::RevisionConflict);
        }
        if old == target {
            return Ok(Some(Outcome {
                snapshot,
                character: row.clone(),
                changed: false,
            }));
        }
        let Some(next) = crate::premium_reconcile::ordinary_select_branch(row, target)? else {
            return Ok(None);
        };
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        Ok(Some(Outcome {
            snapshot: saved.snapshot,
            character: saved.character,
            changed: true,
        }))
    })();
    match attempt {
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => Ok(None),
        result => result,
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
pub(crate) fn success_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    actor: &crate::entry_actor::ActorContext<'_>,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let runtime = crate::inventory::runtime_row(snapshot, row, now)?;
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let env = crate::quests::QuestEnvironment {
        visible_events: &BTreeSet::new(),
        sanctuary_week: -1,
    };
    Ok(vec![
        packet(1, 1880, vec![1]),
        packet(0, 2, crate::entry_actor::scene_actor(row, actor, now)?),
        packet(
            0,
            2,
            crate::entry_actor::detailed_actor(row, actor, true, now)?,
        ),
        packet(
            0,
            19,
            crate::skills::skill19_body(
                row,
                crate::skills::NativeTpCatalog::pinned()?,
                actor.skill_contract,
            )?,
        ),
        packet(
            0,
            21,
            quests
                .entry_view(&runtime, &env)?
                .available_quest21()
                .to_vec(),
        ),
    ])
}
