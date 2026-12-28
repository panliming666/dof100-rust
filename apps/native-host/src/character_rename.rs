//! Original C135 existing-qualification rename and C501 owned-ticket activation.
//! No ticket is granted or purchased here; character ownership and identity
//! remain unchanged by both operations.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RenameRequest {
    pub index: u8,
    pub old: String,
    pub new: NativeEncodedRoleName,
    pub reason: u8,
}
impl RenameRequest {
    pub(crate) fn read(body: &[u8]) -> Option<Self> {
        if body.len() < 12 {
            return None;
        }
        let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).ok()?;
        let mut at = 1;
        let mut counted = |limit: usize| {
            let count = u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?) as usize;
            at += 4;
            if count == 0 || count > limit {
                return None;
            }
            let raw = body.get(at..at.checked_add(count)?)?;
            at += count;
            Some(raw)
        };
        // The original decoder accepts an old imported name up to 30 bytes.
        // Only the already supported canonical ordinary roster name (<=12)
        // is admitted here, not unverified long-name archives.
        let old = profile.decode_nonblank_text(counted(12)?, 12).ok()?;
        let new = NativeEncodedRoleName::new(profile, counted(12)?).ok()?;
        if !new.valid_rename_name().ok()? {
            return None;
        }
        let reason = *body.get(at)?;
        if !matches!(reason, 1 | 2)
            || body.len() - at - 1 > 15
            || body[at + 1..].iter().any(|&b| b != 0)
        {
            return None;
        }
        Some(Self {
            index: body[0],
            old,
            new,
            reason,
        })
    }
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Entitlement {
    source: u32,
    granted: i64,
    next_allowed: i64,
    reserved: BTreeMap<String, i64>,
}
fn state(value: &Value) -> Result<Entitlement, StoreError> {
    let record: Entitlement = match value.get("character_rename").filter(|v| !v.is_null()) {
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| StoreError::InvalidRecord)?,
        None => Entitlement::default(),
    };
    if !matches!(record.source, 0 | 2660698 | 2682290)
        || record.next_allowed < 0
        || (record.source == 0 && record.granted != 0)
        || (record.source != 0 && record.granted <= 0)
    {
        return Err(StoreError::InvalidRecord);
    }
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)?;
    for (name, until) in &record.reserved {
        if *until <= 0 || NativeEncodedRoleName::from_decoded(profile, name).is_err() {
            return Err(StoreError::InvalidRecord);
        }
    }
    Ok(record)
}
/// The already implemented ordinary canonical rename archive is inert at C4.
/// It must not bypass admission of any unknown social or entitlement system.
pub(crate) fn validate_archive(row: &Value) -> Result<(), StoreError> {
    state(row).map(|_| ())
}
fn imported(name: &str) -> bool {
    name.split_once('_').is_some_and(|(prefix, rest)| {
        !prefix.is_empty() && !rest.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit())
    })
}
pub(crate) fn plan(
    row: &CharacterRecord,
    request: &RenameRequest,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if row.name != request.old || now <= 0 {
        return Ok(None);
    }
    let mut raw = row.state()?;
    let old = state(&raw)?;
    let forced = old.source == 0 && imported(&row.name);
    if !forced
        && (!matches!(old.source, 2660698 | 2682290) || now < old.granted || now < old.next_allowed)
    {
        return Ok(None);
    }
    let mut reserved: BTreeMap<_, _> = old
        .reserved
        .into_iter()
        .filter(|(_, expiry)| *expiry > now)
        .collect();
    reserved.insert(
        row.name.clone(),
        now.checked_add(180 * 86400)
            .ok_or(StoreError::InvalidRecord)?,
    );
    let next = Entitlement {
        source: 0,
        granted: 0,
        next_allowed: now
            .checked_add(90 * 86400)
            .ok_or(StoreError::InvalidRecord)?,
        reserved,
    };
    raw["character_rename"] = serde_json::to_value(next).map_err(|_| StoreError::InvalidRecord)?;
    let mut renamed = row.clone();
    renamed.name = request.new.decoded().to_owned();
    renamed.state_json = raw.to_string();
    Ok(Some(renamed))
}
#[derive(Clone, Debug)]
pub(crate) struct Replay {
    pub owner: String,
    pub request: RenameRequest,
}

const RENAME_TICKET: i64 = 2660698;
fn activation_slot(body: &[u8]) -> Option<i32> {
    if !(2..=16).contains(&body.len()) || body[2..].iter().any(|&byte| byte != 0) {
        return None;
    }
    let slot = i32::from(u16::from_le_bytes([body[0], body[1]]));
    // Never address an account-fixed material cell as a physical ticket.
    (slot >= 3 && !(363..=374).contains(&slot)).then_some(slot)
}
/// A paid activation can only consume an existing, unique, unlocked ordinary
/// ticket. Never set the entitlement if the source inventory writer failed
/// to produce the exact reduced inventory (e.g. malformed legacy metadata).
pub(crate) fn activate_ticket_plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    slot: i32,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if row.account_id != snapshot.account.id
        || row.level < 1
        || now <= 0
        || slot < 3
        || (363..=374).contains(&slot)
    {
        return Ok(None);
    }
    let runtime = crate::selection_switch::source_selected_runtime(snapshot, row)?;
    let original = runtime.state()?;
    let mut entitlement = state(&original)?;
    if entitlement.source != 0
        || entitlement.next_allowed > now
        || crate::tutorial_flags::locked(&original, slot)
    {
        return Ok(None);
    }
    let mut inventory = crate::inventory::rows_at(&original, now)?;
    if inventory.iter().filter(|item| item.0 == slot).count() != 1 {
        return Ok(None);
    }
    let Some(index) = inventory
        .iter()
        .position(|item| item.0 == slot && item.1 == RENAME_TICKET && item.2 > 0)
    else {
        return Ok(None);
    };
    let (slot, item, count) = inventory.remove(index);
    if count > 1 {
        inventory.push((slot, item, count - 1));
    }
    let mut next = crate::period_inventory::write_remaining_inventory(&original, &inventory, now)?;
    let mut actual = crate::inventory::rows_at(&next, now)?;
    // The raw source writer may conservatively return the original on damaged
    // data. Establish a durable qualification only if payment truly disappeared.
    actual.sort_unstable();
    inventory.sort_unstable();
    if actual != inventory {
        return Ok(None);
    }
    entitlement.source = RENAME_TICKET as u32;
    entitlement.granted = now;
    next["character_rename"] =
        serde_json::to_value(entitlement).map_err(|_| StoreError::InvalidRecord)?;
    let mut logical = runtime.clone();
    logical.state_json = next.to_string();
    let physical =
        crate::quest_shared_cube::physical_after(row, &logical, snapshot, &snapshot.globals, now)?;
    Ok(Some(physical))
}

pub(crate) struct ActivationSaved {
    pub before: CharacterRecord,
    pub before_snapshot: NativeAccountSnapshot,
    pub prepared: PreparedSessionCommand,
}
pub(crate) struct ActivationScope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current_owner: bool,
    pub phase: &'a str,
    pub expected: Option<&'a NativeAccountSnapshot>,
    pub now: i64,
}
pub(crate) fn activate_ticket(
    store: &NativeMysqlStore,
    scope: ActivationScope<'_>,
    body: &[u8],
) -> Result<Option<ActivationSaved>, StoreError> {
    let (Some(row), Some(owner), Some(expected), Some(slot)) = (
        scope.selected,
        scope.account,
        scope.expected,
        activation_slot(body),
    ) else {
        return Ok(None);
    };
    if !scope.current_owner
        || scope.phase != "Town"
        || owner != row.account_id
        || expected.account.id != owner
    {
        return Ok(None);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(owner)?;
        let before = crate::quest_shared_cube::physical_selected(expected, &snapshot, row)?;
        let Some(next) = activate_ticket_plan(&snapshot, &before, slot, scope.now)? else {
            return Ok(None);
        };
        let prepared = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        Ok(Some(ActivationSaved {
            before,
            before_snapshot: snapshot,
            prepared,
        }))
    })();
    match attempt {
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(None)
        }
        value => value,
    }
}
impl ActivationSaved {
    /// Source C501 publishes inventory differences after the successful
    /// commit and before the ACK; never publish a debit for a rejected save.
    pub(crate) fn item_diffs(&self, now: i64) -> Result<Vec<Vec<u8>>, StoreError> {
        let before =
            crate::selection_switch::source_selected_runtime(&self.before_snapshot, &self.before)?
                .state()?;
        let after = crate::selection_switch::source_selected_runtime(
            &self.prepared.snapshot,
            &self.prepared.character,
        )?
        .state()?;
        let old = crate::inventory::rows_at(&before, now)?;
        let new = crate::inventory::rows_at(&after, now)?;
        let slots = old
            .iter()
            .chain(new.iter())
            .map(|row| row.0)
            .collect::<BTreeSet<_>>();
        let mut diff = Vec::new();
        for slot in slots {
            let a = old.iter().find(|row| row.0 == slot);
            let b = new.iter().find(|row| row.0 == slot);
            if a == b {
                continue;
            }
            let (item, count) = b.map_or((i64::from(u32::MAX), 0), |row| (row.1, row.2));
            let maximum = crate::repair_catalog::max_durability(item as u32)?;
            diff.push(crate::ordinary3_pickup::item_update(
                &after, slot, item, count, maximum,
            )?);
        }
        Ok(diff)
    }
}

#[cfg(test)]
mod activation_tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::json;
    fn row(raw: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "owner".to_owned(),
            slot: 0,
            name: "Owner".to_owned(),
            level: 1,
            job: 0,
            state_json: raw.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{"owner":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}},"AccountCera":{"owner":0}}),
            account: AccountRecord {
                id: "owner".to_owned(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        }
    }
    fn plan(raw: Value) -> Result<Option<CharacterRecord>, StoreError> {
        let row = row(raw);
        activate_ticket_plan(&snapshot(&row), &row, 65, 100)
    }
    #[test]
    fn ticket_activation_requires_exact_debit_and_expired_cooldown() {
        let input = json!({"inventory":[[65,2660698,2],[66,8474,4]],"cera":0,"character_rename":{"Source":0,"Granted":0,"NextAllowed":100,"Reserved":{"OldName":200}}});
        let active = plan(input.clone()).unwrap().unwrap();
        let saved = active.state().unwrap();
        assert_eq!(saved["inventory"], json!([[65, 2660698, 1], [66, 8474, 4]]));
        assert_eq!(
            saved["character_rename"],
            json!({"Source":2660698,"Granted":100,"NextAllowed":100,"Reserved":{"OldName":200}})
        );
        assert!(plan(saved).unwrap().is_none());
        let mut future = input.clone();
        future["character_rename"]["NextAllowed"] = json!(101);
        assert!(plan(future).unwrap().is_none());
        let mut locked = input.clone();
        locked["inventory_locks"] = json!({"65":false});
        assert!(plan(locked).unwrap().is_none());
        let mut ambiguous = input.clone();
        ambiguous["inventory"] = json!([[65, 2660698, 1], [65, 8474, 1]]);
        assert!(plan(ambiguous).unwrap().is_none());
        let mut no_ticket = input.clone();
        no_ticket["inventory"] = json!([[65, 8474, 2]]);
        assert!(plan(no_ticket).unwrap().is_none());
        let mut single = input.clone();
        single["inventory"] = json!([[65, 2660698, 1]]);
        assert_eq!(
            plan(single).unwrap().unwrap().state().unwrap()["inventory"],
            json!([])
        );
        // A malformed retained metadata cell may force the original inventory
        // writer to roll back; no qualification can be granted without payment.
        let mut malformed = input;
        malformed["adventure_item_expiry"] = json!({"66":[]});
        assert!(plan(malformed).unwrap().is_none());
    }
    #[test]
    fn ticket_activation_body_rejects_invalid_slots_and_padding() {
        assert_eq!(activation_slot(&[65, 0]), Some(65));
        assert_eq!(activation_slot(&[65, 0, 0, 0]), Some(65));
        assert!(activation_slot(&[]).is_none());
        assert!(activation_slot(&[65]).is_none());
        assert!(activation_slot(&[65, 0, 1]).is_none());
        assert!(activation_slot(&[0, 0]).is_none());
        assert!(activation_slot(&[111, 1]).is_none());
        assert!(activation_slot(&[0; 17]).is_none());
    }
}

#[cfg(test)]
mod activation_source_tests {
    use super::*;
    use crate::store::AccountRecord;
    use base64::{Engine, engine::general_purpose::STANDARD};
    fn snapshot(value: &Value, owner: &str) -> NativeAccountSnapshot {
        let accounts: Vec<AccountRecord> =
            serde_json::from_value(value["Accounts"].clone()).unwrap();
        let rows: Vec<CharacterRecord> =
            serde_json::from_value(value["Characters"].clone()).unwrap();
        NativeAccountSnapshot {
            revision: value["Revision"].as_i64().unwrap(),
            globals: value["Globals"].clone(),
            account: accounts.into_iter().find(|a| a.id == owner).unwrap(),
            characters: rows.into_iter().filter(|r| r.account_id == owner).collect(),
        }
    }
    #[test]
    #[ignore = "actual source CharStore activation and durable isolated MySQL cases"]
    fn source_rename_activation_parity() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_RENAME_ACTIVATION_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 13);
        let mut commits = 0;
        for case in cases {
            let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
            let after: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
            let prior = snapshot(&case["BeforeSnapshot"], &before.account_id);
            let now = case["Now"].as_i64().unwrap();
            let slot = case["Slot"].as_i64().unwrap() as i32;
            let plan = activate_ticket_plan(&prior, &before, slot, now).unwrap();
            if case["Fault"] == true {
                assert!(plan.is_some());
                assert_eq!(before, after);
                continue;
            }
            assert_eq!(
                plan.is_some(),
                case["Saved"].as_bool().unwrap(),
                "{}",
                case["Name"]
            );
            if let Some(candidate) = plan {
                assert_eq!(
                    candidate.state().unwrap(),
                    after.state().unwrap(),
                    "{}",
                    case["Name"]
                );
                assert_eq!(
                    (
                        candidate.id,
                        candidate.account_id.as_str(),
                        candidate.name.as_str(),
                        candidate.slot
                    ),
                    (
                        after.id,
                        after.account_id.as_str(),
                        after.name.as_str(),
                        after.slot
                    )
                );
                let next = snapshot(&case["AfterSnapshot"], &after.account_id);
                let result = ActivationSaved {
                    before,
                    before_snapshot: prior,
                    prepared: PreparedSessionCommand {
                        snapshot: next,
                        character: after,
                        packets: Vec::new(),
                    },
                };
                let expected: Vec<_> = case["InventoryNotices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
                    .collect();
                assert_eq!(
                    result.item_diffs(now).unwrap(),
                    expected,
                    "{}",
                    case["Name"]
                );
                commits += 1;
            } else {
                assert_eq!(before, after);
            }
        }
        assert_eq!(commits, 5);
        println!(
            "NATIVE_RENAME_ACTIVATION_SOURCE_PASS cases={} commits={} owned-ticket-only=true",
            cases.len(),
            commits
        );
    }
}
