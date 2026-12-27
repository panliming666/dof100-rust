use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use crate::{
    adventure::NativeAdventureProfile,
    adventure_account::{account_challenges, normalized_account},
    arad_catalog::AradCatalog,
    arad_packets::{AradNotification, AradOverview},
    arad_progress::{advance_campaign, rollover_gabriel},
    arad_roster::synchronize_owned,
    arad_state::AradAccountState,
};
use dof100_domain::FatigueDay;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

pub struct PreparedAradOverview {
    pub snapshot: NativeAccountSnapshot,
    pub state: AradAccountState,
    /// Notifications were built before commit but become visible only after it.
    pub notifications: Vec<AradNotification>,
}
impl NativeMysqlStore {
    /// Original C1395 overview path. Ownership and current character state are
    /// rechecked under the native world lock, with no recruitment or claim.
    pub fn prepare_arad_overview(
        &self,
        expected: &CharacterRecord,
        now: i64,
        was_online: bool,
        region: u8,
    ) -> Result<PreparedAradOverview, StoreError> {
        self.prepare_arad_overview_inner(expected, None, now, was_online, region)
    }

    /// The source in-memory FileDb keeps the positive fixed-material
    /// projection; only its durable copy strips those rows. AradAction
    /// compares Selected with that logical raw row, not the SQL shape or
    /// the hidden revision (identical projected balances remain identical).
    pub fn prepare_arad_overview_selected(
        &self,
        expected_physical: &CharacterRecord,
        expected_logical: &CharacterRecord,
        now: i64,
        was_online: bool,
        region: u8,
    ) -> Result<PreparedAradOverview, StoreError> {
        self.prepare_arad_overview_inner(
            expected_physical,
            Some(expected_logical),
            now,
            was_online,
            region,
        )
    }

    fn prepare_arad_overview_inner(
        &self,
        expected: &CharacterRecord,
        logical: Option<&CharacterRecord>,
        now: i64,
        was_online: bool,
        region: u8,
    ) -> Result<PreparedAradOverview, StoreError> {
        let invalid = || StoreError::InvalidRecord;
        let catalog = AradCatalog::pinned()?;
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
        let raw_account: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&expected.account_id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let account: AccountRecord = serde_json::from_str(&raw_account).map_err(|_| invalid())?;
        if account.id != expected.account_id || revision < 0 {
            return Err(invalid());
        }
        let mut characters = roles::read_roles(&mut tx)?;
        characters.retain(|r| r.account_id == account.id);
        characters.sort_by_key(|r| (r.slot, r.id));
        let actual = characters
            .iter()
            .find(|r| r.id == expected.id)
            .ok_or_else(invalid)?;
        if actual.level != expected.level || actual.state_json != expected.state_json {
            return Err(StoreError::RevisionConflict);
        }
        let mut globals: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        if let Some(logical) = logical {
            let view = NativeAccountSnapshot {
                revision,
                globals: globals.clone(),
                account: account.clone(),
                characters: characters.clone(),
            };
            let actual_logical = crate::selection_switch::source_selected_runtime(&view, actual)?;
            if actual_logical != *logical {
                return Err(StoreError::RevisionConflict);
            }
        }
        let prior_globals = globals.clone();
        let previous = globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&account.id))
            .cloned();
        let mut data = normalized_account(previous.as_ref(), now)?;
        let stored = data["AradState"].as_str().ok_or_else(invalid)?;
        let state = AradAccountState::read_native(Some(stored))?;
        let mut state = synchronize_owned(&state, &characters, catalog, now)?;
        let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
            .map_err(|_| invalid())?;
        rollover_gabriel(&mut state, today);
        state.campaign = advance_campaign(&state.campaign, catalog, now, was_online)?;
        data["AradState"] = json!(serde_json::to_string(&state).map_err(|_| invalid())?);
        let data = account_challenges(previous.as_ref(), &data, now)?;
        let coins = data["Coins"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(invalid)?;
        if coins > 10000 {
            return Err(invalid());
        }
        let owner = globals
            .as_object_mut()
            .ok_or_else(invalid)?
            .entry("AdventureAccounts")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(invalid)?;
        owner.insert(account.id.clone(), data.clone());
        crate::legacy_fixed::preserve_globals(&prior_globals, &globals)?;
        let changed = previous.as_ref() != Some(&data);
        let next_revision = if changed {
            revision.checked_add(1).ok_or_else(invalid)?
        } else {
            revision
        };
        let snapshot = NativeAccountSnapshot {
            revision: next_revision,
            globals,
            account,
            characters,
        };
        let profile = NativeAdventureProfile::from_snapshot(&snapshot, now)?;
        let notifications = AradOverview {
            state: &state,
            characters: &snapshot.characters,
            team_level: i32::from(profile.level),
            team_coins: coins,
            today,
            region,
        }
        .initial_notifications(catalog)?;
        if changed {
            tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",params!{"next"=>next_revision,"globals"=>snapshot.globals.to_string(),"old"=>revision}).map_err(|_| StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(PreparedAradOverview {
            snapshot,
            state,
            notifications,
        })
    }
}
