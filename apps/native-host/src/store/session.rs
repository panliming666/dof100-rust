use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use crate::town_entry::EntryPacket;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

pub struct PreparedSessionCommand {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub packets: Vec<EntryPacket>,
}
/// Connection-local authority signed only below after the actual ordinary
/// entry transaction commits. The historical baseline is data, not a live
/// proof; no constructor or deserializer is available outside this module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3149Entry {
    account: String,
    character: u16,
    revision: i64,
    entered_ticks: i64,
    previous_clear_entry: i64,
    abandoned_history: Option<Value>,
    baseline: dof100_domain::native_ordinary_pickup_receipt::fifth_visit::ClosedFourVisitBaseline,
}

struct Story3149EntryDraft {
    before: NativeAccountSnapshot,
    candidate: CharacterRecord,
    observation: crate::story3149_entry::EntryObservation,
}

impl VerifiedStory3149Entry {
    fn after_saved(
        draft: Story3149EntryDraft,
        saved: &PreparedSessionCommand,
        runtime: &crate::room_loading::RoomRuntime,
        entered_ticks: i64,
    ) -> Result<Self, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            CardReceiptPhase, ReceiptVisit, fifth_visit::receipts_match,
        };
        let invalid = StoreError::InvalidRecord;
        let mut expected = draft.before.characters.clone();
        let index = expected
            .iter()
            .position(|row| row.id == draft.candidate.id)
            .ok_or(invalid)?;
        expected[index] = draft.candidate.clone();
        let before_account = &draft.before.account;
        let account = &saved.snapshot.account;
        let next_revision = draft.before.revision.checked_add(1).ok_or(invalid)?;
        if saved.snapshot.revision != next_revision
            || saved.character != draft.candidate
            || saved.snapshot.characters != expected
            || saved.snapshot.globals != draft.before.globals
            || account.id != before_account.id
            || account.created != before_account.created
            || account.password_hash != before_account.password_hash
            || account.other != before_account.other
            || runtime.story3149_entry.is_some()
            || runtime.story3149_terminal.is_some()
            || runtime.story3149_settled.is_some()
            || runtime.story3149_pickup_ledger.is_some()
            || runtime.story3148_entry.is_some()
            || runtime.story3148_terminal.is_some()
            || runtime.story3148_settled.is_some()
            || runtime.story3148_pickup_ledger.is_some()
        {
            return Err(invalid);
        }
        let current = ReceiptVisit::from_ticks(entered_ticks).ok_or(invalid)?;
        let state = saved.character.state()?;
        let previous_clear_entry = state["story_clear_entry"].as_i64().ok_or(invalid)?;
        if previous_clear_entry <= 0 || previous_clear_entry >= entered_ticks {
            return Err(invalid);
        }
        let witness = Self {
            account: account.id.clone(),
            character: saved.character.id,
            revision: next_revision,
            entered_ticks,
            previous_clear_entry,
            abandoned_history: state.get("story3147_abandoned_visits").cloned(),
            baseline: draft.observation.baseline,
        };
        let receipts = state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
            .ok_or(invalid)?;
        if witness.account != saved.character.account_id
            || witness.character != saved.character.id
            || witness.revision != saved.snapshot.revision
            || witness.entered_ticks != runtime.dungeon_entered_at_ticks
            || !receipts_match(
                &witness.baseline,
                current,
                CardReceiptPhase::BeforeCurrentClaim,
                receipts
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_bool())),
                &std::collections::BTreeSet::new(),
            )
        {
            return Err(invalid);
        }
        Ok(witness)
    }

    // The original entry identity and source route remain independent of
    // subsequent room/ready/settlement observations. No raw map can supply
    // this opaque value, and every live phase additionally checks receipts
    // against the actual successful-CAS pickup ledger.
    pub(crate) fn current_route_matches(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !current_owner
            || self.account != snapshot.account.id
            || self.account != row.account_id
            || self.character != row.id
            || snapshot.revision < self.revision
            || !snapshot.characters.iter().any(|physical| physical == row)
            || snapshot
                .characters
                .iter()
                .filter(|physical| physical.id == row.id)
                .count()
                != 1
            || runtime.story3149_entry.as_ref() != Some(self)
            || runtime.dungeon_entered_at_ticks != self.entered_ticks
            || !matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
            || row.job != 9
            || !(11..70).contains(&row.level)
            || runtime.dungeon_id != 7
            || runtime.dungeon_difficulty != 0
            || runtime.siroco_chain_quest != 3149
            || runtime.pre_dungeon_town != 38
            || runtime.pre_dungeon_area != 2
            || !runtime.material_run_paid
            || runtime.entry_pet_serial != 0
            || runtime.pet_fatigue_paid != 0
            || runtime.player_dead
            || runtime.pending_story_object.is_some()
            || runtime.pending_story_walk.is_some()
            || runtime.accepted_quests.as_slice() != [3149]
        {
            return Ok(false);
        }
        let state = row.state()?;
        if state.get("story3147_abandoned_visits") != self.abandoned_history.as_ref()
            || state["accepted_quests"] != serde_json::json!([3149])
            || state["completed_quests"]
                != serde_json::json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875])
            || state["tutorial_finished"].as_bool() != Some(true)
        {
            return Ok(false);
        }
        let layout = crate::story3149_room::layout()?;
        Ok(runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout).map_err(|_| StoreError::InvalidRecord)?)
            && usize::try_from(runtime.room)
                .ok()
                .and_then(|i| layout.rooms.get(i))
                .is_some_and(|room| room.id == runtime.map_id))
    }

    fn receipt_phase_matches(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
        phase: dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase,
    ) -> Result<bool, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            ReceiptVisit, fifth_visit::receipts_match,
        };
        let Some(confirmed) =
            crate::story3149_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(false);
        };
        let Some(current) = ReceiptVisit::from_ticks(self.entered_ticks) else {
            return Ok(false);
        };
        let state = row.state()?;
        let Some(receipts) = state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
        else {
            return Ok(false);
        };
        Ok(receipts_match(
            &self.baseline,
            current,
            phase,
            receipts
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
            &confirmed,
        ))
    }

    /// Strictly the pre-readiness live loading/movement scope. It is never
    /// broadened to allow a ready or settled run.
    pub(crate) fn matches_room_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.settlement_started
            || runtime.settlement_published
        {
            return Ok(false);
        }
        let state = row.state()?;
        Ok(crate::story3149_archive::pre_ready_shape(&state, self.previous_clear_entry)
            && self.receipt_phase_matches(
                snapshot, row, runtime, current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }
    /// Recheck the same entry after the independent original readiness
    /// save and terminal transition. A caller still needs its private
    /// actual-source terminal proof; this method supplies no such token.
    pub(crate) fn matches_terminal_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
            || runtime.settlement_published
        {
            return Ok(false);
        }
        let layout = crate::story3149_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && layout.target == layout.boss
            && crate::story3149_archive::before_clear_save(
                &state,
                self.previous_clear_entry,
                self.entered_ticks,
            )
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// The actual clear-save candidate has the current marker and the
    /// original frozen reservation. The private post-terminal/settled
    /// witness must independently validate the full source actor proof.
    pub(crate) fn matches_pending_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
        actual_draw: &crate::ordinary3_settlement::CardDraw,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
        {
            return Ok(false);
        }
        let layout = crate::story3149_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && crate::story3149_archive::pending_current_card_observed(
                &state,
                self.entered_ticks,
                Some(actual_draw),
            )
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// The actual current free claim has committed. Still not a return
    /// credential: the retained settled token and actual card owner must
    /// independently authorize the original return path.
    pub(crate) fn matches_claimed_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
            || !runtime.settlement_published
        {
            return Ok(false);
        }
        let layout = crate::story3149_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && crate::story3149_archive::return_archive_observed(&state, self.entered_ticks)
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::AfterCurrentClaim,
            )?)
    }
}

/// Connection-local authority signed only below after the actual ordinary
/// entry transaction commits. The historical baseline is data, not a live
/// proof; no constructor or deserializer is available outside this module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3148Entry {
    account: String,
    character: u16,
    revision: i64,
    entered_ticks: i64,
    previous_clear_entry: i64,
    abandoned_history: Option<Value>,
    baseline: dof100_domain::native_ordinary_pickup_receipt::fourth_visit::ClosedThreeVisitBaseline,
}

struct Story3148EntryDraft {
    before: NativeAccountSnapshot,
    candidate: CharacterRecord,
    observation: crate::story3148_entry::EntryObservation,
}

impl VerifiedStory3148Entry {
    fn after_saved(
        draft: Story3148EntryDraft,
        saved: &PreparedSessionCommand,
        runtime: &crate::room_loading::RoomRuntime,
        entered_ticks: i64,
    ) -> Result<Self, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            CardReceiptPhase, ReceiptVisit, fourth_visit::receipts_match,
        };
        let invalid = StoreError::InvalidRecord;
        let mut expected = draft.before.characters.clone();
        let index = expected
            .iter()
            .position(|row| row.id == draft.candidate.id)
            .ok_or(invalid)?;
        expected[index] = draft.candidate.clone();
        let before_account = &draft.before.account;
        let account = &saved.snapshot.account;
        let next_revision = draft.before.revision.checked_add(1).ok_or(invalid)?;
        if saved.snapshot.revision != next_revision
            || saved.character != draft.candidate
            || saved.snapshot.characters != expected
            || saved.snapshot.globals != draft.before.globals
            || account.id != before_account.id
            || account.created != before_account.created
            || account.password_hash != before_account.password_hash
            || account.other != before_account.other
            || runtime.story3148_entry.is_some()
            || runtime.story3148_terminal.is_some()
            || runtime.story3148_settled.is_some()
            || runtime.story3148_pickup_ledger.is_some()
        {
            return Err(invalid);
        }
        let current = ReceiptVisit::from_ticks(entered_ticks).ok_or(invalid)?;
        let state = saved.character.state()?;
        let previous_clear_entry = state["story_clear_entry"].as_i64().ok_or(invalid)?;
        if previous_clear_entry <= 0 || previous_clear_entry >= entered_ticks {
            return Err(invalid);
        }
        let witness = Self {
            account: account.id.clone(),
            character: saved.character.id,
            revision: next_revision,
            entered_ticks,
            previous_clear_entry,
            abandoned_history: state.get("story3147_abandoned_visits").cloned(),
            baseline: draft.observation.baseline,
        };
        let receipts = state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
            .ok_or(invalid)?;
        if witness.account != saved.character.account_id
            || witness.character != saved.character.id
            || witness.revision != saved.snapshot.revision
            || witness.entered_ticks != runtime.dungeon_entered_at_ticks
            || !receipts_match(
                &witness.baseline,
                current,
                CardReceiptPhase::BeforeCurrentClaim,
                receipts
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_bool())),
                &std::collections::BTreeSet::new(),
            )
        {
            return Err(invalid);
        }
        Ok(witness)
    }

    // The original entry identity and source route remain independent of
    // subsequent room/ready/settlement observations. No raw map can supply
    // this opaque value, and every live phase additionally checks receipts
    // against the actual successful-CAS pickup ledger.
    pub(crate) fn current_route_matches(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !current_owner
            || self.account != snapshot.account.id
            || self.account != row.account_id
            || self.character != row.id
            || snapshot.revision < self.revision
            || !snapshot.characters.iter().any(|physical| physical == row)
            || snapshot
                .characters
                .iter()
                .filter(|physical| physical.id == row.id)
                .count()
                != 1
            || runtime.story3148_entry.as_ref() != Some(self)
            || runtime.dungeon_entered_at_ticks != self.entered_ticks
            || !matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
            || row.job != 9
            || !(8..70).contains(&row.level)
            || runtime.dungeon_id != 9
            || runtime.dungeon_difficulty != 0
            || runtime.siroco_chain_quest != 3148
            || runtime.pre_dungeon_town != 38
            || runtime.pre_dungeon_area != 2
            || !runtime.material_run_paid
            || runtime.entry_pet_serial != 0
            || runtime.pet_fatigue_paid != 0
            || runtime.player_dead
            || runtime.pending_story_object.is_some()
            || runtime.pending_story_walk.is_some()
            || runtime.accepted_quests.as_slice() != [3148]
        {
            return Ok(false);
        }
        let state = row.state()?;
        if state.get("story3147_abandoned_visits") != self.abandoned_history.as_ref()
            || state["accepted_quests"] != serde_json::json!([3148])
            || state["completed_quests"] != serde_json::json!([3145, 4873, 3157, 3054, 3146, 3147])
            || state["tutorial_finished"].as_bool() != Some(true)
        {
            return Ok(false);
        }
        let layout = crate::story3148_room::layout()?;
        Ok(runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout).map_err(|_| StoreError::InvalidRecord)?)
            && usize::try_from(runtime.room)
                .ok()
                .and_then(|i| layout.rooms.get(i))
                .is_some_and(|room| room.id == runtime.map_id))
    }

    fn receipt_phase_matches(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
        phase: dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase,
    ) -> Result<bool, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            ReceiptVisit, fourth_visit::receipts_match,
        };
        let Some(confirmed) =
            crate::story3148_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(false);
        };
        let Some(current) = ReceiptVisit::from_ticks(self.entered_ticks) else {
            return Ok(false);
        };
        let state = row.state()?;
        let Some(receipts) = state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
        else {
            return Ok(false);
        };
        Ok(receipts_match(
            &self.baseline,
            current,
            phase,
            receipts
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
            &confirmed,
        ))
    }

    /// Strictly the pre-readiness live loading/movement scope. It is never
    /// broadened to allow a ready or settled run.
    pub(crate) fn matches_room_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.settlement_started
            || runtime.settlement_published
        {
            return Ok(false);
        }
        let state = row.state()?;
        Ok(crate::story3148_archive::pre_ready_shape(&state, self.previous_clear_entry)
            && self.receipt_phase_matches(
                snapshot, row, runtime, current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// Recheck the same entry after the independent original readiness
    /// save and terminal transition. A caller still needs its private
    /// actual-source terminal proof; this method supplies no such token.
    pub(crate) fn matches_terminal_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
            || runtime.settlement_published
        {
            return Ok(false);
        }
        let layout = crate::story3148_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && layout.target == layout.boss
            && crate::story3148_archive::before_clear_save(
                &state,
                self.previous_clear_entry,
                self.entered_ticks,
            )
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// The actual clear-save candidate has the current marker and the
    /// original frozen reservation. The private post-terminal/settled
    /// witness must independently validate the full source actor proof.
    pub(crate) fn matches_pending_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
        actual_draw: &crate::ordinary3_settlement::CardDraw,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
        {
            return Ok(false);
        }
        let layout = crate::story3148_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && crate::story3148_archive::pending_current_card_observed(
                &state,
                self.entered_ticks,
                Some(actual_draw),
            )
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// The actual current free claim has committed. Still not a return
    /// credential: the retained settled token and actual card owner must
    /// independently authorize the original return path.
    pub(crate) fn matches_claimed_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
            || !runtime.settlement_published
        {
            return Ok(false);
        }
        let layout = crate::story3148_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && crate::story3148_archive::return_archive_observed(&state, self.entered_ticks)
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::AfterCurrentClaim,
            )?)
    }
}

/// Connection-local authority signed only below after the actual ordinary
/// entry transaction commits. The historical baseline is data, not a live
/// proof; no constructor or deserializer is available outside this module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3147Entry {
    account: String,
    character: u16,
    revision: i64,
    entered_ticks: i64,
    previous_clear_entry: i64,
    abandoned_history: Option<Value>,
    baseline: dof100_domain::native_ordinary_pickup_receipt::third_visit::ClosedTwoVisitBaseline,
}

struct Story3147EntryDraft {
    before: NativeAccountSnapshot,
    candidate: CharacterRecord,
    observation: crate::story3147_entry::EntryObservation,
}

impl VerifiedStory3147Entry {
    fn after_saved(
        draft: Story3147EntryDraft,
        saved: &PreparedSessionCommand,
        runtime: &crate::room_loading::RoomRuntime,
        entered_ticks: i64,
    ) -> Result<Self, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            CardReceiptPhase, ReceiptVisit, third_visit::third_visit_receipts_match,
        };
        let invalid = StoreError::InvalidRecord;
        let mut expected = draft.before.characters.clone();
        let index = expected
            .iter()
            .position(|row| row.id == draft.candidate.id)
            .ok_or(invalid)?;
        expected[index] = draft.candidate.clone();
        let before_account = &draft.before.account;
        let account = &saved.snapshot.account;
        let next_revision = draft.before.revision.checked_add(1).ok_or(invalid)?;
        if saved.snapshot.revision != next_revision
            || saved.character != draft.candidate
            || saved.snapshot.characters != expected
            || saved.snapshot.globals != draft.before.globals
            || account.id != before_account.id
            || account.created != before_account.created
            || account.password_hash != before_account.password_hash
            || account.other != before_account.other
            || runtime.story3147_entry.is_some()
        {
            return Err(invalid);
        }
        let current = ReceiptVisit::from_ticks(entered_ticks).ok_or(invalid)?;
        let state = saved.character.state()?;
        let previous_clear_entry = state["story_clear_entry"].as_i64().ok_or(invalid)?;
        if previous_clear_entry <= 0 || previous_clear_entry >= entered_ticks {
            return Err(invalid);
        }
        let witness = Self {
            account: account.id.clone(),
            character: saved.character.id,
            revision: next_revision,
            entered_ticks,
            previous_clear_entry,
            abandoned_history: state.get("story3147_abandoned_visits").cloned(),
            baseline: draft.observation.baseline,
        };
        let receipts = state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
            .ok_or(invalid)?;
        if witness.account != saved.character.account_id
            || witness.character != saved.character.id
            || witness.revision != saved.snapshot.revision
            || witness.entered_ticks != runtime.dungeon_entered_at_ticks
            || !third_visit_receipts_match(
                &witness.baseline,
                current,
                CardReceiptPhase::BeforeCurrentClaim,
                receipts
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_bool())),
                &std::collections::BTreeSet::new(),
            )
        {
            return Err(invalid);
        }
        Ok(witness)
    }

    // The original entry identity and source route remain independent of
    // subsequent room/ready/settlement observations. No raw map can supply
    // this opaque value, and every live phase additionally checks receipts
    // against the actual successful-CAS pickup ledger.
    pub(crate) fn current_route_matches(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !current_owner
            || self.account != snapshot.account.id
            || self.account != row.account_id
            || self.character != row.id
            || snapshot.revision < self.revision
            || !snapshot.characters.iter().any(|physical| physical == row)
            || snapshot
                .characters
                .iter()
                .filter(|physical| physical.id == row.id)
                .count()
                != 1
            || runtime.story3147_entry.as_ref() != Some(self)
            || runtime.dungeon_entered_at_ticks != self.entered_ticks
            || !matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
            || row.job != 9
            || !(5..70).contains(&row.level)
            || runtime.dungeon_id != 6
            || runtime.dungeon_difficulty != 0
            || runtime.siroco_chain_quest != 3147
            || runtime.pre_dungeon_town != 38
            || runtime.pre_dungeon_area != 2
            || !runtime.material_run_paid
            || runtime.entry_pet_serial != 0
            || runtime.pet_fatigue_paid != 0
            || runtime.player_dead
            || runtime.pending_story_object.is_some()
            || runtime.pending_story_walk.is_some()
            || runtime.accepted_quests.as_slice() != [3147]
        {
            return Ok(false);
        }
        let state = row.state()?;
        if state.get("story3147_abandoned_visits") != self.abandoned_history.as_ref()
            || state["accepted_quests"] != serde_json::json!([3147])
            || state["completed_quests"] != serde_json::json!([3145, 4873, 3157, 3054, 3146])
            || state["tutorial_finished"].as_bool() != Some(true)
        {
            return Ok(false);
        }
        let layout = crate::story3147_room::layout()?;
        Ok(runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout).map_err(|_| StoreError::InvalidRecord)?)
            && usize::try_from(runtime.room)
                .ok()
                .and_then(|i| layout.rooms.get(i))
                .is_some_and(|room| room.id == runtime.map_id))
    }

    fn receipt_phase_matches(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
        phase: dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase,
    ) -> Result<bool, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            ReceiptVisit, third_visit::third_visit_receipts_match,
        };
        let Some(confirmed) =
            crate::story3147_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(false);
        };
        let Some(current) = ReceiptVisit::from_ticks(self.entered_ticks) else {
            return Ok(false);
        };
        let state = row.state()?;
        let Some(receipts) = state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
        else {
            return Ok(false);
        };
        Ok(third_visit_receipts_match(
            &self.baseline,
            current,
            phase,
            receipts
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
            &confirmed,
        ))
    }

    /// Strictly the pre-readiness live loading/movement scope. It is never
    /// broadened to allow a ready or settled run.
    pub(crate) fn matches_room_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.settlement_started
            || runtime.settlement_published
        {
            return Ok(false);
        }
        let state = row.state()?;
        Ok(crate::story3147_archive::pre_ready_shape(&state, self.previous_clear_entry)
            && self.receipt_phase_matches(
                snapshot, row, runtime, current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// Prepare a durable internal record only from the live paid entry and
    /// its successful physical pickup ledger. The caller must run the
    /// ordinary retreat/rest stages first, then commit this candidate before
    /// adopting the Town runtime. This is not an entry or reward authority.
    pub(crate) fn abandoned_record_candidate(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        use dof100_domain::native_ordinary_pickup_receipt::{
            ReceiptVisit, third_visit::observe_abandoned_visit,
        };
        if !self.matches_room_scope(snapshot, row, runtime, current_owner)?
            || runtime.op31_sent
            || runtime.story3147_terminal.is_some()
            || runtime.story3147_settled.is_some()
            || runtime.cards.round.is_some()
            || runtime.pre_dungeon_x <= 0
            || runtime.pre_dungeon_y <= 0
            || runtime.pre_dungeon_dir > 7
        {
            return Ok(None);
        }
        let Some(confirmed) =
            crate::story3147_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(None);
        };
        let Some(current) = ReceiptVisit::from_ticks(self.entered_ticks) else {
            return Ok(None);
        };
        let mut state = row.state()?;
        let Some(receipts) = state["dungeon_reward_receipts"].as_object() else {
            return Ok(None);
        };
        if observe_abandoned_visit(
            &self.baseline,
            current,
            receipts
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_bool())),
            &confirmed,
        )
        .is_none()
        {
            return Ok(None);
        }
        // The exact verified map is retained as historical data, not as a
        // replacement for the nonserializable active ground ledger.
        let historical = Value::Object(receipts.clone());
        let next_revision = snapshot
            .revision
            .checked_add(1)
            .ok_or(StoreError::InvalidRecord)?;
        let Some(remaining_fatigue) = state
            .get("fatigue")
            .and_then(Value::as_u64)
            .filter(|n| *n <= u64::from(u16::MAX))
        else {
            return Ok(None);
        };
        let rest_seconds = crate::town_rest::rest_seconds(row)?;
        let mut record = serde_json::json!({
            "version": 1,
            "account": self.account,
            "role": self.character,
            "entry": self.entered_ticks,
            "previous_clear": self.previous_clear_entry,
            "entry_revision": self.revision,
            "exit_revision": next_revision,
            "paid_fatigue": 1,
            "remaining_fatigue": remaining_fatigue,
            "rest_seconds": rest_seconds,
            "return": [
                runtime.pre_dungeon_town,
                runtime.pre_dungeon_area,
                runtime.pre_dungeon_x,
                runtime.pre_dungeon_y,
                runtime.pre_dungeon_dir
            ],
            "loaded": runtime.phase == "Dungeon",
            "receipts": historical
        });
        // Capture the actual successful ledger's canonical keys separately
        // from the complete map. No raw prefix supplies the confirmation.
        let keys = confirmed.iter().map(|key| key.value()).collect::<Vec<_>>();
        record["confirmed_pickups"] = serde_json::json!(keys);
        let history = state
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .entry("story3147_abandoned_visits".to_owned())
            .or_insert_with(|| serde_json::json!([]));
        let Some(history) = history.as_array_mut() else {
            return Ok(None);
        };
        if history.len() >= 4096
            || history.last().is_some_and(|last| {
                last["entry"]
                    .as_i64()
                    .is_none_or(|entry| entry >= self.entered_ticks)
                    || last["account"].as_str() != Some(self.account.as_str())
                    || last["role"].as_u64() != Some(u64::from(self.character))
            })
        {
            return Ok(None);
        }
        history.push(record);
        let mut next = row.clone();
        next.state_json = state.to_string();
        Ok(Some(next))
    }

    /// Recheck the same entry after the independent original readiness
    /// save and terminal transition. A caller still needs its private
    /// actual-source terminal proof; this method supplies no such token.
    pub(crate) fn matches_terminal_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
            || runtime.settlement_published
        {
            return Ok(false);
        }
        let layout = crate::story3147_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && layout.target == layout.boss
            && crate::story3147_archive::before_clear_save(
                &state,
                self.previous_clear_entry,
                self.entered_ticks,
            )
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// The actual clear-save candidate has the current marker and the
    /// original frozen reservation. The private post-terminal/settled
    /// witness must independently validate the full source actor proof.
    pub(crate) fn matches_pending_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
        actual_draw: &crate::ordinary3_settlement::CardDraw,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
        {
            return Ok(false);
        }
        let layout = crate::story3147_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && crate::story3147_archive::pending_current_card_observed(
                &state,
                self.entered_ticks,
                Some(actual_draw),
            )
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::BeforeCurrentClaim,
            )?)
    }

    /// The actual current free claim has committed. Still not a return
    /// credential: the retained settled token and actual card owner must
    /// independently authorize the original return path.
    pub(crate) fn matches_claimed_scope(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !self.current_route_matches(snapshot, row, runtime, current_owner)?
            || runtime.phase != "Dungeon"
            || runtime.pending_room.is_some()
            || runtime.room_load
            || !runtime.settlement_started
            || !runtime.settlement_published
        {
            return Ok(false);
        }
        let layout = crate::story3147_room::layout()?;
        let state = row.state()?;
        Ok(runtime.map_id == layout.target
            && crate::story3147_archive::return_archive_observed(&state, self.entered_ticks)
            && self.receipt_phase_matches(
                snapshot,
                row,
                runtime,
                current_owner,
                dof100_domain::native_ordinary_pickup_receipt::CardReceiptPhase::AfterCurrentClaim,
            )?)
    }
}

pub struct PreparedTutorialCommand {
    pub prepared: PreparedSessionCommand,
    pub runtime: crate::room_loading::RoomRuntime,
    pub adventure: crate::adventure_session::AdventureSession,
    pub(crate) terminal: Option<DeferredTutorialCompletion>,
}

/// Internal only: generated by a successful real tutorial combat plan, never
/// constructed from a new client message or arbitrary completion state.
pub(crate) struct DeferredTutorialCompletion {
    expected: CharacterRecord,
    before: CharacterRecord,
    before_runtime: crate::room_loading::RoomRuntime,
    completion: Option<crate::tutorial_combat::TutorialRoomCompletion>,
    wear_pending: bool,
    completion_applied: bool,
    cache: crate::adventure_session::AdventureSession,
    expert_packet: Option<EntryPacket>,
    now: i64,
    guild: (u32, u32),
}

impl DeferredTutorialCompletion {
    pub(crate) fn runtime(&self) -> &crate::room_loading::RoomRuntime {
        self.completion
            .as_ref()
            .map_or(&self.before_runtime, |completion| &completion.runtime)
    }
    pub(crate) fn requires_wear(&self) -> bool {
        self.wear_pending
    }
    pub(crate) fn requires_completion(&self) -> bool {
        self.completion.is_some()
    }
}
#[derive(Clone, Copy)]
pub enum TownRestOperation<'a> {
    Update,
    Leave,
    Recover(&'a [u8]),
}
struct SessionMutation {
    globals: Value,
    character: CharacterRecord,
    packets: Vec<EntryPacket>,
    mailbox: Option<Value>,
}

impl NativeMysqlStore {
    /// Exactly one already planned original CommitCharacterState boundary.
    /// Callers keep separate original commits separate, including partial failure.
    pub(crate) fn commit_exit_character(
        &self,
        expected: &CharacterRecord,
        candidate: &CharacterRecord,
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.prepare_session_command(expected, |snapshot, _| {
            if candidate.id != expected.id || candidate.account_id != expected.account_id {
                return Err(StoreError::InvalidRecord);
            }
            Ok((snapshot.globals.clone(), candidate.clone(), Vec::new()))
        })
    }
    /// One original source store boundary. Recover's outer Update is a second
    /// call, so its failure cannot retract the already published core reply.
    pub fn prepare_town_rest(
        &self,
        expected: &CharacterRecord,
        cache: Option<&crate::town_rest::TownRestCache>,
        operation: TownRestOperation<'_>,
        context: &crate::town_rest::TownRestContext<'_>,
    ) -> Result<
        (
            PreparedSessionCommand,
            Option<crate::town_rest::TownRestCache>,
        ),
        StoreError,
    > {
        let mut next_cache = cache.cloned();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let context = crate::town_rest::TownRestContext {
                store_ok: true,
                ..*context
            };
            let plan = match operation {
                TownRestOperation::Update => {
                    crate::town_rest::update(snapshot, Some(row), cache, &context)?
                }
                TownRestOperation::Leave => crate::town_rest::leave(
                    snapshot,
                    Some(row),
                    &row.account_id,
                    row.id,
                    cache,
                    &context,
                )?,
                TownRestOperation::Recover(body) => {
                    crate::town_rest::plan9(snapshot, Some(row), cache, body, &context)?
                }
            };
            next_cache = plan.cache;
            Ok((
                snapshot.globals.clone(),
                plan.character.ok_or(StoreError::InvalidRecord)?,
                plan.packets,
            ))
        })?;
        Ok((prepared, next_cache))
    }

    pub fn prepare_ordinary3_entry(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        body: &[u8],
        now: i64,
        entered_ticks: i64,
        guild: (u32, u32),
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let mut third_draft = None;
        let mut fourth_draft = None;
        let mut fifth_draft = None;
        let mut first3151_draft = None;
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let story3147 = if let Some(dungeon) = body.get(..4) {
                crate::story3147_entry::requested(
                    row,
                    runtime,
                    u32::from_le_bytes(dungeon.try_into().map_err(|_| StoreError::InvalidRecord)?),
                )?
            } else {
                false
            };
            let story3148 = if let Some(dungeon) = body.get(..4) {
                crate::story3148_entry::requested(
                    row,
                    runtime,
                    u32::from_le_bytes(dungeon.try_into().map_err(|_| StoreError::InvalidRecord)?),
                )?
            } else {
                false
            };
            let story3149 = if let Some(dungeon) = body.get(..4) {
                crate::story3149_entry::requested(
                    row,
                    runtime,
                    u32::from_le_bytes(dungeon.try_into().map_err(|_| StoreError::InvalidRecord)?),
                )?
            } else {
                false
            };
            let story3150 = if let Some(dungeon) = body.get(..4) {
                crate::story3150_entry::requested(
                    row,
                    runtime,
                    u32::from_le_bytes(dungeon.try_into().map_err(|_| StoreError::InvalidRecord)?),
                )?
            } else {
                false
            };
            let story3151 = if let Some(dungeon) = body.get(..4) {
                crate::story3151_entry::requested(
                    row,
                    runtime,
                    u32::from_le_bytes(dungeon.try_into().map_err(|_| StoreError::InvalidRecord)?),
                )?
            } else {
                false
            };
            let first3151_observation = if story3151 && guild == (0, 0) {
                if let Some(&difficulty) = body.get(4) {
                    crate::story3151_entry::preflight(
                        snapshot,
                        row,
                        runtime,
                        true,
                        difficulty,
                        now,
                        entered_ticks,
                    )?
                } else {
                    None
                }
            } else {
                None
            };
            let first3150_observation = if story3150 && guild == (0, 0) {
                if let Some(&difficulty) = body.get(4) {
                    crate::story3150_entry::preflight(
                        snapshot,
                        row,
                        runtime,
                        true,
                        difficulty,
                        now,
                        entered_ticks,
                    )?
                } else {
                    None
                }
            } else {
                None
            };
            let observation = if story3147 && guild == (0, 0) {
                if let Some(&difficulty) = body.get(4) {
                    crate::story3147_entry::preflight(
                        snapshot,
                        row,
                        runtime,
                        true,
                        difficulty,
                        now,
                        entered_ticks,
                    )?
                } else {
                    None
                }
            } else {
                None
            };
            let fourth_observation = if story3148 && guild == (0, 0) {
                if let Some(&difficulty) = body.get(4) {
                    crate::story3148_entry::preflight(
                        snapshot,
                        row,
                        runtime,
                        true,
                        difficulty,
                        now,
                        entered_ticks,
                    )?
                } else {
                    None
                }
            } else {
                None
            };
            let fifth_observation = if story3149 && guild == (0, 0) {
                if let Some(&difficulty) = body.get(4) {
                    crate::story3149_entry::preflight(
                        snapshot,
                        row,
                        runtime,
                        true,
                        difficulty,
                        now,
                        entered_ticks,
                    )?
                } else {
                    None
                }
            } else {
                None
            };
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let actor = crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            let plan = crate::ordinary3_entry::plan(
                snapshot,
                row,
                body,
                &crate::ordinary3_entry::Ordinary3Context {
                    selected: true,
                    current_owner: true,
                    now,
                    entered_ticks,
                    loopback: true,
                    runtime,
                    actor: &actor,
                },
            )?;
            if story3147 && plan.admitted && !plan.runtime.campaign86 {
                let observation = observation.ok_or(StoreError::InvalidRecord)?;
                if !crate::story3147_entry::candidate_matches(
                    &observation,
                    row,
                    &plan.character,
                    &plan.runtime,
                    entered_ticks,
                    now,
                )? {
                    return Err(StoreError::InvalidRecord);
                }
                third_draft = Some(Story3147EntryDraft {
                    before: snapshot.clone(),
                    candidate: plan.character.clone(),
                    observation,
                });
            }
            if story3148 && plan.admitted && !plan.runtime.campaign86 {
                let observation = fourth_observation.ok_or(StoreError::InvalidRecord)?;
                if !crate::story3148_entry::candidate_matches(
                    &observation,
                    row,
                    &plan.character,
                    &plan.runtime,
                    entered_ticks,
                    now,
                )? {
                    return Err(StoreError::InvalidRecord);
                }
                fourth_draft = Some(Story3148EntryDraft {
                    before: snapshot.clone(),
                    candidate: plan.character.clone(),
                    observation,
                });
            }
            if story3149 && plan.admitted && !plan.runtime.campaign86 {
                let observation = fifth_observation.ok_or(StoreError::InvalidRecord)?;
                if !crate::story3149_entry::candidate_matches(
                    &observation,
                    row,
                    &plan.character,
                    &plan.runtime,
                    entered_ticks,
                    now,
                )? {
                    return Err(StoreError::InvalidRecord);
                }
                fifth_draft = Some(Story3149EntryDraft {
                    before: snapshot.clone(),
                    candidate: plan.character.clone(),
                    observation,
                });
            }
            if story3151 && plan.admitted && !plan.runtime.campaign86 {
                let observation = first3151_observation.ok_or(StoreError::InvalidRecord)?;
                if !crate::story3151_entry::candidate_matches(
                    &observation,
                    row,
                    &plan.character,
                    &plan.runtime,
                    entered_ticks,
                    now,
                )? {
                    return Err(StoreError::InvalidRecord);
                }
                first3151_draft = Some((snapshot.clone(), plan.character.clone()));
            }
            if story3150 && plan.admitted && !plan.runtime.campaign86 {
                let observation = first3150_observation.ok_or(StoreError::InvalidRecord)?;
                if !crate::story3150_entry::candidate_matches(
                    &observation,
                    row,
                    &plan.character,
                    &plan.runtime,
                    entered_ticks,
                    now,
                )? {
                    return Err(StoreError::InvalidRecord);
                }
                // No live combat, pickup, or settlement witness is created.
                // The existing single CAS commits the ordinary first entry.
            }
            next = plan.runtime;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        if let Some(draft) = third_draft {
            next.story3147_entry = Some(VerifiedStory3147Entry::after_saved(
                draft,
                &prepared,
                &next,
                entered_ticks,
            )?);
        }
        if let Some(draft) = fourth_draft {
            next.story3148_entry = Some(VerifiedStory3148Entry::after_saved(
                draft,
                &prepared,
                &next,
                entered_ticks,
            )?);
        }
        if let Some(draft) = fifth_draft {
            next.story3149_entry = Some(VerifiedStory3149Entry::after_saved(
                draft,
                &prepared,
                &next,
                entered_ticks,
            )?);
        }
        if let Some((before, candidate)) = first3151_draft {
            next.story3151_entry = Some(crate::story3151_entry::after_saved(
                &before,
                &candidate,
                &prepared,
                &next,
                entered_ticks,
            )?);
        }
        Ok((prepared, next))
    }

    pub fn prepare_tutorial_life(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        opcode: u16,
        body: &[u8],
        now: i64,
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let plan = match opcode {
                40 => crate::tutorial_life::plan40(row, runtime, true, body)?,
                41 => crate::tutorial_life::plan41(row, runtime, true, body, now)?,
                _ => return Err(StoreError::InvalidRecord),
            };
            next = plan.runtime;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_tutorial_finish(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        opcode: u16,
        body: &[u8],
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let plan = match opcode {
                46 => crate::tutorial_finish::plan46(row, runtime, true)?,
                117 => crate::tutorial_finish::plan117(row, runtime, true, body)?,
                _ => return Err(StoreError::InvalidRecord),
            };
            next = plan.runtime;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_tutorial_command(
        &self,
        context: &crate::adventure_session::AdventureCommandContext<'_>,
        opcode: u16,
        body: &[u8],
    ) -> Result<PreparedTutorialCommand, StoreError> {
        let mut next_runtime = context.runtime.clone();
        let mut next_cache = context.cache.clone();
        let mut terminal = None;
        let prepared = self.prepare_session_command_inner(
            context.before,
            opcode == 39,
            |snapshot, row, prior_mailbox| {
                let (globals, mut character, mut runtime, mut packets, mastery, completion) =
                    if opcode == 39 {
                        let entropy =
                            if crate::tutorial_combat::staged_job9_scope(row, context.runtime)? {
                                None
                            } else {
                                Some(crate::room_session::combat_entropy()?)
                            };
                        let (plan, completion) = crate::tutorial_combat::plan39_staged(
                            snapshot,
                            row,
                            context.runtime,
                            true,
                            body,
                            context.now,
                            entropy,
                        )?;
                        (
                            plan.globals,
                            plan.character,
                            plan.runtime,
                            plan.packets,
                            plan.last_mastery_experience,
                            completion,
                        )
                    } else if opcode == 43 {
                        let plan = crate::tutorial_combat::plan43(
                            snapshot,
                            row,
                            context.runtime,
                            true,
                            body,
                            context.now,
                        )?;
                        (
                            plan.globals,
                            plan.character,
                            plan.runtime,
                            plan.packets,
                            None,
                            None,
                        )
                    } else {
                        return Err(StoreError::InvalidRecord);
                    };
                let mut mailbox = prior_mailbox.cloned();
                if row.level < 100 && character.level >= 100 {
                    let mail = crate::mailbox::prepare_level100_mail(
                        prior_mailbox,
                        &character,
                        context.now,
                    )?;
                    character = mail.character;
                    mailbox = mail.document;
                    // Source ApplyTicketRow runs after a repaired delivery flag.
                    runtime.accepted_quests = crate::quests::accepted_ids(&character.state()?)?;
                    if mail.notifications.created {
                        packets.push(EntryPacket {
                            class: 0,
                            opcode: 99,
                            body: mail.notifications.after.to_le_bytes().to_vec(),
                            compressed: false,
                        });
                    }
                }
                let expert_packet = crate::tutorial_combat::expert_level_packet(row, &character)?;
                let mut cache = context.cache.clone();
                if let Some(total) = mastery {
                    cache.last_mastery_experience = total;
                }
                if let Some(deferred) = completion {
                    terminal = Some(DeferredTutorialCompletion {
                        expected: character.clone(),
                        before: row.clone(),
                        before_runtime: runtime.clone(),
                        completion: deferred.completion,
                        wear_pending: deferred.wear_pending,
                        completion_applied: false,
                        cache: cache.clone(),
                        expert_packet,
                        now: context.now,
                        guild: context.guild,
                    });
                    next_runtime = runtime;
                    next_cache = cache;
                    // First commit of actual combat: XP and the original
                    // prefix only; no optional wear, finish flag, or suffix.
                    return Ok(SessionMutation {
                        globals,
                        character,
                        packets,
                        mailbox,
                    });
                }
                if let Some(packet) = expert_packet {
                    packets.push(packet);
                }
                let next = NativeAccountSnapshot {
                    revision: snapshot.revision,
                    globals,
                    account: snapshot.account.clone(),
                    characters: snapshot
                        .characters
                        .iter()
                        .map(|r| {
                            if r.id == row.id {
                                character.clone()
                            } else {
                                r.clone()
                            }
                        })
                        .collect(),
                };
                let post = crate::adventure_session::after_tutorial_command(
                    &next,
                    &character,
                    &crate::adventure_session::AdventureCommandContext {
                        before: row,
                        runtime: &runtime,
                        cache: &cache,
                        now: context.now,
                        guild: context.guild,
                    },
                )?;
                packets.extend(post.packets);
                next_runtime = runtime;
                next_cache = post.cache;
                Ok(SessionMutation {
                    globals: post.globals,
                    character,
                    packets,
                    mailbox,
                })
            },
        )?;
        Ok(PreparedTutorialCommand {
            prepared,
            runtime: next_runtime,
            adventure: next_cache,
            terminal,
        })
    }

    /// At the source's actual first-room wear boundary, after XP was saved
    /// and sent. The linear private stage owns exactly one natural draw.
    /// Known rolled-back writes keep the already committed XP and emit no
    /// wear notice. Unknown commit outcomes or a changed current role close.
    pub(crate) fn prepare_tutorial_wear(
        &self,
        expected: &CharacterRecord,
        stage: &mut DeferredTutorialCompletion,
    ) -> Result<Option<PreparedSessionCommand>, StoreError> {
        if *expected != stage.expected || !stage.wear_pending || stage.completion_applied {
            return Err(StoreError::RevisionConflict);
        }
        stage.wear_pending = false;
        if !crate::tutorial_combat::natural_job9_wear_scope(expected)? {
            return Err(StoreError::InvalidRecord);
        }
        let entropy = crate::tutorial_combat::trusted_deferred_wear()?;
        let (candidate, packets) =
            crate::tutorial_combat::combat_wear(expected, entropy, stage.now)?;
        if candidate == *expected {
            return if packets.is_empty() {
                Ok(None)
            } else {
                Err(StoreError::InvalidRecord)
            };
        }
        let mut before = expected.state()?;
        let mut after = candidate.state()?;
        before
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("durability");
        after
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("durability");
        if before != after
            || packets.is_empty()
            || packets
                .iter()
                .any(|packet| packet.class != 0 || packet.opcode != 14)
        {
            return Err(StoreError::InvalidRecord);
        }
        let committed = self.prepare_session_command(expected, |snapshot, row| {
            if *row != *expected {
                return Err(StoreError::RevisionConflict);
            }
            Ok((snapshot.globals.clone(), candidate, packets))
        });
        match committed {
            Ok(saved) => {
                stage.expected = saved.character.clone();
                Ok(Some(saved))
            }
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                // Source CommitCharacterState's known null outcome is allowed
                // to continue only while the actual current XP row is intact.
                let fresh = self.account_snapshot(&expected.account_id)?;
                if fresh.account.id != expected.account_id
                    || !fresh.characters.iter().any(|row| row == expected)
                {
                    return Err(StoreError::RevisionConflict);
                }
                Ok(Some(PreparedSessionCommand {
                    snapshot: fresh,
                    character: expected.clone(),
                    packets: Vec::new(),
                }))
            }
            Err(error) => Err(error),
        }
    }

    /// MarkTutorialFinished remains its own original save, calculated from
    /// the actual latest row after successful wear or a known unchanged row.
    pub(crate) fn prepare_tutorial_terminal(
        &self,
        expected: &CharacterRecord,
        stage: &mut DeferredTutorialCompletion,
    ) -> Result<PreparedSessionCommand, StoreError> {
        if *expected != stage.expected || stage.wear_pending || stage.completion_applied {
            return Err(StoreError::RevisionConflict);
        }
        let original = stage.completion.as_ref().ok_or(StoreError::InvalidRecord)?;
        let saved = self.prepare_session_command(expected, |snapshot, row| {
            let completion =
                crate::tutorial_combat::complete_native_room(row, &stage.before_runtime)?;
            let mut expected_completed = row.clone();
            let mut state = row.state()?;
            state["tutorial_finished"] = serde_json::json!(true);
            expected_completed.state_json = state.to_string();
            if !completion.completed
                || completion.character == *row
                || completion.character != expected_completed
                || completion.runtime != original.runtime
            {
                return Err(StoreError::InvalidRecord);
            }
            Ok((
                snapshot.globals.clone(),
                completion.character,
                completion.packets,
            ))
        })?;
        stage.expected = saved.character.clone();
        stage.completion_applied = true;
        Ok(saved)
    }

    /// Keep the original Adventure suffix after optional wear and, for the
    /// genuine terminal room, the separately saved N31.
    pub(crate) fn prepare_tutorial_terminal_post(
        &self,
        expected: &CharacterRecord,
        stage: &DeferredTutorialCompletion,
    ) -> Result<PreparedTutorialCommand, StoreError> {
        if *expected != stage.expected
            || stage.wear_pending
            || stage.completion.is_some() != stage.completion_applied
        {
            return Err(StoreError::RevisionConflict);
        }
        let mut adventure = stage.cache.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let post = crate::adventure_session::after_tutorial_command(
                snapshot,
                row,
                &crate::adventure_session::AdventureCommandContext {
                    before: &stage.before,
                    runtime: stage.runtime(),
                    cache: &stage.cache,
                    now: stage.now,
                    guild: stage.guild,
                },
            )?;
            let mut packets = stage
                .expert_packet
                .as_ref()
                .map(|packet| EntryPacket {
                    class: packet.class,
                    opcode: packet.opcode,
                    body: packet.body.clone(),
                    compressed: packet.compressed,
                })
                .into_iter()
                .collect::<Vec<_>>();
            packets.extend(post.packets);
            adventure = post.cache;
            Ok((post.globals, row.clone(), packets))
        })?;
        Ok(PreparedTutorialCommand {
            prepared,
            runtime: stage.runtime().clone(),
            adventure,
            terminal: None,
        })
    }

    pub fn prepare_town_exit_command(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        opcode: u16,
        body: &[u8],
        now: i64,
        guild: (u32, u32),
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let actor = crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            let view = runtime.exit_view();
            let context = crate::town_exit::TownExitContext {
                selected: true,
                current_owner: true,
                now,
                runtime: &view,
                actor: &actor,
            };
            let plan = if opcode == 42 {
                crate::town_exit::plan(snapshot, row, body, &context)?
            } else {
                crate::town_exit::appearance_after_readiness(row, opcode, body, &context)?
            };
            next.apply_exit(plan.runtime);
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_room_loading(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        now: i64,
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let story3147 = runtime.legacy_story(3147);
            let story3148 = runtime.legacy_story(3148);
            let story3149 = runtime.legacy_story(3149);
            let story3150 = crate::story3150_entry::first_slice_active(runtime);
            let story3151 = crate::story3151_entry::first_slice_active(runtime);
            if (story3151
                && !crate::story3151_entry::loading_scope(
                    snapshot, row, runtime, true, now, false,
                )?)
                || (story3150
                    && !crate::story3150_entry::loading_scope(
                        snapshot, row, runtime, true, now, false,
                    )?)
                || (story3147
                    && !crate::story3147_movement::loading_scope(snapshot, row, runtime, true)?)
                || (story3148
                    && !crate::story3148_movement::loading_scope(snapshot, row, runtime, true)?)
                || (story3149
                    && !crate::story3149_movement::loading_scope(snapshot, row, runtime, true)?)
            {
                return Ok((
                    snapshot.globals.clone(),
                    row.clone(),
                    vec![EntryPacket {
                        class: 1,
                        opcode: 37,
                        body: vec![0, 20, 0],
                        compressed: false,
                    }],
                ));
            }
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            // Ordinary town admission currently permits only default festival
            // privilege and no DevilServices. Tutorial entries have group zero,
            // no special run and no pending on-entry story quest.
            let context = crate::room_loading::RoomLoadingContext {
                current_owner: true,
                now,
                has_room: true,
                room_type: Some(128),
                skill_contract: premium.skill_contract(now),
                privilege_enabled: false,
                privilege_until: 0,
            };
            // C1421 persists even an empty switch preset. Use the same live
            // references as town entry for all rooms, including repeat C37.
            let mut plan = crate::room_loading::plan_loading_with_switch(
                Some(row),
                runtime,
                &context,
                premium.active(22, now),
            )?;
            let mut character = row.clone();
            if plan.accepted {
                if runtime.campaign86 {
                    character = crate::campaign86::configured()?
                        .ok_or(StoreError::InvalidRecord)?
                        .objective(
                            &mut plan.runtime,
                            snapshot,
                            row,
                            None,
                            now,
                            &mut plan.packets,
                        )?;
                } else if story3151 {
                    if !crate::story3151_entry::loading_scope(
                        snapshot,
                        row,
                        &plan.runtime,
                        true,
                        now,
                        true,
                    )? {
                        return Err(StoreError::InvalidRecord);
                    }
                } else if story3150 {
                    // Both original cells are non-target. Loading cannot
                    // create generic tutorial/clear side effects.
                    if !crate::story3150_entry::loading_scope(
                        snapshot,
                        row,
                        &plan.runtime,
                        true,
                        now,
                        true,
                    )? {
                        return Err(StoreError::InvalidRecord);
                    }
                } else if story3147 {
                    // Every original room here has real enemies. Loading
                    // must never manufacture a tutorial or story completion.
                    if !crate::story3147_movement::loaded_scope(snapshot, row, &plan.runtime, true)?
                    {
                        return Err(StoreError::InvalidRecord);
                    }
                } else if story3148 {
                    // The first room's real passive friend is not an enemy,
                    // and no non-target loading may create readiness or clear.
                    if !crate::story3148_movement::loaded_scope(snapshot, row, &plan.runtime, true)?
                    {
                        return Err(StoreError::InvalidRecord);
                    }
                } else if story3149 {
                    // The target display friend is not an enemy,
                    // and no non-target loading may create readiness or clear.
                    if !crate::story3149_movement::loaded_scope(snapshot, row, &plan.runtime, true)?
                    {
                        return Err(StoreError::InvalidRecord);
                    }
                } else {
                    let complete =
                        crate::tutorial_combat::complete_native_room(row, &plan.runtime)?;
                    character = complete.character;
                    plan.runtime = complete.runtime;
                    plan.packets.extend(complete.packets);
                }
                if let Some(life) = crate::room_loading::preserved_life(&character, &plan.runtime) {
                    plan.packets.push(life);
                }
            }
            next = plan.runtime;
            Ok((snapshot.globals.clone(), character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_room_transition(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        body: &[u8],
        now: i64,
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            if crate::story3151_entry::first_slice_active(runtime)
                || crate::story3150_entry::first_slice_active(runtime)
            {
                // The exact source 3150 movement is handled through the
                // read-only current-owner path before generic command hooks.
                return Ok((
                    snapshot.globals.clone(),
                    row.clone(),
                    vec![EntryPacket {
                        class: 1,
                        opcode: 45,
                        body: vec![0, 20, 0],
                        compressed: false,
                    }],
                ));
            }
            if runtime.legacy_story(3147) {
                let plan =
                    crate::story3147_movement::plan_move(snapshot, row, body, runtime, true)?;
                next = plan.runtime;
                return Ok((snapshot.globals.clone(), plan.character, plan.packets));
            }
            if runtime.legacy_story(3148) {
                let plan =
                    crate::story3148_movement::plan_move(snapshot, row, body, runtime, true)?;
                next = plan.runtime;
                return Ok((snapshot.globals.clone(), plan.character, plan.packets));
            }
            if runtime.legacy_story(3149) {
                let plan =
                    crate::story3149_movement::plan_move(snapshot, row, body, runtime, true)?;
                next = plan.runtime;
                return Ok((snapshot.globals.clone(), plan.character, plan.packets));
            }
            if crate::ordinary_catalog::native_ordinary(runtime.dungeon_id) {
                let plan = crate::ordinary3_room::plan(
                    row,
                    body,
                    &crate::ordinary3_room::Ordinary3RoomContext {
                        selected: true,
                        current_owner: true,
                        now,
                        loopback: true,
                        siroco_chain_quest: runtime.siroco_chain_quest,
                        runtime,
                    },
                )?;
                next = plan.runtime;
                return Ok((snapshot.globals.clone(), plan.character, plan.packets));
            }
            let view = runtime.transition_view();
            let plan = crate::room_transition::plan(
                row,
                body,
                &crate::room_transition::RoomTransitionContext {
                    selected: true,
                    current_owner: true,
                    now,
                    runtime: &view,
                },
            )?;
            next.apply_transition(plan.runtime);
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_completion_projection(
        &self,
        expected: &CharacterRecord,
        now: i64,
        guild: (u32, u32),
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.prepare_session_command(expected, |snapshot, row| {
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let context = crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            let plan = crate::completion_projection::plan(snapshot, row, now, &context)?;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })
    }

    pub fn prepare_social_blocks(
        &self,
        expected: &CharacterRecord,
        context: &crate::tutorial_bootstrap::TutorialBootstrapContext<'_>,
        guild: (u32, u32),
    ) -> Result<
        (
            PreparedSessionCommand,
            Option<crate::tutorial_bootstrap::TutorialRuntime>,
        ),
        StoreError,
    > {
        let mut runtime = None;
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let mut packets = vec![EntryPacket {
                class: 1,
                opcode: 120,
                body: crate::social_state::block_list_body(
                    &snapshot.globals,
                    &snapshot.account.id,
                )?,
                compressed: false,
            }];
            let Some(plan) = crate::tutorial_bootstrap::plan_bootstrap(row, context)? else {
                return Ok((snapshot.globals.clone(), row.clone(), packets));
            };
            let profile =
                crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, context.now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let actor = crate::entry_actor::ActorContext {
                region: context.region,
                channel: context.channel,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: context.legacy_room,
                black_diamond: false,
                skill_contract: premium.skill_contract(context.now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            packets.extend(plan.before_profile);
            packets.extend(crate::dungeon_entry::profile(
                snapshot,
                &plan.character,
                &actor,
                context.now,
                plan.route.dungeon,
                plan.permission5,
            )?);
            packets.extend(plan.after_profile);
            runtime = Some(plan.runtime);
            Ok((snapshot.globals.clone(), plan.character, packets))
        })?;
        Ok((prepared, runtime))
    }

    pub fn prepare_tutorial_flags(
        &self,
        expected: &CharacterRecord,
        body: &[u8],
        now: i64,
        context: &crate::tutorial_flags::TutorialContext<'_>,
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.prepare_session_command(expected, |snapshot, row| {
            let mut plan =
                crate::tutorial_flags::plan143(snapshot, Some(row), body, now, *context)?;
            let character = plan.character.ok_or(StoreError::InvalidRecord)?;
            // The source keeps shared fixed materials in its transient role
            // view. SQL stores only their account pool. Rebuild the full bag
            // from that same owner snapshot when the 7115 receipt publishes it.
            for packet in &mut plan.packets {
                if packet.class == 0 && packet.opcode == 13 && packet.body.first() == Some(&0) {
                    packet.body = crate::inventory::main_bag_body(snapshot, &character, now)?;
                }
            }
            Ok((plan.globals, character, plan.packets))
        })
    }

    /// Lock the owner ledger before planning a session write. No response may
    /// leave the caller until the character and world commit has succeeded.
    pub(crate) fn prepare_session_command<F>(
        &self,
        expected: &CharacterRecord,
        plan: F,
    ) -> Result<PreparedSessionCommand, StoreError>
    where
        F: FnOnce(
            &NativeAccountSnapshot,
            &CharacterRecord,
        ) -> Result<(Value, CharacterRecord, Vec<EntryPacket>), StoreError>,
    {
        self.prepare_session_command_inner(expected, false, |snapshot, row, _| {
            let (globals, character, packets) = plan(snapshot, row)?;
            Ok(SessionMutation {
                globals,
                character,
                packets,
                mailbox: None,
            })
        })
    }

    fn prepare_session_command_inner<F>(
        &self,
        expected: &CharacterRecord,
        with_mailbox: bool,
        plan: F,
    ) -> Result<PreparedSessionCommand, StoreError>
    where
        F: FnOnce(
            &NativeAccountSnapshot,
            &CharacterRecord,
            Option<&Value>,
        ) -> Result<SessionMutation, StoreError>,
    {
        // Explicit staged runtime is not yet ready. A programmatic staged
        // store must not plan or start a session mutation as legacy.
        self.launch_config()
            .require_live_startup_ready()
            .map_err(|_| StoreError::InvalidRecord)?;
        let invalid = || StoreError::InvalidRecord;
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let stored_mailbox: Option<(i64, String)> = if with_mailbox {
            tx.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE")
                .map_err(|_|StoreError::Unavailable)?
        } else {
            None
        };
        if stored_mailbox
            .as_ref()
            .is_some_and(|(revision, _)| *revision < 0)
        {
            return Err(invalid());
        }
        let prior_mailbox: Option<Value> = stored_mailbox
            .as_ref()
            .map(|(_, raw)| serde_json::from_str(raw).map_err(|_| invalid()))
            .transpose()?;
        let raw_account: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&expected.account_id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let account: AccountRecord = serde_json::from_str(&raw_account).map_err(|_| invalid())?;
        if revision < 0 || account.id != expected.account_id {
            return Err(invalid());
        }
        let globals: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        let mut characters = roles::read_roles(&mut tx)?;
        characters.retain(|row| row.account_id == account.id);
        characters.sort_by_key(|row| (row.slot, row.id));
        let index = characters
            .iter()
            .position(|row| row.id == expected.id)
            .ok_or_else(invalid)?;
        if characters[index] != *expected {
            return Err(StoreError::RevisionConflict);
        }
        let raw_character: String = tx.exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:account",
            params!{"id"=>expected.id,"account"=>&expected.account_id},
        ).map_err(|_| StoreError::Unavailable)?.ok_or_else(invalid)?;
        let mut snapshot = NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters,
        };
        let SessionMutation {
            globals,
            character,
            packets,
            mailbox,
        } = plan(&snapshot, expected, prior_mailbox.as_ref())?;
        if !globals.is_object()
            || character.id != expected.id
            || character.account_id != expected.account_id
            || character.slot != expected.slot
        {
            return Err(invalid());
        }
        if !with_mailbox && mailbox.is_some() {
            return Err(invalid());
        }
        crate::legacy_fixed::preserve_globals(&snapshot.globals, &globals)?;
        crate::legacy_fixed::preserve_row(&snapshot.globals, expected, &character)?;
        let mailbox_changed = mailbox != prior_mailbox;
        let changed = globals != snapshot.globals || character != *expected || mailbox_changed;
        if changed {
            if mailbox_changed {
                let payload =
                    crate::source_state_json::state(mailbox.as_ref().ok_or_else(invalid)?)?;
                match stored_mailbox.as_ref() {
                    Some((revision,_)) => {
                        tx.exec_drop("UPDATE cn100_documents SET revision=:next,payload=:payload WHERE document_key='auction-mailbox' AND revision=:old",
                            params!{"next"=>revision.checked_add(1).ok_or_else(invalid)?,"payload"=>&payload,"old"=>revision})
                            .map_err(|_|StoreError::Unavailable)?;
                        if tx.affected_rows()!=1 { return Err(StoreError::RevisionConflict); }
                    }
                    None => tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                        params!{"payload"=>&payload}).map_err(|_|StoreError::Unavailable)?,
                }
            }
            if character != *expected {
                tx.exec_drop(
                    "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:account AND snapshot_json=:old",
                    params!{"row"=>serde_json::to_string(&character).map_err(|_|invalid())?,"id"=>character.id,"account"=>&character.account_id,"old"=>raw_character},
                ).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
            let next = revision.checked_add(1).ok_or_else(invalid)?;
            tx.exec_drop(
                "UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
                params!{"next"=>next,"globals"=>globals.to_string(),"old"=>revision},
            ).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
            snapshot.revision = next;
        }
        snapshot.globals = globals;
        snapshot.characters[index] = character.clone();
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(PreparedSessionCommand {
            snapshot,
            character,
            packets,
        })
    }
}

#[cfg(test)]
mod synthetic_exit_persistence_test {
    use super::*;
    use crate::store::NativeMysqlConfig;
    use serde_json::json;
    use std::{
        collections::BTreeMap,
        env,
        net::{Ipv4Addr, SocketAddr},
    };

    pub(super) fn isolated_config() -> NativeMysqlConfig {
        let port = env::var("SYNTHETIC_STORE_PORT")
            .expect("isolated store port")
            .parse::<u16>()
            .expect("valid isolated store port");
        let database = env::var("SYNTHETIC_STORE_DATABASE").expect("isolated store database");
        let username = env::var("SYNTHETIC_STORE_USERNAME").expect("isolated store username");
        let password = env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated store password");
        NativeMysqlConfig::local(
            SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            &database,
            &username,
            password,
        )
        .expect("valid isolated store config")
    }

    pub(super) fn seed_pair(sql: &mut mysql::Conn, owner: &str, id: u16) {
        let account = AccountRecord {
            id: owner.into(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        };
        let row = CharacterRecord {
            id,
            account_id: owner.into(),
            slot: 0,
            name: format!("Synthetic{id}"),
            level: 1,
            job: 0,
            state_json: r#"{ "synthetic_stage": 0 }"#.into(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        sql.exec_drop(
            "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:payload)",
            params! {
                "id" => owner,
                "ordinal" => id,
                "payload" => serde_json::to_string(&account).unwrap(),
            },
        )
        .unwrap_or_else(|_| panic!("isolated account fixture insert failed"));
        sql.exec_drop(
            "INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:payload)",
            params! {
                "id" => id,
                "owner" => owner,
                "slot" => 0,
                "name" => &row.name,
                "ordinal" => id,
                "payload" => serde_json::to_string(&row).unwrap(),
            },
        )
        .unwrap_or_else(|_| panic!("isolated character fixture insert failed"));
    }

    #[test]
    #[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
    fn synthetic_exit_row_cas_and_independent_commit_recovery() {
        let store = NativeMysqlStore::initialize_empty(isolated_config()).unwrap();
        let mut sql = NativeMysqlStore::connection(&isolated_config()).unwrap();
        seed_pair(&mut sql, "synthetic-a", 1);
        seed_pair(&mut sql, "synthetic-b", 2);

        let other = NativeMysqlStore::open(isolated_config()).unwrap();
        let initial_a = store.account_snapshot("synthetic-a").unwrap();
        let initial_b = other.account_snapshot("synthetic-b").unwrap();
        let first_mail = json!({"Mails": [], "NextId": 1, "SyntheticMetadata": "unchanged"});
        let empty_mail = store.load_journey_document().unwrap();
        let mail = store
            .save_ordinary3_mail_document(&empty_mail, first_mail.clone())
            .unwrap();
        assert_eq!(mail.revision, 1);
        assert_eq!(store.world_revision().unwrap(), 0);

        let mut first = initial_a.characters[0].clone();
        first.state_json = r#"{ "synthetic_stage": 1 }"#.into();
        let first_step = store
            .commit_exit_character(&initial_a.characters[0], &first)
            .unwrap();
        assert_eq!(first_step.snapshot.revision, 1);
        assert_eq!(first_step.character, first);
        assert!(first_step.packets.is_empty());

        let mut second_owner = initial_b.characters[0].clone();
        second_owner.state_json = r#"{ "synthetic_stage": 8 }"#.into();
        let second_owner_step = other
            .commit_exit_character(&initial_b.characters[0], &second_owner)
            .unwrap();
        assert_eq!(second_owner_step.snapshot.revision, 2);
        assert_eq!(second_owner_step.character, second_owner);

        let mut second = first.clone();
        second.state_json = r#"{ "synthetic_stage": 2 }"#.into();
        let mut different_raw = first.clone();
        different_raw.state_json = json!({"synthetic_stage": 1}).to_string();
        assert!(matches!(
            store.commit_exit_character(&different_raw, &second),
            Err(StoreError::RevisionConflict)
        ));
        assert!(matches!(
            store.commit_exit_character(&initial_a.characters[0], &second),
            Err(StoreError::RevisionConflict)
        ));
        let mut invalid_candidate = second.clone();
        invalid_candidate.account_id = "synthetic-b".into();
        assert!(matches!(
            store.commit_exit_character(&first, &invalid_candidate),
            Err(StoreError::InvalidRecord)
        ));
        let mut invalid_slot = second.clone();
        invalid_slot.slot = 1;
        assert!(matches!(
            store.commit_exit_character(&first, &invalid_slot),
            Err(StoreError::InvalidRecord)
        ));

        sql.query_drop(
            "ALTER TABLE cn100_world ADD CONSTRAINT synthetic_exit_revision_fault CHECK (revision < 3)",
        )
        .unwrap_or_else(|_| panic!("isolated exit fault setup failed"));
        assert!(matches!(
            store.commit_exit_character(&first, &second),
            Err(StoreError::Unavailable)
        ));
        let retained_a = other.account_snapshot("synthetic-a").unwrap();
        let retained_b = store.account_snapshot("synthetic-b").unwrap();
        assert_eq!(retained_a.revision, 2);
        assert_eq!(retained_a.characters, vec![first.clone()]);
        assert_eq!(retained_b.characters, vec![second_owner.clone()]);
        let retained_mail = store.load_journey_document().unwrap();
        assert_eq!(retained_mail.revision, 1);
        assert_eq!(retained_mail.document.as_ref(), Some(&first_mail));
        sql.query_drop("ALTER TABLE cn100_world DROP CHECK synthetic_exit_revision_fault")
            .unwrap_or_else(|_| panic!("isolated exit fault cleanup failed"));
        drop(sql);

        let second_step = store.commit_exit_character(&first, &second).unwrap();
        assert_eq!(second_step.snapshot.revision, 3);
        assert_eq!(second_step.character, second);
        let unchanged = other.commit_exit_character(&second, &second).unwrap();
        assert_eq!(unchanged.snapshot.revision, 3);
        assert!(unchanged.packets.is_empty());

        let reopened = NativeMysqlStore::open(isolated_config()).unwrap();
        let durable_a = reopened.account_snapshot("synthetic-a").unwrap();
        let durable_b = reopened.account_snapshot("synthetic-b").unwrap();
        let durable_mail = reopened.load_journey_document().unwrap();
        assert_eq!(durable_a.revision, 3);
        assert_eq!(durable_b.revision, 3);
        assert_eq!(durable_a.characters, vec![second]);
        assert_eq!(durable_b.characters, vec![second_owner]);
        assert_eq!(durable_mail.revision, 1);
        assert_eq!(durable_mail.document.as_ref(), Some(&first_mail));
    }
}

#[cfg(test)]
mod synthetic_life_rejection_test {
    use super::{
        NativeMysqlStore, StoreError,
        synthetic_exit_persistence_test::{isolated_config, seed_pair},
    };
    use crate::{
        revival_refill::{self, Context},
        room_loading::RoomRuntime,
    };
    use serde_json::json;

    #[test]
    #[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
    fn synthetic_life_rejection_preserves_role_and_runtime() {
        let store = NativeMysqlStore::initialize_empty(isolated_config()).unwrap();
        let mut sql = NativeMysqlStore::connection(&isolated_config()).unwrap();
        seed_pair(&mut sql, "synthetic-owner", 1);
        drop(sql);

        let before = store.account_snapshot("synthetic-owner").unwrap();
        let row = before.characters[0].clone();
        assert_eq!(before.revision, 0);
        let before_document = store.load_journey_document().unwrap();

        // This is an existing registered ordinary runtime, never a new admission.
        let runtime = RoomRuntime {
            dungeon_id: 3,
            phase: "Dungeon".to_owned(),
            ..RoomRuntime::default()
        };
        let mut dead = runtime.clone();
        dead.player_dead = true;
        let mut settled = dead.clone();
        settled.settlement_started = true;
        let mut town = dead.clone();
        town.phase = "Town".to_owned();

        // Only malformed empty inputs; do not construct a valid life action.
        for state in [runtime.clone(), dead, settled, town] {
            for operation in [40, 41] {
                let (prepared, after) = store
                    .prepare_tutorial_life(&row, &state, operation, &[], 0)
                    .unwrap();
                assert_eq!(prepared.snapshot.revision, 0);
                assert_eq!(prepared.character, row);
                assert_eq!(after, state);
            }
        }

        for (selected, owner, phase) in [
            (Some(&row), false, "Dungeon"),
            (Some(&row), true, "CharacterList"),
            (None, true, "Town"),
            (Some(&row), true, "Town"),
        ] {
            let outcome = revival_refill::execute(
                &store,
                selected,
                &[],
                &Context {
                    current_owner: owner,
                    phase,
                    now: 0,
                    retained_snapshot: Some(&before),
                    fixed_revision: None,
                },
            )
            .unwrap();
            assert!(outcome.prepared.is_none());
        }

        let mut stale = row.clone();
        stale.state_json = json!({"synthetic_stage": 0}).to_string();
        assert!(matches!(
            store.prepare_tutorial_life(&stale, &runtime, 41, &[], 0),
            Err(StoreError::RevisionConflict)
        ));

        let reopened = NativeMysqlStore::open(isolated_config()).unwrap();
        let durable = reopened.account_snapshot(&row.account_id).unwrap();
        let durable_document = reopened.load_journey_document().unwrap();
        assert_eq!(durable.revision, 0);
        assert_eq!(durable.characters, before.characters);
        assert_eq!(durable.globals, before.globals);
        assert_eq!(durable_document.revision, before_document.revision);
        assert_eq!(durable_document.document, before_document.document);
    }
}

#[path = "ordinary_party_entry.rs"]
mod ordinary_party_entry;
