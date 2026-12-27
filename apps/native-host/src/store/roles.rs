use super::{NativeMysqlStore, StoreError};
use dof100_domain::{
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_fresh_role::plan_native_fresh_role,
};
use mysql::{TxOpts, params, prelude::Queryable};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CharacterRecord {
    pub id: u16,
    pub account_id: String,
    pub slot: u16,
    pub name: String,
    pub level: u8,
    pub job: u8,
    pub state_json: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub favorite_slot: u8,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
fn is_zero(value: &u8) -> bool {
    *value == 0
}

impl CharacterRecord {
    /// Original GetExp projects at least the row level's cumulative threshold
    /// without rewriting an old saved experience value during a read.
    pub fn effective_experience(&self) -> Result<u64, StoreError> {
        let saved = self
            .state()?
            .get("exp")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let minimum = dof100_domain::native_level_progression::experience_for_level(self.level)
            .map_err(|_| StoreError::InvalidRecord)?;
        Ok(saved.max(minimum))
    }
    pub fn state(&self) -> Result<Value, StoreError> {
        let state: Value =
            serde_json::from_str(&self.state_json).map_err(|_| StoreError::InvalidRecord)?;
        if !state.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        Ok(state)
    }
}

type SqlRole = (u16, String, u16, String, String);
pub(super) fn read_roles<Q: Queryable>(sql: &mut Q) -> Result<Vec<CharacterRecord>, StoreError> {
    let rows: Vec<SqlRole> = sql.query(
        "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"
    ).map_err(|_| StoreError::Unavailable)?;
    rows.into_iter()
        .map(|(id, owner, slot, name, raw)| {
            let row: CharacterRecord =
                serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
            if id == 0
                || row.id != id
                || row.account_id != owner
                || row.slot != slot
                || row.name != name
                || row.job > 15
                || row.level == 0
            {
                return Err(StoreError::InvalidRecord);
            }
            row.state()?;
            Ok(row)
        })
        .collect()
}

fn profile() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)
}
fn name_taken(rows: &[CharacterRecord], name: &str, now: i64) -> Result<bool, StoreError> {
    let codec = profile()?;
    for row in rows {
        if codec
            .ordinal_ignore_case_equal(&row.name, name)
            .map_err(|_| StoreError::InvalidRecord)?
        {
            return Ok(true);
        }
        let state = row.state()?;
        if let Some(reserved) = state
            .get("character_rename")
            .and_then(|v| v.get("Reserved"))
        {
            for (old, expiry) in reserved.as_object().ok_or(StoreError::InvalidRecord)? {
                if expiry.as_i64().ok_or(StoreError::InvalidRecord)? > now
                    && codec
                        .ordinal_ignore_case_equal(old, name)
                        .map_err(|_| StoreError::InvalidRecord)?
                {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

impl NativeMysqlStore {
    /// SQL slot order is the C# list order. Persistent IDs are never display indices.
    pub fn characters(&self, account: &str) -> Result<Vec<CharacterRecord>, StoreError> {
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut rows = read_roles(&mut sql)?;
        rows.retain(|row| row.account_id == account);
        rows.sort_by_key(|row| row.slot);
        Ok(rows)
    }

    pub fn character_name_available(
        &self,
        name: &NativeEncodedRoleName,
        now: i64,
    ) -> Result<bool, StoreError> {
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        Ok(!name_taken(&read_roles(&mut sql)?, name.decoded(), now)?)
    }

    /// Allocate and publish one actual C# record in the same world-locked transaction.
    /// The first free physical slot, name reservation, live IDs and account wallet
    /// are all read again under that lock, never trusted from a prior list packet.
    pub fn create_character(
        &self,
        account: &str,
        name: &NativeEncodedRoleName,
        job: u8,
        raw_branch: u8,
        configured_slots: u16,
        now: i64,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        if configured_slots == 0 || configured_slots > 50 {
            return Err(StoreError::InvalidConfig);
        }
        let Ok(plan) = plan_native_fresh_role(job, raw_branch, now) else {
            return Ok(None);
        };
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, globals): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let owner: Option<String> = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>account},
            )
            .map_err(|_| StoreError::Unavailable)?;
        let Some(owner) = owner else { return Ok(None) };
        let owner: super::AccountRecord =
            serde_json::from_str(&owner).map_err(|_| StoreError::InvalidRecord)?;
        if owner.id != account {
            return Err(StoreError::InvalidRecord);
        }
        let rows = read_roles(&mut tx)?;
        let Some(slot) = (0..configured_slots).find(|slot| {
            !rows
                .iter()
                .any(|r| r.account_id == account && r.slot == *slot)
        }) else {
            return Ok(None);
        };
        if name_taken(&rows, name.decoded(), now)? {
            return Ok(None);
        }
        let mut globals: Value =
            serde_json::from_str(&globals).map_err(|_| StoreError::InvalidRecord)?;
        let prior_globals = globals.clone();
        let map = globals.as_object_mut().ok_or(StoreError::InvalidRecord)?;
        let highest = rows.iter().map(|r| i64::from(r.id)).max().unwrap_or(0);
        let next = map
            .get("NextCharId")
            .map_or(Some(1), Value::as_i64)
            .ok_or(StoreError::InvalidRecord)?;
        let id = next.max(1).max(highest + 1);
        if id > i64::from(u16::MAX) {
            return Ok(None);
        }
        let wallets = map
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        // C# prepares missing wallets from roles in the durable baseline. A
        // brand-new account without roles does not acquire an invented wallet
        // entry until a later commit observes that first durable role.
        for existing in &rows {
            if !wallets.contains_key(&existing.account_id) {
                let sum = rows
                    .iter()
                    .filter(|r| r.account_id == existing.account_id)
                    .try_fold(0i64, |sum, r| {
                        let state = r.state()?;
                        let balance = state
                            .get("cera")
                            .and_then(Value::as_i64)
                            .ok_or(StoreError::InvalidRecord)?;
                        if balance < 0 {
                            return Err(StoreError::InvalidRecord);
                        }
                        sum.checked_add(balance).ok_or(StoreError::InvalidRecord)
                    })?;
                wallets.insert(
                    existing.account_id.clone(),
                    json!(sum.min(i64::from(i32::MAX))),
                );
            }
        }
        let wallet = wallets
            .get(account)
            .map_or(Some(0), Value::as_i64)
            .ok_or(StoreError::InvalidRecord)?;
        if !(0..=i64::from(i32::MAX)).contains(&wallet) {
            return Err(StoreError::InvalidRecord);
        }
        let location = plan.location();
        let skills: Vec<_> = plan
            .career()
            .skills()
            .iter()
            .map(|s| json!([s.id, s.rank, s.slot]))
            .collect();
        let equipment: Vec<_> = plan
            .starter_equipment()
            .rows()
            .iter()
            .map(|r| json!([r.metadata.slot.internal_slot(), r.metadata.template]))
            .collect();
        let state = json!({
            "job":job,"grow_type":plan.career().branch(),"level":1,
            "town_id":location.town(),"area_id":location.area(),"pos_x":location.x(),"pos_y":location.y(),
            "exp":0,"gold":0,"cera":wallet,"fatigue":156,"fatigue_day":fatigue_day(plan.fatigue_day().ordinal()),
            "tutorial_finished":false,"accepted_quests":[],"completed_quests":[],"skills":skills,"sp_spent":0,
            "equipment":equipment,"inventory":[],"avatar_inventory":[],"inventory_expansion_stage":0,
            "personal_cargo_expansion_stage":0,"created":now
        });
        let row = CharacterRecord {
            id: id as u16,
            account_id: account.to_owned(),
            slot,
            name: name.decoded().to_owned(),
            level: 1,
            job,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        map.insert("NextCharId".to_owned(), json!(id + 1));
        crate::legacy_fixed::preserve_globals(&prior_globals, &globals)?;
        let ordinal: Option<i32> = tx
            .query_first("SELECT COALESCE(MAX(ordinal_value),-1)+1 FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?;
        tx.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:snapshot)",
            params!{"id"=>row.id,"account"=>account,"slot"=>slot,"name"=>&row.name,"ordinal"=>ordinal.ok_or(StoreError::InvalidRecord)?,"snapshot"=>serde_json::to_string(&row).map_err(|_|StoreError::InvalidRecord)?})
            .map_err(|_|StoreError::Unavailable)?;
        tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
            params!{"next"=>revision.checked_add(1).ok_or(StoreError::InvalidRecord)?,"old"=>revision,"globals"=>globals.to_string()})
            .map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(Some(row))
    }
}

pub(crate) fn fatigue_day(day: i64) -> String {
    // Gregorian civil date, with ordinal zero at 1970-01-01; the caller has
    // already applied the original China 06:00 boundary in FatigueDay.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}{month:02}{date:02}")
}

/// Result of the original roster-only compare-and-swap. A valid no-op
/// refreshes only the connection's expected roster; it writes no storage.
pub(crate) enum CharacterOrderOutcome {
    Applied(super::NativeAccountSnapshot),
    Rejected,
}

impl NativeMysqlStore {
    pub(crate) fn change_character_order(
        &self,
        owner: &str,
        expected: &[CharacterRecord],
        request: crate::character_order::OrderRequest,
    ) -> Result<CharacterOrderOutcome, StoreError> {
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw_globals): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let Some(raw_account): Option<String> = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:owner",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?
        else {
            return Ok(CharacterOrderOutcome::Rejected);
        };
        let account: super::AccountRecord =
            serde_json::from_str(&raw_account).map_err(|_| StoreError::InvalidRecord)?;
        if account.id != owner {
            return Err(StoreError::InvalidRecord);
        }
        let all_roles = read_roles(&mut tx)?;
        let mut current: Vec<_> = all_roles
            .iter()
            .filter(|row| row.account_id == owner)
            .cloned()
            .collect();
        current.sort_by_key(|row| row.slot);
        if current.as_slice() != expected {
            return Ok(CharacterOrderOutcome::Rejected);
        }
        let Some(planned) = crate::character_order::plan(&current, request) else {
            return Ok(CharacterOrderOutcome::Rejected);
        };
        let mut globals: Value =
            serde_json::from_str(&raw_globals).map_err(|_| StoreError::InvalidRecord)?;
        if current == planned {
            return Ok(CharacterOrderOutcome::Applied(
                super::NativeAccountSnapshot {
                    revision,
                    account,
                    characters: planned,
                    globals,
                },
            ));
        }
        // The source's PrepareMissingAccountCera runs on an actual SaveFile,
        // even for a pure placement. The witnessed fresh-account case has
        // an absent ledger and every existing role at exactly 0 Cera. Only
        // initialize that zero, in this same world-locked transaction. Never
        // sum a legacy nonzero archive or rewrite any role mirror here.
        let wallets = globals
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        let mut missing = std::collections::BTreeSet::new();
        for row in &all_roles {
            let cera = row
                .state()?
                .get("cera")
                .and_then(Value::as_i64)
                .ok_or(StoreError::InvalidRecord)?;
            if let Some(balance) = wallets.get(&row.account_id) {
                if balance.as_i64() != Some(cera) || !(0..=i64::from(i32::MAX)).contains(&cera) {
                    return Err(StoreError::InvalidRecord);
                }
            } else if cera == 0 {
                missing.insert(row.account_id.clone());
            } else {
                return Err(StoreError::InvalidRecord);
            }
        }
        let wallets_changed = !missing.is_empty();
        for account in missing {
            wallets.insert(account, json!(0));
        }
        // Source MySqlNativeStorage first deletes only roles whose physical
        // slot changes, then reinserts them with their exact existing ordinal.
        // This is one transaction under the world revision guard. Preserve
        // every unknown/raw field in snapshot_json except the explicit order fields.
        let mut staged = Vec::new();
        for next in &planned {
            let old = current
                .iter()
                .find(|row| row.id == next.id)
                .ok_or(StoreError::InvalidRecord)?;
            if next == old {
                continue;
            }
            let (ordinal, raw): (i64,String) = tx.exec_first(
                "SELECT ordinal_value,snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:owner",
                params!{"id"=>old.id,"owner"=>owner},
            ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
            let mut value: Value =
                serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
            let object = value.as_object_mut().ok_or(StoreError::InvalidRecord)?;
            object.insert("Slot".to_owned(), json!(next.slot));
            if next.favorite_slot == 0 {
                object.remove("FavoriteSlot");
            } else {
                object.insert("FavoriteSlot".to_owned(), json!(next.favorite_slot));
            }
            let verify: CharacterRecord =
                serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord)?;
            if verify != *next {
                return Err(StoreError::InvalidRecord);
            }
            staged.push((old, next, ordinal, value.to_string()));
        }
        staged.sort_by_key(|(_, _, ordinal, _)| *ordinal);
        for (old, next, _, _) in &staged {
            if old.slot != next.slot {
                tx.exec_drop(
                    "DELETE FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND slot_value=:slot",
                    params!{"id"=>old.id,"owner"=>owner,"slot"=>old.slot},
                ).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        for (old, next, ordinal, raw) in &staged {
            if old.slot != next.slot {
                tx.exec_drop(
                    "INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:raw)",
                    params!{"id"=>next.id,"owner"=>owner,"slot"=>next.slot,"name"=>&next.name,"ordinal"=>ordinal,"raw"=>raw},
                ).map_err(|_|StoreError::Unavailable)?;
            } else {
                tx.exec_drop(
                    "UPDATE cn100_characters SET snapshot_json=:raw WHERE character_id=:id AND account_id=:owner AND slot_value=:slot",
                    params!{"id"=>next.id,"owner"=>owner,"slot"=>next.slot,"raw"=>raw},
                ).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        let next_revision = revision.checked_add(1).ok_or(StoreError::Unavailable)?;
        if wallets_changed {
            tx.exec_drop(
                "UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
                params!{"next"=>next_revision,"old"=>revision,"globals"=>globals.to_string()},
            ).map_err(|_|StoreError::Unavailable)?;
        } else {
            tx.exec_drop(
                "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old",
                params! {"next"=>next_revision,"old"=>revision},
            )
            .map_err(|_| StoreError::Unavailable)?;
        }
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(CharacterOrderOutcome::Applied(
            super::NativeAccountSnapshot {
                revision: next_revision,
                account,
                characters: planned,
                globals,
            },
        ))
    }
}
