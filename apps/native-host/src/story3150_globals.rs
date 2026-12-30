//! Owner-only source 3150 clear and free-card account projection.
//! These functions are pure; live phase and storage witnesses belong to the
//! unified terminal/settlement executor. No challenge is awarded for D8 clear.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use serde_json::{Value, json};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn own_row(snapshot: &NativeAccountSnapshot, row: &CharacterRecord) -> bool {
    row.account_id == snapshot.account.id
        && snapshot.characters.iter().any(|current| current == row)
}

/// Original CommitClearProgress -> CommitTeamAndCharacter. D8 is not a
/// recommended or specific challenge target in fd72 AdventureRecommended.cs
/// and AdventureChallenges.Pvf.cs. No raid/special clear applies here.
/// CommitTeamAndCharacter still saves the normalized account and original
/// WithAccountChallenges result even where PlanAdventureDungeon is unchanged.
pub(super) fn clear_globals(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Value, StoreError> {
    if !own_row(snapshot, row) || row.job != 9 || !(13..70).contains(&row.level) {
        return Err(invalid());
    }
    let previous = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&row.account_id));
    let account = crate::adventure_account::normalized_account(previous, now)?;
    let next = crate::adventure_account::account_challenges(previous, &account, now)?;
    let mut globals = snapshot.globals.clone();
    if !globals.is_object() {
        return Err(invalid());
    }
    if globals.get("AdventureAccounts").is_none() {
        globals["AdventureAccounts"] = json!({});
    }
    globals
        .get_mut("AdventureAccounts")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?
        .insert(row.account_id.clone(), next);
    Ok(globals)
}

/// A current successful source card claim's exact newly awarded gold
/// contributes to the same existing ChallengeLedger gain-gold projection.
/// No existing wallet or retained historical receipt is income.
pub(super) fn card_globals(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    gold: u32,
    now: i64,
) -> Result<Value, StoreError> {
    if !own_row(snapshot, row) || row.job != 9 || !(13..70).contains(&row.level) || gold == 0 {
        return Err(invalid());
    }
    crate::ordinary3_pickup::credit_gold(
        snapshot,
        row,
        i32::try_from(gold).map_err(|_| invalid())?,
        now,
    )
}
