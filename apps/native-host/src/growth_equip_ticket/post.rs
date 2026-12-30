//! The original after-command switch sync and C507 pass refresh boundary.
use super::pass::{self, ViewMarker, ViewPlan};
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};

pub fn switch_changes(
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
    contract: bool,
) -> Result<Vec<EntryPacket>, StoreError> {
    if before.id != after.id
        || before.account_id != after.account_id
        || before.state_json == after.state_json
        || !before.state_json.contains("\"skill_switch_cn\"")
    {
        return Ok(Vec::new());
    }
    crate::skill_switch_c1::change_packets(
        &crate::skill_switch_projection::active_switch(before, now, contract)?,
        &crate::skill_switch_projection::active_switch(after, now, contract)?,
    )
}
pub struct PassPost {
    pub prepared: Option<PreparedSessionCommand>,
    pub selected: Option<CharacterRecord>,
    pub view: Option<ViewPlan>,
}
/// Call at the public post-dispatch point, after ordinary adventure and switch
/// updates. C44 does not call this projection merely for consuming a ticket.
pub fn prepare_pass_view(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    fixed_revision: Option<i64>,
    previous: Option<&ViewMarker>,
    phase: &str,
    enabled: bool,
    now: i64,
) -> Result<PassPost, StoreError> {
    let empty = || PassPost {
        prepared: None,
        selected: None,
        view: None,
    };
    if !enabled {
        return Ok(empty());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    if phase != "Town"
        && (!matches!(phase, "Dungeon" | "DungeonSelect")
            || pass::login_recorded(&snapshot.globals, &selected.account_id, now)?)
    {
        return Ok(empty());
    }
    let Some(view) = pass::view(
        &snapshot.globals,
        &selected.account_id,
        selected.id,
        previous,
        now,
    )?
    else {
        return Ok(empty());
    };
    if !view.needs_save {
        return Ok(PassPost {
            prepared: None,
            selected: None,
            view: (phase == "Town").then_some(view),
        });
    };
    // SaveBattlePass is a direct SaveFile, not CommitCharacterState. It does
    // not prune switch references or run another ticket consumption.
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
        != fixed_revision
        || !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
    {
        return Ok(empty());
    };
    let physical = crate::selection_switch::source_selected_physical(&snapshot, selected)?;
    let prepared = match store.save_native_world_no_cera_delta_stage(
        &snapshot,
        &physical,
        &view.globals,
        true,
    ) {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return Ok(empty());
        }
        Err(error) => return Err(error),
    };
    let adopted =
        crate::selection_switch::source_selected_runtime(&prepared.snapshot, &prepared.character)?;
    Ok(PassPost {
        prepared: Some(prepared),
        selected: Some(adopted),
        view: (phase == "Town").then_some(view),
    })
}
