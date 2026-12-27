//! One original C4 save, including physical sibling serialization. The caller
//! recomputes the next stage after the actual result and publishes its packets
//! at the source boundary. No complete C4 transaction is created here.
use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use crate::selection_switch::SelectionStagePlan;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

pub struct PreparedSelectionStage {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub attempted: bool,
    /// Includes unselected or foreign-owner rows whose positive fixed pool
    /// causes Source FixedMaterialStorage to normalize physical JSON.
    pub serialized_rows: Vec<u16>,
}

fn physical_fixed_row(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<CharacterRecord, StoreError> {
    if snapshot
        .globals
        .get("AccountFixedMaterialBlocks")
        .and_then(|v| v.get(&row.account_id))
        .is_some()
    {
        return Ok(row.clone());
    }
    let Some(pool) = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&row.account_id))
    else {
        return Ok(row.clone());
    };
    // Validates the exact physical fixed-cell/attribute boundary while keeping
    // unrelated legacy rows verbatim. It never prunes an unselected switch.
    crate::selection_switch::commit_view(snapshot, row)?;
    let positive = pool["Counts"]
        .as_array()
        .ok_or(StoreError::InvalidRecord)?
        .iter()
        .any(|v| v.as_i64().is_some_and(|n| n > 0));
    if !positive {
        return Ok(row.clone());
    }
    let mut state = row.state()?;
    if !state.get("inventory").is_none_or(Value::is_null) {
        // Already canonical physical arrays survive Source's transient insert
        // and strip unchanged. Preserve their raw JSON to avoid extra UPDATEs.
        return Ok(row.clone());
    }
    state["inventory"] = serde_json::json!([]);
    let mut physical = row.clone();
    physical.state_json = state.to_string();
    Ok(physical)
}

impl NativeMysqlStore {
    /// A declined/non-attempted source mutator does not even open SQL. Every
    /// actual SaveFile advances world revision, even when its value is equal.
    pub fn save_selection_stage(
        &self,
        expected: &NativeAccountSnapshot,
        plan: &SelectionStagePlan,
    ) -> Result<PreparedSelectionStage, StoreError> {
        if expected.account.id != plan.before.account_id
            || plan.next.id != plan.before.id
            || plan.next.account_id != plan.before.account_id
            || plan.next.slot != plan.before.slot
            || !expected.characters.iter().any(|row| row == &plan.before)
        {
            return Err(StoreError::InvalidRecord);
        }
        if !plan.attempted {
            if plan.next != plan.before {
                return Err(StoreError::InvalidRecord);
            }
            return Ok(PreparedSelectionStage {
                snapshot: expected.clone(),
                character: plan.before.clone(),
                attempted: false,
                serialized_rows: Vec::new(),
            });
        }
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
            .ok_or(StoreError::InvalidRecord)?;
        let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if revision != expected.revision || globals != expected.globals {
            return Err(StoreError::RevisionConflict);
        }
        let account_raw: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:owner",
                params! {"owner"=>&expected.account.id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let account: AccountRecord =
            serde_json::from_str(&account_raw).map_err(|_| StoreError::InvalidRecord)?;
        if serde_json::to_value(&account).map_err(|_| StoreError::InvalidRecord)?
            != serde_json::to_value(&expected.account).map_err(|_| StoreError::InvalidRecord)?
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = roles::read_roles(&mut tx)?;
        if !before.iter().any(|row| row == &plan.before) {
            return Err(StoreError::RevisionConflict);
        }
        let mut after = before.clone();
        let mut serialized_rows = Vec::new();
        for row in &mut after {
            let previous = row.clone();
            if row.id == plan.before.id {
                *row = plan.next.clone();
            }
            *row = physical_fixed_row(expected, row)?;
            if *row != previous {
                let raw_before: String = tx
                    .exec_first(
                        "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
                        params! {"id"=>row.id},
                    )
                    .map_err(|_| StoreError::Unavailable)?
                    .ok_or(StoreError::InvalidRecord)?;
                tx.exec_drop("UPDATE cn100_characters SET character_name=:name,snapshot_json=:row WHERE character_id=:id AND account_id=:owner AND snapshot_json=:old",
                    params!{"name"=>&row.name,"row"=>serde_json::to_string(&row).map_err(|_|StoreError::InvalidRecord)?,"id"=>row.id,"owner"=>&row.account_id,"old"=>raw_before}).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
                serialized_rows.push(row.id);
            }
        }
        let next = revision.checked_add(1).ok_or(StoreError::InvalidRecord)?;
        tx.exec_drop(
            "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old",
            params! {"next"=>next,"old"=>revision},
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut characters: Vec<_> = after
            .into_iter()
            .filter(|r| r.account_id == account.id)
            .collect();
        characters.sort_by_key(|r| (r.slot, r.id));
        let character = characters
            .iter()
            .find(|r| r.id == plan.before.id)
            .cloned()
            .ok_or(StoreError::InvalidRecord)?;
        Ok(PreparedSelectionStage {
            snapshot: NativeAccountSnapshot {
                revision: next,
                globals,
                account,
                characters,
            },
            character,
            attempted: true,
            serialized_rows,
        })
    }
}
