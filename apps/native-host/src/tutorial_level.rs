//! Source C475 tutorial-level confirmation. The wire ACK precedes any
//! persistence; AddExp uses the current stored row, refreshes the selected
//! roster, and sends EXP, optional skill refresh, and available quest view.
use crate::{
    premium_reconcile::grant_growth_experience,
    quests::{NativeQuestCatalog, QuestEnvironment},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    tutorial_flags::TUTORIAL_DUNGEONS,
};
use dof100_domain::native_level_progression::{
    experience_for_level, level_for_experience, natural_points_for_level,
};
use dof100_wire::{
    ObservedNativeExperience37, OrdinaryEntryQuestFacts, PreparedNativeExperience37,
    PreparedOrdinaryEntryQuestView,
};
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn available_sp(row: Option<&CharacterRecord>, level: u8) -> Result<u16, StoreError> {
    let (bonus, spent) = if let Some(row) = row {
        let state = row.state()?;
        (
            state
                .get("gm_sp")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .map_or(0, i64::from),
            state
                .get("sp_spent")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(0),
        )
    } else {
        (0, 0)
    };
    let panel = (i64::from(natural_points_for_level(level).map_err(|_| invalid())?.sp) + bonus)
        .clamp(0, 65535);
    Ok((panel - spent).max(0) as u16)
}

/// Source AddExpToState reads the saved level for its floor, independently
/// of the prior selected header used to calculate the tutorial top-up.
pub fn plan(
    stored: &CharacterRecord,
    selected: &CharacterRecord,
    dungeon: u32,
) -> Result<CharacterRecord, StoreError> {
    let mut amount = 0;
    if TUTORIAL_DUNGEONS.contains(&dungeon) && selected.level < 2 {
        amount = experience_for_level(2)
            .map_err(|_| invalid())?
            .saturating_sub(selected.effective_experience()?);
    }
    let state = stored.state()?;
    let old_level = state
        .get("level")
        .map_or(Some(1), Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(invalid)?;
    let mut total = state
        .get("exp")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .max(experience_for_level(old_level.clamp(1, 100) as u8).map_err(|_| invalid())?);
    if old_level < 100 {
        total = total.saturating_add(amount);
    }
    let level = level_for_experience(total);
    let mut next = grant_growth_experience(stored, total, level)?;
    // Source WithExpAndLevel always serializes the detached object. An old
    // whitespace-formatted save is normalized on this mutating command,
    // even when its EXP and level are already current.
    next.state_json = next.state()?.to_string();
    Ok(next)
}

pub struct TutorialLevelResult {
    pub level: u8,
    pub experience: u64,
    pub previous_level: u8,
    pub selected: Option<CharacterRecord>,
    pub snapshot: Option<NativeAccountSnapshot>,
    pub saved: bool,
}

/// Caller has already sent C475 ACK. A durable failure propagates; do not
/// synthesize a successful XP/skill packet after the rejected source save.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    account: Option<&str>,
    dungeon: u32,
) -> Result<TutorialLevelResult, StoreError> {
    let previous = selected.map_or(1, |row| row.level);
    let mut out = TutorialLevelResult {
        level: previous,
        experience: 0,
        previous_level: previous,
        selected: selected.cloned(),
        snapshot: None,
        saved: false,
    };
    let (Some(selected), Some(account)) = (selected, account) else {
        return Ok(out);
    };
    let snapshot = store.account_snapshot(account)?;
    let Some(stored) = snapshot.characters.iter().find(|row| row.id == selected.id) else {
        out.level = 1;
        out.snapshot = Some(snapshot);
        return Ok(out);
    };
    let next = plan(stored, selected, dungeon)?;
    out.level = next.level;
    out.experience = next
        .state()?
        .get("exp")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    if next != *stored {
        // AddExp calls SaveRosterRow, not CommitCharacterState's skill-switch
        // pruning path. Only the original world-save boundaries apply.
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        out.selected = Some(saved.character);
        out.snapshot = Some(saved.snapshot);
        out.saved = true;
    } else {
        out.selected = Some(stored.clone());
        out.snapshot = Some(snapshot);
    }
    Ok(out)
}

pub fn exp_body(result: &TutorialLevelResult) -> Result<(Vec<u8>, Option<u64>), StoreError> {
    let mut body = PreparedNativeExperience37::new(Some(ObservedNativeExperience37 {
        level: result.level,
        stored_experience: result.experience,
        available_sp: available_sp(result.selected.as_ref(), result.level)?,
    }))
    .map_err(|_| invalid())?
    .body()
    .to_vec();
    let mastery = if result.level == 100 {
        if let (Some(row), Some(snapshot)) = (&result.selected, &result.snapshot) {
            if row.level >= 100 && row.account_id == snapshot.account.id {
                let total = crate::tutorial_combat::character_mastery(&snapshot.globals, row)?;
                if total > 0 {
                    let level=dof100_domain::native_adventure_mastery_level_display::observe_mastery_level(Some(total)).map_err(|_|invalid())?.displayed_level;
                    body[59..63].copy_from_slice(&level.to_le_bytes());
                    body[63..71].copy_from_slice(&total.to_le_bytes());
                }
                Some(total)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    Ok((body, mastery))
}
pub fn offer_body(
    result: &TutorialLevelResult,
    env: &QuestEnvironment<'_>,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some(row) = &result.selected else {
        return Ok(None);
    };
    let catalog = NativeQuestCatalog::pinned()?;
    let available = catalog.available(row, env)?;
    let view = PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
        role_id: u64::from(row.id),
        current_level: result.level,
        available_quest_ids: Some(&available),
    }))
    .map_err(|_| invalid())?;
    Ok(Some(view.available_quest21().to_vec()))
}
