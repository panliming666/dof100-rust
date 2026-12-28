//! Unconditional basic visual moods. Only ids 0..=9 are selectable;
//! a visual request never grants a title, item, event or spouse entitlement.
use crate::store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use serde_json::json;

pub(crate) struct Outcome {
    pub(crate) row: CharacterRecord,
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) saved: bool,
    pub(crate) id: u16,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    current: bool,
    phase: &str,
    body: &[u8],
    now: i64,
    fixed_revision: Option<i64>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(selected) = selected.filter(|_| current && phase == "Town") else {
        return Ok(None);
    };
    let Ok(bytes) = <[u8; 2]>::try_from(body) else {
        return Ok(None);
    };
    let id = u16::from_le_bytes(bytes);
    if id > 9 {
        return Ok(None);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|row| row.id == selected.id) else {
        return Ok(None);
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
            != fixed_revision
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    if let Some(previous) = state.get("mood_id").filter(|v| !v.is_null()) {
        let Some(previous) = previous.as_i64().filter(|id| (0..=9).contains(id)) else {
            return Ok(None);
        };
        if previous == i64::from(id) {
            return Ok(Some(Outcome {
                row,
                snapshot,
                saved: false,
                id,
            }));
        }
    }
    state["mood_id"] = json!(id);
    let mut next = row;
    next.state_json = state.to_string();
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &next).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, now)
        })?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Some(Outcome {
            row: saved.character,
            snapshot: saved.snapshot,
            saved: true,
            id,
        })),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
pub(crate) fn actor_views(
    outcome: &Outcome,
    now: i64,
    guild: (u32, u32),
) -> Result<[Vec<u8>; 2], StoreError> {
    let row = &outcome.row;
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&outcome.snapshot, now)?;
    let premium =
        crate::premium_state::PremiumView::read(&outcome.snapshot.globals, &row.account_id)?;
    let facts = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &outcome.snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: guild.0,
        guild_group: guild.1,
    };
    Ok([
        crate::entry_actor::scene_actor(row, &facts, now)?,
        crate::entry_actor::detailed_actor(row, &facts, true, now)?,
    ])
}
