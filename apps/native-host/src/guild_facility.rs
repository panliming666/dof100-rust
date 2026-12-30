//! Independent source-backed first own guild contract service. No network
//! dispatch, promotion, privilege changes, upgrades, or arbitrary fund route.
//! Source fd72/68: GuildExtension.cs b12f0115, CharStore.Guild.cs a60aa027,
//! GuildCN.cs 63e9a865, GameServer.GuildExtension.cs 48ba412f.
use super::{
    advance, invalid, map, n, normalize_book, normalize_extensions, period, roll_group,
    roll_member, s,
};
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use serde_json::{Value, json};

const DONATION: i64 = 60_000;
const COST: i64 = 3000;
const SECONDS: i64 = 86400;
const FACILITY: &str = "400001064";
const FACILITY_ID: u32 = 400001064;
const SAVED: &str = "设施状态已保存。";
const STALE: &str = "公会或角色资料已变化。";
const NO_FUNDS: &str = "公会资金不足。";
const NO_PERMISSION: &str = "没有设施管理权限。";
const INVALID_CONTRACT: &str = "契约设施或期限无效。";
const NO_DONATION: &str = "请核对捐款金额、金币余额和公会资金上限。";
const SAVE_FAILURE: &str = "本次操作未保存，请刷新后重试。";

/// The existing authenticated owner/current-role context, not a requested
/// guild or character ID. No client-selected wallet or permission input.
pub struct Scope<'a> {
    pub expected: &'a NativeAccountSnapshot,
    pub row: &'a CharacterRecord,
    pub account: &'a str,
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
}
pub struct Outcome {
    pub saved: Option<PreparedSessionCommand>,
    pub message: String,
    pub replayed: bool,
}
type Reply = Result<Result<Outcome, &'static str>, StoreError>;
struct Current {
    snapshot: NativeAccountSnapshot,
    row: CharacterRecord,
    roster: Vec<CharacterRecord>,
    guild: i64,
    book: Value,
    member: Value,
    group: Value,
}
fn fresh(
    store: &NativeMysqlStore,
    scope: &Scope<'_>,
) -> Result<Result<Current, &'static str>, StoreError> {
    if !scope.current_owner
        || scope.phase != "Town"
        || scope.account != scope.row.account_id
        || scope.expected.account.id != scope.account
        || !scope.expected.characters.iter().any(|r| r == scope.row)
    {
        return Ok(Err(STALE));
    }
    let (snapshot, roster) = match store.account_snapshot_with_all_characters(scope.account) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(Err(STALE)),
        Err(e) => return Err(e),
    };
    if snapshot.revision != scope.expected.revision
        || snapshot.globals != scope.expected.globals
        || !snapshot.characters.iter().any(|r| r == scope.row)
    {
        return Ok(Err(STALE));
    }
    let Some(book) = snapshot.globals.get("Guilds").filter(|v| !v.is_null()) else {
        return Ok(Err(STALE));
    };
    let book = normalize_book(book)?;
    let Some(member) = book["People"].get(scope.row.id.to_string()).cloned() else {
        return Ok(Err(STALE));
    };
    let guild = n(&member, "Guild")?;
    let Some(group) = book["Groups"].get(guild.to_string()).cloned() else {
        return Ok(Err(STALE));
    };
    // First ordinary founder-only guild scope: source real leader has the
    // ManageFacility bit without any edited position or permission mask.
    if guild <= 0
        || n(&group, "Id")? != guild
        || n(&group, "Leader")? != i64::from(scope.row.id)
        || map(&book["People"])?
            .values()
            .filter(|m| n(m, "Guild") == Ok(guild))
            .count()
            != 1
    {
        return Ok(Err(NO_PERMISSION));
    }
    Ok(Ok(Current {
        snapshot,
        row: scope.row.clone(),
        roster,
        guild,
        book,
        member,
        group,
    }))
}
fn facility(group: &Value) -> Result<Value, StoreError> {
    let f = group["Extension"]["Facilities"]
        .get(FACILITY)
        .cloned()
        .unwrap_or_else(|| json!({"Npc":FACILITY_ID,"Level":1,"Upgrade":0,"Contract":0}));
    if n(&f, "Npc")? != i64::from(FACILITY_ID) {
        return Err(invalid());
    }
    Ok(f)
}
fn first_contract(f: &Value) -> Result<bool, StoreError> {
    Ok(n(f, "Level")? == 1 && n(f, "Upgrade")? == 0 && n(f, "Contract")? == 0)
}
fn commit(
    store: &NativeMysqlStore,
    mut current: Current,
    now: i64,
    message: String,
    failure: &'static str,
    strict_normalization: bool,
) -> Reply {
    current.book["Groups"][current.guild.to_string()] = current.group;
    let expected = strict_normalization.then(|| current.book.clone());
    normalize_extensions(
        &mut current.book,
        &current.roster,
        &current.snapshot.globals,
        now,
    )?;
    if expected.as_ref().is_some_and(|old| old != &current.book) {
        return Ok(Err(STALE));
    }
    let mut globals = current.snapshot.globals.clone();
    globals["Guilds"] = current.book;
    match store.save_native_world_stage(&current.snapshot, &current.row, &globals, true) {
        Ok(saved) => Ok(Ok(Outcome {
            saved: Some(saved),
            message,
            replayed: false,
        })),
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(Err(failure)),
        Err(error) => Err(error),
    }
}
/// Ordinary C17 donation paired with the original first trainer contract.
/// Only the exact previously source-verified donation of 60,000 from the
/// current member's existing wallet in a freshly founded zero-fund guild
/// may be committed by this scope.
pub fn donate_first_contract(store: &NativeMysqlStore, scope: &Scope<'_>, amount: i32) -> Reply {
    if i64::from(amount) != DONATION {
        return Ok(Err(NO_DONATION));
    }
    let mut current = match fresh(store, scope)? {
        Ok(v) => v,
        Err(message) => return Ok(Err(message)),
    };
    current.member = roll_member(current.member, scope.now)?;
    let (day, week, month) = period(scope.now)?;
    if n(&current.member, "Week")? > week
        || n(&current.member, "Month")? > month
        || n(&current.member, "Login")? > day
        || n(&current.member, "Speech")? > day
    {
        return Ok(Err("请检查本机日期。"));
    }
    roll_group(&mut current.group, scope.now)?;
    if n(&current.group, "Tier")? != 1
        || n(&current.group, "Promotion")? != 0
        || n(&current.group, "Funds")? != 0
        || !first_contract(&facility(&current.group)?)?
    {
        return Ok(Err(NO_DONATION));
    }
    // Source FundsCap[1]=2,000,000; this exact first donation remains below it.
    let mut state = current.row.state()?;
    let gold = state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|g| i32::try_from(g).ok())
        .unwrap_or(0)
        .max(0);
    if i64::from(gold) < DONATION || DONATION > 2_000_000 - n(&current.group, "Funds")? {
        return Ok(Err(NO_DONATION));
    }
    state["gold"] = json!(i64::from(gold) - DONATION);
    current.row.state_json = state.to_string();
    current.group["Funds"] = json!(DONATION);
    current.book["People"][current.row.id.to_string()] = current.member.clone();
    commit(
        store,
        current,
        scope.now,
        format!("捐款 {DONATION} 金币，公会资金 {DONATION}。"),
        "存档写入失败，未扣费或发放奖励，请稍后重试。",
        false,
    )
}
/// Source C1762 action2, existing owner-only level1 NPC 400001064 one-day
/// contract. Receipt/input are the trusted host's existing request identity
/// and original action input; no dispatch is added here.
pub fn open_first_contract(
    store: &NativeMysqlStore,
    scope: &Scope<'_>,
    receipt: &str,
    input: &str,
) -> Reply {
    let mut current = match fresh(store, scope)? {
        Ok(v) => v,
        Err(message) => return Ok(Err(message)),
    };
    if receipt.is_empty() || receipt.len() > 160 || input.is_empty() || input.len() > 4096 {
        return Ok(Err("请求编号无效。"));
    }
    if let Some(replay) = current.group["Extension"]["Receipts"].get(receipt) {
        if s(replay, "Input")? != input {
            return Ok(Err("请求编号已用于其他操作。"));
        }
        if s(replay, "Message")? != SAVED
            || n(replay, "Value")? != 0
            || n(&facility(&current.group)?, "Contract")? <= 0
        {
            return Ok(Err(STALE));
        }
        return Ok(Ok(Outcome {
            saved: None,
            message: SAVED.into(),
            replayed: true,
        }));
    }
    advance(&mut current.group, scope.now)?;
    let mut f = facility(&current.group)?;
    if n(&current.group, "Tier")? != 1
        || n(&current.group, "Promotion")? != 0
        || !first_contract(&f)?
    {
        return Ok(Err(INVALID_CONTRACT));
    }
    if n(&current.group, "Funds")? != DONATION {
        return Ok(Err(NO_FUNDS));
    }
    let ends = scope.now.checked_add(SECONDS).ok_or_else(invalid)?;
    f["Contract"] = json!(ends);
    current.group["Funds"] = json!(DONATION - COST);
    current.group["Extension"]["Facilities"][FACILITY] = f;
    let revision = n(&current.group["Extension"], "Revision")?
        .checked_add(1)
        .ok_or_else(invalid)?;
    current.group["Extension"]["Revision"] = json!(revision);
    current.group["Extension"]["Receipts"][receipt] =
        json!({"Input":input,"Message":SAVED,"Value":0});
    commit(store, current, scope.now, SAVED.into(), SAVE_FAILURE, false)
}

// The current source-shaped facility + original owner C1762 durable receipt
// are independent persisted facts. A balance alone cannot prove a donation
// or contract's provenance; the exact balance below is only a scope limit.
fn has_current_first_contract(current: &Current, now: i64) -> Result<bool, StoreError> {
    let f = facility(&current.group)?;
    if n(&f, "Level")? != 1 || n(&f, "Upgrade")? != 0 || n(&f, "Contract")? <= now {
        return Ok(false);
    }
    use std::fmt::Write as _;
    let mut expected = String::new();
    for value in [2_u32, FACILITY_ID, 0] {
        for byte in value.to_le_bytes() {
            write!(&mut expected, "{byte:02X}").expect("string write");
        }
    }
    for (key, record) in map(&current.group["Extension"]["Receipts"])? {
        let parts: Vec<_> = key.split(':').collect();
        if parts.len() != 5
            || parts[0].parse::<u16>().ok() != Some(current.row.id)
            || parts[1].len() != 32
            || !parts[1].bytes().all(|b| b.is_ascii_hexdigit())
            || parts[2].parse::<u64>().is_err()
            || parts[3].parse::<u16>().is_err()
            || parts[4] != "1762"
        {
            continue;
        }
        if s(record, "Message")? != SAVED || n(record, "Value")? != 0 {
            continue;
        }
        let input = s(record, "Input")?;
        if input.len() >= 50
            && input.len() % 2 == 0
            && input.bytes().all(|b| b.is_ascii_hexdigit())
            && input[26..50] == expected
            && input[50..].bytes().all(|b| b == b'0')
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The actual source hall proof is limited to the same genuine first
/// ordinary sole founder and still-valid original level-one contract. This
/// checks only current persisted state; it never changes membership or money.
pub(crate) fn first_hall_owner(
    store: &NativeMysqlStore,
    scope: &Scope<'_>,
) -> Result<bool, StoreError> {
    let current = match fresh(store, scope)? {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };
    Ok(n(&current.group, "Tier")? == 1
        && n(&current.group, "Promotion")? == 0
        && n(&current.group, "Funds")? == DONATION - COST
        && has_current_first_contract(&current, scope.now)?)
}

/// Source GuildBenefits 1004: one genuine founder-funded common crystal
/// production and its explicit cancellation before any delivery. No crystal
/// or item is granted, and no refund or other benefit can be selected.
pub fn first_crystal_work(
    store: &NativeMysqlStore,
    scope: &Scope<'_>,
    receipt: &str,
    input: &str,
    action: u32,
) -> Reply {
    const START: &str = "福利状态已保存。";
    const CANCEL: &str = "生产已取消，费用不返还。";
    const BAD: &str = "设施等级、契约或福利操作不符合要求。";
    const MISSING: &str = "没有进行中的该项生产。";
    const DUPLICATE: &str = "已拥有该福利或该设施正在生产。";
    const WORK_COST: i64 = 10000;
    let message = match action {
        4 => START,
        5 => CANCEL,
        _ => return Ok(Err(BAD)),
    };
    let mut current = match fresh(store, scope)? {
        Ok(v) => v,
        Err(message) => return Ok(Err(message)),
    };
    if receipt.is_empty() || receipt.len() > 160 || input.is_empty() || input.len() > 4096 {
        return Ok(Err("请求编号无效。"));
    }
    if let Some(replay) = current.group["Extension"]["Receipts"].get(receipt) {
        if s(replay, "Input")? != input {
            return Ok(Err("请求编号已用于其他操作。"));
        }
        if s(replay, "Message")? != message || n(replay, "Value")? != 0 {
            return Ok(Err(STALE));
        }
        return Ok(Ok(Outcome {
            saved: None,
            message: message.into(),
            replayed: true,
        }));
    }
    // This narrow route does not perform any legacy/default or unrelated
    // due facility/ranking/circle normalization as a side effect.
    if current.snapshot.globals["Guilds"] != current.book {
        return Ok(Err(STALE));
    }
    let prior = current.group.clone();
    advance(&mut current.group, scope.now)?;
    if current.group != prior {
        return Ok(Err(STALE));
    }
    let hall = current.group["Extension"]["Facilities"]
        .get("400001060")
        .cloned()
        .unwrap_or_else(|| json!({"Npc":400001060,"Level":1,"Upgrade":0,"Contract":0}));
    if n(&current.group, "Tier")? != 1
        || n(&current.group, "Promotion")? != 0
        || n(&hall, "Npc")? != 400001060
        || n(&hall, "Level")? != 1
        || n(&hall, "Upgrade")? != 0
    {
        return Ok(Err(BAD));
    }
    if !has_current_first_contract(&current, scope.now)? {
        return Ok(Err(BAD));
    }
    let funds = n(&current.group, "Funds")?;
    let crystals = n(&current.group, "Crystals")?;
    let benefits = current.group["Extension"]["Benefits"]
        .as_array_mut()
        .ok_or_else(invalid)?;
    // Keep this first-production scope detached from other benefit/craft
    // entries and preserve the source duplicate outcome.
    if action == 4 {
        if crystals >= 5000 {
            return Ok(Err("公会结晶体已满。"));
        }
        if !benefits.is_empty() {
            return Ok(Err(DUPLICATE));
        }
        if funds < WORK_COST {
            return Ok(Err("资金或金币不足。"));
        }
        // Bound the current balance to the #476-tested ordinary state;
        // this scalar is not a provenance or authorization claim.
        if funds != DONATION - COST || crystals != 0 {
            return Ok(Err(BAD));
        }
        benefits.push(json!({"Id":1004,"Character":0,"Ends":scope.now.checked_add(SECONDS).ok_or_else(invalid)?,"Value":1,"Craft":true}));
        current.group["Funds"] = json!(funds - WORK_COST);
    } else {
        if benefits.len() != 1
            || n(&benefits[0], "Id")? != 1004
            || n(&benefits[0], "Character")? != 0
            || n(&benefits[0], "Value")? != 1
            || benefits[0]["Craft"] != true
            || n(&benefits[0], "Ends")? <= scope.now
            || funds != DONATION - COST - WORK_COST
            || crystals != 0
        {
            return Ok(Err(MISSING));
        }
        benefits.clear();
    }
    let revision = n(&current.group["Extension"], "Revision")?
        .checked_add(1)
        .ok_or_else(invalid)?;
    current.group["Extension"]["Revision"] = json!(revision);
    current.group["Extension"]["Receipts"][receipt] =
        json!({"Input":input,"Message":message,"Value":0});
    commit(
        store,
        current,
        scope.now,
        message.into(),
        SAVE_FAILURE,
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRecord, NativeMysqlConfig};
    use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
    use std::collections::BTreeSet;

    fn scope<'a>(
        snapshot: &'a NativeAccountSnapshot,
        row: &'a CharacterRecord,
        now: i64,
    ) -> Scope<'a> {
        Scope {
            expected: snapshot,
            row,
            account: &row.account_id,
            current_owner: true,
            phase: "Town",
            now,
        }
    }
    fn physical(sql: &mut Conn) -> Value {
        let accounts: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
            .unwrap();
        let characters: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap();
        let docs: Vec<(String, i64, String)> = sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap();
        let (revision, globals): (i64, String) = sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        json!({"Accounts":accounts,"Characters":characters,"Documents":docs,"Revision":revision,"Globals":globals})
    }
    fn gold(row: &CharacterRecord) -> i64 {
        n(&row.state().unwrap(), "gold").unwrap()
    }
    fn guild(snapshot: &NativeAccountSnapshot, actor: u16) -> &Value {
        let id = n(
            &snapshot.globals["Guilds"]["People"][actor.to_string()],
            "Guild",
        )
        .unwrap();
        &snapshot.globals["Guilds"]["Groups"][id.to_string()]
    }
    fn assert_rejected(result: Reply) {
        assert!(matches!(result, Ok(Err(_))));
    }
    #[test]
    fn source_facility_default_and_exact_intent_prices() {
        // A real ordinary guild starts with no Funds or facility grant.
        let group = super::super::group_defaults();
        assert_eq!(n(&group, "Funds").unwrap(), 0);
        assert_eq!(
            facility(&group).unwrap(),
            json!({"Npc":400001064,"Level":1,"Upgrade":0,"Contract":0})
        );
        assert!(first_contract(&facility(&group).unwrap()).unwrap());
        assert_eq!(DONATION, 60000);
        assert_eq!(COST, 3000);
        assert_eq!(SECONDS, 86400);
    }

    #[test]
    #[ignore = "original owner create fixture + separate actual donation and contract SQL; dedicated local Actions schema"]
    fn source_created_guild_then_actual_first_donation_and_contract() {
        // Existing F057 oracle pin68. Its five relevant Guild source blobs are
        // byte-identical at fd72. Reuse its genuine owner-created-world input
        // and source creation receipt, not a seeded guild or guild Funds.
        eprintln!("GUILD_FACILITY_STAGE:source-pin");
        assert_eq!(
            std::env::var("SOURCE_COMMIT").unwrap(),
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        eprintln!("GUILD_FACILITY_STAGE:source-create-load");
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_GUILD_CREATE_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        eprintln!("GUILD_FACILITY_STAGE:source-pair-load");
        let original_pair: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_GUILD_READONLY_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        eprintln!("GUILD_FACILITY_STAGE:source-pair-check");
        let original_pair_state = &original_pair["Initial"];
        let pair_row: CharacterRecord = original_pair_state["Characters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|raw| serde_json::from_str::<CharacterRecord>(raw.as_str().unwrap()).unwrap())
            .find(|r| r.account_id == "view_safe")
            .unwrap();
        let pair_world: Value =
            serde_json::from_str(original_pair_state["Globals"].as_str().unwrap()).unwrap();
        let pair_guild_id = n(
            &pair_world["Guilds"]["People"][pair_row.id.to_string()],
            "Guild",
        )
        .unwrap();
        let pair_group = &pair_world["Guilds"]["Groups"][pair_guild_id.to_string()];
        let pair_facility = facility(pair_group).unwrap();
        // F072 original actual Create -> Donate60k -> Contract3k checks
        // these values before any read-only ledger-only decoration.
        assert_eq!(n(pair_group, "Leader").unwrap(), i64::from(pair_row.id));
        assert_eq!(gold(&pair_row), 140000);
        assert_eq!(n(pair_group, "Funds").unwrap(), 57000);
        assert_eq!(n(&pair_facility, "Level").unwrap(), 1);
        assert_eq!(n(&pair_facility, "Upgrade").unwrap(), 0);
        assert_eq!(
            original_pair["ExpiredAt"].as_i64().unwrap() - 1,
            n(&pair_facility, "Contract").unwrap()
        );
        assert!(
            n(&pair_facility, "Contract").unwrap()
                >= original_pair["Now"].as_i64().unwrap() + SECONDS
        );
        let proof_receipt = &pair_group["Extension"]["Receipts"]["fixture-existing-hall-contract"];
        assert_eq!(
            *proof_receipt,
            json!({"Input":"fixture","Message":SAVED,"Value":0})
        );
        eprintln!("GUILD_FACILITY_STAGE:source-founder-check");
        let initial = &source["Initial"];
        let source_case = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Label"] == "owner creates")
            .unwrap();
        assert_eq!(source_case["Success"], true);
        assert_eq!(source_case["Gold"], 200000);
        let owner = source_case["Account"].as_str().unwrap();
        assert_eq!(owner, "guild_owner");
        let name = source_case["Name"].as_str().unwrap();
        let now = source["Now"].as_i64().unwrap();
        let database = std::env::var("RUST_GUILD_FACILITY_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_guild_facility_rust_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        eprintln!("GUILD_FACILITY_STAGE:schema-init");
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some("cn100_audit"))
                .pass(Some(password)),
        )
        .unwrap();
        eprintln!("GUILD_FACILITY_STAGE:source-seed");
        for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
            let raw = raw.as_str().unwrap();
            let account: AccountRecord = serde_json::from_str(raw).unwrap();
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",
                params!{"id"=>account.id,"ordinal"=>ordinal,"row"=>raw}).unwrap();
        }
        for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
            let raw = raw.as_str().unwrap();
            let row: CharacterRecord = serde_json::from_str(raw).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",
                params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"row"=>raw}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
            params!{"revision"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()}).unwrap();
        eprintln!("GUILD_FACILITY_STAGE:owner-read");
        let (before, roster) = store.account_snapshot_with_all_characters(owner).unwrap();
        let row = before.characters.iter().find(|r| r.slot == 0).unwrap();
        assert_eq!(gold(row), 500000);
        eprintln!("GUILD_FACILITY_STAGE:actual-create");
        let created = super::super::create::create(
            &store,
            &before,
            row,
            &roster,
            name,
            now,
            &super::super::GuildRuntime {
                online: BTreeSet::new(),
                circles: json!({}),
            },
        )
        .unwrap()
        .unwrap();
        let owner_row = created.saved.character;
        let founded = created.saved.snapshot;
        assert_eq!(gold(&owner_row), 200000);
        assert_eq!(n(guild(&founded, owner_row.id), "Funds").unwrap(), 0);
        let source_world: Value =
            serde_json::from_str(source_case["After"]["Globals"].as_str().unwrap()).unwrap();
        let original_group = &source_world["Guilds"]["Groups"][created.guild_id.to_string()];
        eprintln!("GUILD_FACILITY_STAGE:create-source-compare");
        assert_eq!(guild(&founded, owner_row.id), original_group);
        // Current ordinary guild is naturally founded. No source raw receipt
        // or synthetic funds grant is needed by the next legal operations.
        eprintln!("GUILD_FACILITY_STAGE:pre-donation");
        let scope0 = scope(&founded, &owner_row, now);
        let initial_rows = physical(&mut sql);
        assert_rejected(donate_first_contract(&store, &scope0, 0));
        assert_rejected(donate_first_contract(&store, &scope0, 60001));
        let wrong = Scope {
            account: "guild_peer",
            ..scope(&founded, &owner_row, now)
        };
        assert_rejected(donate_first_contract(&store, &wrong, 60000));
        // Fixed synthetic receipt represents a service fixture request, not
        // externally supplied protocol traffic; no production dispatch here.
        let receipt = format!("{}:fixture-current:1:1:1762", owner_row.id);
        let input = "fixture"; // Existing source readonly oracle direct service input.
        assert_rejected(open_first_contract(&store, &scope0, &receipt, input));
        assert_eq!(physical(&mut sql), initial_rows);
        eprintln!("GUILD_FACILITY_STAGE:donation-rollback");
        sql.query_drop("CREATE TRIGGER guild_donate_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated donation fault'").unwrap();
        assert_rejected(donate_first_contract(&store, &scope0, 60000));
        assert_eq!(physical(&mut sql), initial_rows);
        sql.query_drop("DROP TRIGGER guild_donate_fault").unwrap();
        eprintln!("GUILD_FACILITY_STAGE:actual-donation");
        let donation = donate_first_contract(&store, &scope0, 60000)
            .unwrap()
            .unwrap()
            .saved
            .unwrap();
        eprintln!("GUILD_FACILITY_STAGE:donation-source-compare");
        assert_eq!(gold(&donation.character), 140000);
        let donation_group = guild(&donation.snapshot, owner_row.id);
        assert_eq!(n(donation_group, "Funds").unwrap(), 60000);
        assert_eq!(
            donation_group["Extension"]["Revision"],
            original_group["Extension"]["Revision"]
        );
        let donated_rows = physical(&mut sql);
        assert_rejected(donate_first_contract(&store, &scope0, 60000));
        assert_eq!(physical(&mut sql), donated_rows);
        let scope1 = scope(&donation.snapshot, &donation.character, now);
        eprintln!("GUILD_FACILITY_STAGE:contract-rollback");
        sql.query_drop("CREATE TRIGGER guild_contract_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated contract fault'").unwrap();
        assert_rejected(open_first_contract(&store, &scope1, &receipt, input));
        assert_eq!(physical(&mut sql), donated_rows);
        sql.query_drop("DROP TRIGGER guild_contract_fault").unwrap();
        eprintln!("GUILD_FACILITY_STAGE:actual-contract");
        let outcome = open_first_contract(&store, &scope1, &receipt, input)
            .unwrap()
            .unwrap();
        assert!(!outcome.replayed);
        let contract = outcome.saved.unwrap();
        assert_eq!(gold(&contract.character), 140000);
        eprintln!("GUILD_FACILITY_STAGE:contract-source-compare");
        let actual = guild(&contract.snapshot, owner_row.id);
        assert_eq!(n(actual, "Funds").unwrap(), 57000);
        assert_eq!(
            actual["Extension"]["Facilities"][FACILITY],
            json!({"Npc":FACILITY_ID,"Level":1,"Upgrade":0,"Contract":now+86400})
        );
        assert_eq!(
            n(&actual["Extension"]["Facilities"][FACILITY], "Contract").unwrap() - now,
            SECONDS
        );
        assert_eq!(n(actual, "Funds").unwrap(), n(pair_group, "Funds").unwrap());
        assert_eq!(gold(&contract.character), gold(&pair_row));
        assert_eq!(actual["Extension"]["Receipts"][&receipt], *proof_receipt);
        assert_eq!(
            n(&actual["Extension"], "Revision").unwrap(),
            n(&original_group["Extension"], "Revision").unwrap() + 1
        );
        for field in ["Leader", "Tier", "Xp", "Crystals", "Promotion"] {
            assert_eq!(actual[field], original_group[field]);
        }
        for field in ["Permissions", "GradeNames", "Grades"] {
            assert_eq!(
                actual["Extension"][field],
                original_group["Extension"][field]
            );
        }
        let final_rows = physical(&mut sql);
        assert_rejected(open_first_contract(&store, &scope1, &receipt, input));
        eprintln!("GUILD_FACILITY_STAGE:fresh-owner-read");
        let fresh = store.account_snapshot(owner).unwrap();
        let selected = fresh
            .characters
            .iter()
            .find(|r| r.id == owner_row.id)
            .unwrap();
        let scope2 = scope(&fresh, selected, now);
        eprintln!("GUILD_FACILITY_STAGE:receipt-replay");
        let replay = open_first_contract(&store, &scope2, &receipt, input)
            .unwrap()
            .unwrap();
        assert!(replay.replayed && replay.saved.is_none());
        assert_rejected(open_first_contract(
            &store,
            &scope2,
            &receipt,
            "DIFFERENT_INPUT",
        ));
        assert_rejected(open_first_contract(&store, &scope2, "other-receipt", input));
        assert_rejected(donate_first_contract(&store, &scope2, 60000));
        assert_eq!(physical(&mut sql), final_rows);
        assert_eq!(gold(selected), 140000);
        assert_eq!(guild(&fresh, owner_row.id), actual);
        assert_eq!(final_rows["Accounts"], initial_rows["Accounts"]);
        assert_eq!(final_rows["Documents"], initial_rows["Documents"]);
        eprintln!("GUILD_FACILITY_STAGE:unrelated-rows");
        for raw in initial_rows["Characters"].as_array().unwrap() {
            let old: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
            if old.id != owner_row.id {
                assert!(final_rows["Characters"].as_array().unwrap().contains(raw));
            }
        }
        eprintln!("GUILD_FACILITY_STAGE:complete");
    }
}
