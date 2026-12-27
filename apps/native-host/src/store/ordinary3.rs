//! Each method is exactly one original store boundary. The service publishes
//! N38 before calling experience, then publishes N37 before calling wear.
use super::{
    CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
    PreparedSessionCommand, StoreError,
};
use crate::{town_entry::EntryPacket, tutorial_combat::CombatEntropy};
use serde_json::Value;

impl NativeMysqlStore {
    pub fn save_ordinary3_experience(
        &self,
        expected: &NativeAccountSnapshot,
        candidate: &CharacterRecord,
        globals: &Value,
        attempted: bool,
    ) -> Result<PreparedSessionCommand, StoreError> {
        // AddExp's direct SaveRosterRow does not prune skill switches. Capped
        // credit always performs its source SaveFile when its amount is >0.
        self.save_native_world_stage(expected, candidate, globals, attempted)
    }

    pub fn save_ordinary3_wear(
        &self,
        expected: &NativeAccountSnapshot,
        row: &CharacterRecord,
        entropy: CombatEntropy,
        now: i64,
    ) -> Result<(PreparedSessionCommand, Vec<EntryPacket>), StoreError> {
        let positive = expected.globals["AccountFixedMaterials"][&row.account_id]["Counts"]
            .as_array()
            .is_some_and(|counts| counts.iter().any(|v| v.as_i64().is_some_and(|n| n > 0)));
        // With a zero pool Source leaves the raw StateJson untouched. In
        // particular an escaped skill_switch key must retain its literal-key
        // Has=false gate when CommitCharacterState decides whether to prune.
        let view = if positive {
            crate::inventory::runtime_row(expected, row, now)?
        } else {
            row.clone()
        };
        let (after, packets) = crate::tutorial_combat::combat_wear(&view, entropy, now)?;
        if packets.is_empty() {
            return Ok((
                self.save_native_world_stage(expected, row, &expected.globals, false)?,
                packets,
            ));
        }
        let candidate =
            crate::ordinary3_pickup::commit_candidate(expected, row, after.state()?, now)?;
        Ok((
            self.save_native_world_stage(expected, &candidate, &expected.globals, true)?,
            packets,
        ))
    }

    pub fn save_ordinary3_pickup(
        &self,
        expected: &NativeAccountSnapshot,
        candidate: &CharacterRecord,
        globals: &Value,
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.save_native_world_stage(expected, candidate, globals, true)
    }

    pub fn save_ordinary3_mail_document(
        &self,
        expected: &JourneyDocument,
        document: Value,
    ) -> Result<JourneyDocument, StoreError> {
        self.commit_auction_document(expected, document)
    }

    pub fn save_ordinary3_mail_marker(
        &self,
        expected: &NativeAccountSnapshot,
        row: &CharacterRecord,
        candidate: &CharacterRecord,
        now: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        // MarkLevel100HighestMailSent enters CommitCharacterState, unlike XP.
        let candidate =
            crate::ordinary3_pickup::commit_candidate(expected, row, candidate.state()?, now)?;
        self.save_native_world_stage(expected, &candidate, &expected.globals, true)
    }

    pub fn save_ordinary3_adventure(
        &self,
        expected: &NativeAccountSnapshot,
        row: &CharacterRecord,
        globals: &Value,
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.save_native_world_stage(expected, row, globals, globals != &expected.globals)
    }
}
