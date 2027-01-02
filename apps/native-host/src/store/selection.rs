//! One original C4 save, including physical sibling serialization. The caller
//! recomputes the next stage after the actual result and publishes its packets
//! at the source boundary. No complete C4 transaction is created here.
use super::{
    AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
    PreparedSessionCommand, StoreError, roles,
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

fn source_cera(row: &CharacterRecord) -> Result<i32, StoreError> {
    Ok(row
        .state()?
        .get("cera")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0))
}

/// SaveFile prepares missing baseline account wallets even when the caller
/// only removes a role. Never sum an already established account mirror.
pub(super) fn prepare_missing_account_cera(
    globals: &mut Value,
    before: &[CharacterRecord],
) -> Result<(), StoreError> {
    let wallets = globals
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .entry("AccountCera")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?;
    let mut sums = std::collections::BTreeMap::<&str, i64>::new();
    for row in before {
        let total = sums.entry(&row.account_id).or_default();
        *total = (*total + i64::from(source_cera(row)?)).min(i64::from(i32::MAX));
    }
    for (owner, total) in sums {
        wallets.entry(owner).or_insert(serde_json::json!(total));
    }
    Ok(())
}

/// Select the caller's exact independently verified wallet commit boundary.
/// Generic stages do not introduce wallet repairs; skill/no-delta stages
/// recover missing baseline wallets across owners, and mail credits mirror
/// only the owner of the explicitly validated credit; purchase debits use
/// their own strictly positive, owner-checked entry point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CeraSaveMode<'a> {
    Preserve,
    ReconcileMissingWallets,
    MirrorCreditedOwner,
    MirrorDebitedOwner,
    PandaMail(&'a JourneyDocument),
}

impl NativeMysqlStore {
    /// A declined/non-attempted source mutator does not even open SQL. Every
    /// actual SaveFile advances world revision, even when its value is equal.
    pub fn save_selection_stage(
        &self,
        expected: &NativeAccountSnapshot,
        plan: &SelectionStagePlan,
    ) -> Result<PreparedSelectionStage, StoreError> {
        self.save_native_world_stage_inner(
            expected,
            &plan.before,
            &plan.next,
            &expected.globals,
            plan.attempted,
            CeraSaveMode::Preserve,
        )
    }

    /// Exactly one original SaveFile boundary shared by independent gameplay
    /// stages. It publishes no packets and never joins an auction document.
    pub fn save_native_world_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        globals: &Value,
        attempted: bool,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            globals,
            attempted,
            CeraSaveMode::Preserve,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// CommitCharacterState paths that do not change Cera still run the
    /// source's PrepareMissingAccountCera over every durable baseline owner.
    pub fn save_native_character_no_cera_delta_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if source_cera(before)? != source_cera(next)? {
            return Err(StoreError::InvalidRecord);
        }
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &expected.globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// Original FileDb SaveAdventureData/SaveFile boundaries without a
    /// character Cera delta. Prepare only missing baseline wallets inside the
    /// same existing world transaction; never accept an input wallet edit.
    pub fn save_native_world_no_cera_delta_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        globals: &Value,
        attempted: bool,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == next.account_id)
            .ok_or(StoreError::InvalidRecord)?;
        if next.account_id != expected.account.id
            || source_cera(before)? != source_cera(next)?
            || globals.get("AccountCera") != expected.globals.get("AccountCera")
        {
            return Err(StoreError::InvalidRecord);
        }
        let saved = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            globals,
            attempted,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: saved.snapshot,
            character: saved.character,
            packets: Vec::new(),
        })
    }

    /// One capped daily quest hand-in: the source changes this character
    /// and this owner's adventure account, with the same Cera-preserving
    /// preparation as ordinary CommitCharacterState.
    pub(crate) fn save_native_quest_adventure_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        globals: &Value,
        quest: u32,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if !matches!(quest, 13050 | 13053)
            || before.level != 100
            || next.level != 100
            || source_cera(before)? != source_cera(next)?
        {
            return Err(StoreError::InvalidRecord);
        }
        let owner = &before.account_id;
        let data = globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(owner))
            .filter(|v| v.is_object())
            .ok_or(StoreError::InvalidRecord)?;
        let mut allowed = expected.globals.clone();
        if !allowed["AdventureAccounts"].is_object() {
            if !allowed["AdventureAccounts"].is_null() {
                return Err(StoreError::InvalidRecord);
            }
            allowed["AdventureAccounts"] = serde_json::json!({});
        }
        allowed["AdventureAccounts"][owner] = data.clone();
        if &allowed != globals {
            return Err(StoreError::InvalidRecord);
        }
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// C305/C306 Source ChangeAccountCargo changes only the selected
    /// capacity and optional fixed-material cost. CommitCharacterState still
    /// establishes historical missing Cera wallets and mirrors every role
    /// without a Cera debit. Use the same world CAS and existing no-delta
    /// reconciliation, never the cash purchase delta mode.
    pub(crate) fn save_native_account_capacity_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        globals: &Value,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if crate::legacy_fixed::blocked(&expected.globals, &next.account_id)
            || source_cera(before)? != source_cera(next)?
        {
            return Err(StoreError::InvalidRecord);
        }
        // The capacity planner may stage no unrelated world edits, including
        // any Cera ledger delta. Only this established source save mode may
        // reconcile wallets from the locked durable baseline.
        let mut old_rest = expected
            .globals
            .as_object()
            .ok_or(StoreError::InvalidRecord)?
            .clone();
        let mut new_rest = globals
            .as_object()
            .ok_or(StoreError::InvalidRecord)?
            .clone();
        for key in ["AccountCargoCapacity", "AccountFixedMaterials"] {
            old_rest.shift_remove(key);
            new_rest.shift_remove(key);
            let unrelated = |root: &Value| -> Result<serde_json::Map<String, Value>, StoreError> {
                let mut owners = match root.get(key) {
                    None | Some(Value::Null) => serde_json::Map::new(),
                    Some(value) => value.as_object().ok_or(StoreError::InvalidRecord)?.clone(),
                };
                owners.shift_remove(&next.account_id);
                Ok(owners)
            };
            if unrelated(&expected.globals)? != unrelated(globals)? {
                return Err(StoreError::InvalidRecord);
            }
        }
        if old_rest != new_rest {
            return Err(StoreError::InvalidRecord);
        }
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// C64 BuyAccountCargo: capacity and the account wallet are one SaveFile.
    /// Mirror the post-debit wallet to all of this owner's durable characters.
    pub fn save_native_account_cargo_purchase_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        globals: &Value,
        cera_cost: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == expected.account.id)
            .ok_or(StoreError::InvalidRecord)?;
        if next.level < 60 || crate::legacy_fixed::blocked(&expected.globals, &next.account_id) {
            return Err(StoreError::InvalidRecord);
        }
        let owner = &expected.account.id;
        let old_capacity = expected.globals["AccountCargoCapacity"][owner]
            .as_i64()
            .ok_or(StoreError::InvalidRecord)?;
        let capacity = globals["AccountCargoCapacity"][owner]
            .as_i64()
            .ok_or(StoreError::InvalidRecord)?;
        if !crate::account_cargo_purchase::valid_change(old_capacity, capacity, cera_cost) {
            return Err(StoreError::InvalidRecord);
        }
        let mut allowed = expected.globals.clone();
        allowed["AccountCargoCapacity"][owner] = serde_json::json!(capacity);
        if &allowed != globals {
            return Err(StoreError::InvalidRecord);
        }
        let amount = i64::from(source_cera(before)?);
        let left = amount
            .checked_sub(cera_cost)
            .filter(|n| *n >= 0)
            .ok_or(StoreError::InvalidRecord)?;
        if i64::from(source_cera(next)?) != left {
            return Err(StoreError::InvalidRecord);
        }
        let mut globals = globals.clone();
        let ledger = globals["AccountCera"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        if ledger.get(owner).and_then(Value::as_i64) != Some(amount) {
            return Err(StoreError::RevisionConflict);
        }
        ledger.insert(owner.clone(), serde_json::json!(left));
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::MirrorDebitedOwner,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// Source ReceiveMail -> CommitAdventureRewards for the narrow Journey
    /// DanjinCoin letter. Role receipt and account-wide wallet share one
    /// SaveFile, while the mailbox header remains its later independent CAS.
    pub(crate) fn save_mail_danjin_coin_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        amount: i64,
        now: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if next.account_id != expected.account.id
            || !(1..=i64::from(i32::MAX)).contains(&amount)
            || source_cera(before)? != source_cera(next)?
        {
            return Err(StoreError::InvalidRecord);
        }
        let mut globals = expected.globals.clone();
        let previous = globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&expected.account.id));
        let mut data = crate::adventure_account::normalized_account(previous, now)?;
        let held = data["Materials"]["Festival"]["DanjinCoin"]
            .as_i64()
            .filter(|v| (0..=i64::from(i32::MAX)).contains(v))
            .ok_or(StoreError::InvalidRecord)?;
        let credited = held
            .checked_add(amount)
            .filter(|v| *v <= i64::from(i32::MAX))
            .ok_or(StoreError::InvalidRecord)?;
        data["Materials"]["Festival"]["DanjinCoin"] = serde_json::json!(credited);
        let data = crate::adventure_account::account_challenges(previous, &data, now)?;
        if globals.get("AdventureAccounts").is_none() {
            globals["AdventureAccounts"] = serde_json::json!({});
        }
        globals["AdventureAccounts"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(expected.account.id.clone(), data);
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// C507 action203 consumes one collection voucher and registers exactly
    /// its account face at the same native world CAS boundary.
    pub(crate) fn save_native_emote_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        item: i64,
        now: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if next.account_id != expected.account.id || source_cera(before)? != source_cera(next)? {
            return Err(StoreError::InvalidRecord);
        }
        let rule = crate::skins::vouchers::find(item);
        let mut globals = expected.globals.clone();
        let previous = globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&expected.account.id));
        let mut data = crate::adventure_account::normalized_account(previous, now)?;
        let mut emotes = crate::skins::read_emotes(&expected.globals, &expected.account.id)
            .ok_or(StoreError::InvalidRecord)?;
        if let Some(rule) = rule {
            let mut state = before.state()?;
            if crate::skins::vouchers::grant(rule, &mut state, &mut emotes, now) != Some(true)
                || state["growth_skin_vouchers"] != next.state()?["growth_skin_vouchers"]
            {
                return Err(StoreError::InvalidRecord);
            }
            if rule.2 {
                data["Emotes"]["Vouchers"] = serde_json::json!(emotes.vouchers);
            }
        } else {
            let skin = crate::instant_emotes::face(item).ok_or(StoreError::InvalidRecord)?;
            let owned = emotes.account.get_or_insert_with(Vec::new);
            if owned.len() == usize::from(u16::MAX) || owned.contains(&skin) {
                return Err(StoreError::InvalidRecord);
            }
            owned.push(skin);
            let selected = data["Emotes"]
                .get("Selected")
                .cloned()
                .unwrap_or(Value::Null);
            data["Emotes"]["Account"] = serde_json::json!(owned);
            data["Emotes"]["Selected"] = selected;
        }
        let data = crate::adventure_account::account_challenges(previous, &data, now)?;
        if globals.get("AdventureAccounts").is_none() {
            globals["AdventureAccounts"] = serde_json::json!({});
        }
        globals["AdventureAccounts"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(expected.account.id.clone(), data);
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// ReceiveMail's character receipt and shared account Cera are one
    /// SaveFile boundary. The mailbox document is deliberately independent.
    pub fn save_mail_wallet_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        cera_credit: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        let old_state = before.state()?;
        let new_state = next.state()?;
        let mut globals = expected.globals.clone();
        if cera_credit < 0 {
            return Err(StoreError::InvalidRecord);
        }
        if cera_credit > 0 {
            let amount = old_state["cera"]
                .as_i64()
                .filter(|v| (0..=i64::from(i32::MAX)).contains(v))
                .ok_or(StoreError::InvalidRecord)?;
            let ledger = globals["AccountCera"]
                .as_object_mut()
                .ok_or(StoreError::InvalidRecord)?;
            if ledger.get(&expected.account.id).and_then(Value::as_i64) != Some(amount) {
                return Err(StoreError::RevisionConflict);
            }
            let new_amount = amount
                .checked_add(cera_credit)
                .filter(|v| *v <= i64::from(i32::MAX))
                .ok_or(StoreError::InvalidRecord)?;
            if new_state["cera"].as_i64() != Some(new_amount) {
                return Err(StoreError::InvalidRecord);
            }
            ledger.insert(expected.account.id.clone(), serde_json::json!(new_amount));
        } else if new_state.get("cera") != old_state.get("cera") {
            return Err(StoreError::InvalidRecord);
        }
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            if cera_credit > 0 {
                CeraSaveMode::MirrorCreditedOwner
            } else {
                CeraSaveMode::Preserve
            },
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// Exactly one original current-recipient guild envelope transaction.
    /// The opaque owner-checked planner supplies a single eligible source
    /// share and corresponding durable guild receipt, never arbitrary input.
    pub(crate) fn save_native_guild_envelope_claim_stage(
        &self,
        expected: &NativeAccountSnapshot,
        claim: crate::guild::envelope_send::ClaimStage,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let (next, guilds, amount) = claim.into_fields();
        if expected.characters.len() != 1 || !(1..1600).contains(&amount) {
            return Err(StoreError::InvalidRecord);
        }
        let before = &expected.characters[0];
        if before.account_id != expected.account.id
            || next.id != before.id
            || next.account_id != before.account_id
            || source_cera(before)? != 0
            || i64::from(source_cera(&next)?) != amount
        {
            return Err(StoreError::InvalidRecord);
        }
        let mut identity = next.clone();
        identity.state_json = before.state_json.clone();
        let mut state = next.state()?;
        state["cera"] = serde_json::json!(0);
        if identity != *before || state != before.state()? {
            return Err(StoreError::InvalidRecord);
        }
        let mut globals = expected.globals.clone();
        let ledger = globals["AccountCera"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        if ledger.get(&expected.account.id).and_then(Value::as_i64) != Some(0) {
            return Err(StoreError::RevisionConflict);
        }
        ledger.insert(expected.account.id.clone(), serde_json::json!(amount));
        globals["Guilds"] = guilds;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            &next,
            &globals,
            true,
            CeraSaveMode::MirrorCreditedOwner,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// The original cash mutation charges one account wallet and mirrors
    /// that exact post-debit balance to every durable role of its owner.
    /// Keep this validation separate from the nonnegative mail-credit path.
    pub fn save_native_cera_debit_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        cera_cost: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        if cera_cost <= 0 {
            return Err(StoreError::InvalidRecord);
        }
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == expected.account.id)
            .ok_or(StoreError::InvalidRecord)?;
        let amount = before.state()?["cera"]
            .as_i64()
            .filter(|v| (0..=i64::from(i32::MAX)).contains(v))
            .ok_or(StoreError::InvalidRecord)?;
        let mut globals = expected.globals.clone();
        let ledger = globals["AccountCera"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        if ledger.get(&expected.account.id).and_then(Value::as_i64) != Some(amount) {
            return Err(StoreError::RevisionConflict);
        }
        let left = amount
            .checked_sub(cera_cost)
            .filter(|v| *v >= 0)
            .ok_or(StoreError::InvalidRecord)?;
        if next.state()?["cera"].as_i64() != Some(left) {
            return Err(StoreError::InvalidRecord);
        }
        ledger.insert(expected.account.id.clone(), serde_json::json!(left));
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::MirrorDebitedOwner,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// Collection box SaveFile changes the selected role and, for shared
    /// themes, only the account's shared collection ledger. Use the existing
    /// no-delta wallet reconciliation and an atomic world CAS.
    pub(crate) fn save_native_collect_box_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        globals: &Value,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if next.account_id != expected.account.id
            || source_cera(before)? != source_cera(next)?
            || crate::collect_box::BoxView::read(next, globals)?.is_none()
        {
            return Err(StoreError::InvalidRecord);
        }
        let without_owner = |value: &Value| -> Result<Value, StoreError> {
            let mut rest = value.as_object().ok_or(StoreError::InvalidRecord)?.clone();
            if let Some(old) = rest
                .shift_remove("SharedCollectBoxes")
                .filter(|v| !v.is_null())
            {
                let mut boxes = old.as_object().ok_or(StoreError::InvalidRecord)?.clone();
                boxes.shift_remove(&next.account_id);
                if !boxes.is_empty() {
                    rest.insert("SharedCollectBoxes".into(), Value::Object(boxes));
                }
            }
            Ok(Value::Object(rest))
        };
        if without_owner(&expected.globals)? != without_owner(globals)? {
            return Err(StoreError::InvalidRecord);
        }
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// Original C18 removes only from the selected owner's fresh bag and its
    /// canonical fixed-material pool. This boundary cannot mint a balance.
    pub(crate) fn save_native_bag_delete_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        remaining: &[i64; 12],
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if source_cera(before)? != source_cera(next)? {
            return Err(StoreError::InvalidRecord);
        }
        let globals = crate::bag_delete::remaining_globals(expected, &next.account_id, remaining)?;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// Source regular C34's selected character + exact colorless cube delta
    /// in one world CAS. Cera is still reconciled without a Cera delta.
    pub(crate) fn save_native_quest_cube_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        quest: u32,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == next.id)
            .ok_or(StoreError::InvalidRecord)?;
        if source_cera(before)? != source_cera(next)? {
            return Err(StoreError::InvalidRecord);
        }
        let globals = crate::quest_shared_cube::updated_globals(expected, &next.account_id, quest)?
            .ok_or(StoreError::InvalidRecord)?;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// C238 can consume or grant canonical shared crystals while changing
    /// the selected role's existing recipe/experience/ordinary inventory.
    /// The planner supplies only the computed twelve counts; no arbitrary
    /// world edits or Cera delta are accepted by this dedicated transaction.
    pub(crate) fn save_native_expert_production_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        counts: [i64; 12],
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == next.account_id)
            .ok_or(StoreError::InvalidRecord)?;
        if source_cera(before)? != source_cera(next)? {
            return Err(StoreError::InvalidRecord);
        }
        let globals =
            crate::expert_production::updated_globals(expected, &next.account_id, counts)?
                .ok_or(StoreError::InvalidRecord)?;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// C593 enchanter application can spend original gold crystals together
    /// with the existing equipment's card record and profession durability.
    /// The scope is only this selected role and twelve derived fixed counts.
    pub(crate) fn save_native_expert_enchant_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        counts: [i64; 12],
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == next.account_id)
            .ok_or(StoreError::InvalidRecord)?;
        if source_cera(before)? != source_cera(next)? {
            return Err(StoreError::InvalidRecord);
        }
        let globals =
            crate::expert_production::updated_globals(expected, &next.account_id, counts)?
                .ok_or(StoreError::InvalidRecord)?;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// C1538 old ordinary armor texture can debit exactly one canonical
    /// legendary soul and the role's fixed gold price in one source world CAS.
    /// No caller-provided arbitrary globals, gain, other owner or Cera delta.
    pub(crate) fn save_native_texture_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        counts: [i64; 12],
    ) -> Result<PreparedSessionCommand, StoreError> {
        use dof100_domain::native_shared_materials::SharedMaterialKind;
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == next.account_id)
            .ok_or(StoreError::InvalidRecord)?;
        let prior = expected
            .globals
            .get("AccountFixedMaterials")
            .and_then(|v| v.get(&next.account_id))
            .and_then(|v| v.get("Counts"))
            .and_then(Value::as_array)
            .filter(|v| v.len() == 12)
            .ok_or(StoreError::InvalidRecord)?;
        let before_gold = before
            .state()?
            .get("gold")
            .and_then(Value::as_i64)
            .filter(|v| (500_000..=i64::from(i32::MAX)).contains(v))
            .ok_or(StoreError::InvalidRecord)?;
        if expected.account.id != next.account_id
            || crate::legacy_fixed::blocked(&expected.globals, &next.account_id)
            || source_cera(before)? != source_cera(next)?
            || next.state()?.get("gold").and_then(Value::as_i64) != Some(before_gold - 500_000)
            || prior.iter().zip(counts).enumerate().any(|(i, (old, new))| {
                let debit = if i == SharedMaterialKind::LegendarySoul as usize {
                    1
                } else {
                    0
                };
                old.as_i64().and_then(|v| v.checked_sub(debit)) != Some(new) || new < 0
            })
        {
            return Err(StoreError::InvalidRecord);
        }
        let globals =
            crate::expert_production::updated_globals(expected, &next.account_id, counts)?
                .ok_or(StoreError::InvalidRecord)?;
        let result = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: result.snapshot,
            character: result.character,
            packets: Vec::new(),
        })
    }

    /// UniqueAvatar CommitTeamAndCharacter is one CommitCharacterState save:
    /// the selected physical row plus this owner's normalized adventure
    /// account, with the original missing-wallet preparation. No Cera delta.
    pub(crate) fn save_native_unique_avatar_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        account: &Value,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .iter()
            .find(|row| row.id == next.id && row.account_id == next.account_id)
            .ok_or(StoreError::InvalidRecord)?;
        if next.account_id != expected.account.id
            || !account.is_object()
            || !account["UniqueGauge"]
                .as_i64()
                .is_some_and(|gauge| (0..=4).contains(&gauge))
            || source_cera(before)? != source_cera(next)?
        {
            return Err(StoreError::InvalidRecord);
        }
        let mut globals = expected.globals.clone();
        globals
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .entry("AdventureAccounts")
            .or_insert_with(|| serde_json::json!({}))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(next.account_id.clone(), account.clone());
        let saved = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::ReconcileMissingWallets,
        )?;
        Ok(PreparedSessionCommand {
            snapshot: saved.snapshot,
            character: saved.character,
            packets: Vec::new(),
        })
    }

    /// Source role receipt / exact current owner Panda/Bamboo material save.
    /// The independent mailbox header commit remains later, under the
    /// standard mailbox gate. No generic mail currency is accepted here.
    pub(crate) fn save_mail_panda_coin_stage(
        &self,
        expected: &NativeAccountSnapshot,
        next: &CharacterRecord,
        attachment: &crate::panda_match::PandaAttachment,
        now: i64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let before = expected
            .characters
            .first()
            .ok_or(StoreError::InvalidRecord)?;
        let globals = attachment.claim_globals(expected, next, now)?;
        let saved = self.save_native_world_stage_inner(
            expected,
            before,
            next,
            &globals,
            true,
            CeraSaveMode::PandaMail(attachment.document_guard()),
        )?;
        Ok(PreparedSessionCommand {
            snapshot: saved.snapshot,
            character: saved.character,
            packets: Vec::new(),
        })
    }

    fn save_native_world_stage_inner(
        &self,
        expected: &NativeAccountSnapshot,
        before_row: &CharacterRecord,
        next_row: &CharacterRecord,
        next_globals: &Value,
        attempted: bool,
        cera_mode: CeraSaveMode<'_>,
    ) -> Result<PreparedSelectionStage, StoreError> {
        if expected.account.id != before_row.account_id
            || next_row.id != before_row.id
            || next_row.account_id != before_row.account_id
            || next_row.slot != before_row.slot
            || !next_globals.is_object()
            || !expected.characters.iter().any(|row| row == before_row)
        {
            return Err(StoreError::InvalidRecord);
        }
        if !attempted {
            if next_row != before_row || next_globals != &expected.globals {
                return Err(StoreError::InvalidRecord);
            }
            return Ok(PreparedSelectionStage {
                snapshot: expected.clone(),
                character: before_row.clone(),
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
        if let CeraSaveMode::PandaMail(doc) = cera_mode {
            if before.as_slice() != std::slice::from_ref(before_row)
                || expected.characters != before
                || doc.revision <= 0
                || doc.document.is_none()
            {
                return Err(StoreError::RevisionConflict);
            }
            let stored:Option<(i64,String)>=tx.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE")
                .map_err(|_|StoreError::Unavailable)?;
            let Some((doc_revision, doc_raw)) = stored else {
                return Err(StoreError::RevisionConflict);
            };
            let doc_value: Value =
                serde_json::from_str(&doc_raw).map_err(|_| StoreError::InvalidRecord)?;
            if doc_revision != doc.revision || doc.document.as_ref() != Some(&doc_value) {
                return Err(StoreError::RevisionConflict);
            }
            if source_cera(before_row)? != source_cera(next_row)?
                || next_globals.get("AccountCera") != expected.globals.get("AccountCera")
                || physical_fixed_row(expected, next_row)? != *next_row
            {
                return Err(StoreError::InvalidRecord);
            }
        }
        if !before.iter().any(|row| row == before_row) {
            return Err(StoreError::RevisionConflict);
        }
        let mut staged_globals = next_globals.clone();
        if cera_mode == CeraSaveMode::ReconcileMissingWallets {
            prepare_missing_account_cera(&mut staged_globals, &before)?;
        }
        let next_globals = &staged_globals;
        crate::legacy_fixed::preserve_globals(&expected.globals, next_globals)?;
        let mut after = before.clone();
        let mut serialization = expected.clone();
        serialization.globals = next_globals.clone();
        let mut serialized_rows = Vec::new();
        for row in &mut after {
            let previous = row.clone();
            if row.id == before_row.id {
                *row = next_row.clone();
            }
            match cera_mode {
                CeraSaveMode::ReconcileMissingWallets => {
                    let amount = next_globals["AccountCera"][&row.account_id]
                        .as_i64()
                        .and_then(|v| i32::try_from(v).ok())
                        .filter(|v| *v >= 0)
                        .ok_or(StoreError::InvalidRecord)?;
                    if source_cera(row)? != amount {
                        let mut state = row.state()?;
                        state["cera"] = serde_json::json!(amount);
                        row.state_json = state.to_string();
                    }
                }
                CeraSaveMode::MirrorCreditedOwner | CeraSaveMode::MirrorDebitedOwner
                    if row.account_id == account.id =>
                {
                    let amount = next_globals["AccountCera"][&account.id]
                        .as_i64()
                        .ok_or(StoreError::InvalidRecord)?;
                    let mut state = row.state()?;
                    if state["cera"].as_i64() != Some(amount) {
                        state["cera"] = serde_json::json!(amount);
                        row.state_json = state.to_string();
                    }
                }
                CeraSaveMode::Preserve
                | CeraSaveMode::PandaMail(_)
                | CeraSaveMode::MirrorCreditedOwner
                | CeraSaveMode::MirrorDebitedOwner => {}
            }
            *row = physical_fixed_row(&serialization, row)?;
            crate::legacy_fixed::preserve_row(&expected.globals, &previous, row)?;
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
        if next_globals == &expected.globals {
            tx.exec_drop("UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old", params! {"next"=>next,"old"=>revision})
        } else {
            tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old", params! {"next"=>next,"globals"=>next_globals.to_string(),"old"=>revision})
        }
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
            .find(|r| r.id == before_row.id)
            .cloned()
            .ok_or(StoreError::InvalidRecord)?;
        Ok(PreparedSelectionStage {
            snapshot: NativeAccountSnapshot {
                revision: next,
                globals: next_globals.clone(),
                account,
                characters,
            },
            character,
            attempted: true,
            serialized_rows,
        })
    }
}
