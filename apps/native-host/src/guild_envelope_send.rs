//! Original fd72 #525 ordinary first paid own guild envelope send only.
//! No recipient claim, general cash-cart activation, spent cap bypass,
//! arbitrary stock acquisition, or persistent session authorization.
use super::{invalid, map, n, normalize_book, normalize_extensions};
use crate::{
    ordinary_kept_potion::canonical_position_metadata,
    personal_cargo_sort::{exact_triple, slot_evidence, unmapped},
    selection_session::fixed_view_revision,
    selection_switch::{commit_projection, source_selected_physical, source_selected_runtime},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
    tutorial_flags::{expansion, inventory, locked, write_received_untimed},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const PRODUCT: u32 = 103941;
const ITEM: i64 = 490003266;
const PRICE: i64 = 5000;
const SHARES: u8 = 5;
const TOTAL: i64 = 4000;
const STALE: &str = "公会或角色资料已变化。";
const NO_HELD: &str = "背包里没有该公会红包。";
const SHARES_INVALID: &str = "红包档位、份数或列表空间不符合要求。";
const SAVE_FAILURE: &str = "本次操作未保存，请刷新后重试。";

/// Exact ordinary plain one line; no other C64 SKU, mixed cart or PC room.
pub(crate) fn paid_request(body: &[u8]) -> bool {
    body.len() == 19
        && body[..7] == [0, 0, 1, 0, 0, 0, 0]
        && body[7..11] == PRODUCT.to_le_bytes()
        && body[11..].iter().all(|&b| b == 0)
}

pub(crate) struct Scope<'a> {
    pub row: &'a CharacterRecord,
    pub expected: &'a NativeAccountSnapshot,
    pub now: i64,
}

// This private volatile observation is created only by the successful
// first paid C64 commit. No preheld inventory, client-selected role, or
// arbitrary held item can mint a send authority. The session owns it.
pub(crate) struct PaidEnvelope {
    row: CharacterRecord,
    globals: Value,
    revision: i64,
    slot: i32,
}
pub(crate) struct Paid {
    pub saved: PreparedSessionCommand,
    pub authority: PaidEnvelope,
    pub packets: Vec<EntryPacket>,
}
pub(crate) struct Given {
    pub saved: PreparedSessionCommand,
    pub guild: i64,
    pub previous_circles: Value,
    pub packets: Vec<EntryPacket>,
}
struct Current {
    snapshot: NativeAccountSnapshot,
    roster: Vec<CharacterRecord>,
    row: CharacterRecord,
    guild: i64,
    book: Value,
}
fn fresh_current(
    store: &NativeMysqlStore,
    scope: &Scope<'_>,
) -> Result<Option<Current>, StoreError> {
    if scope.expected.account.id != scope.row.account_id
        || scope.expected.characters.len() != 1
        || scope.now <= 0
    {
        return Ok(None);
    }
    let (snapshot, roster) = match store.account_snapshot_with_all_characters(&scope.row.account_id)
    {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    if snapshot.revision != scope.expected.revision
        || snapshot.globals != scope.expected.globals
        || snapshot.account.id != scope.expected.account.id
        || snapshot.characters != scope.expected.characters
        || snapshot.characters.len() != 1
        || !matches!(roster.len(), 1 | 2)
        || crate::legacy_fixed::blocked(&snapshot.globals, &scope.row.account_id)
        || fixed_view_revision(&snapshot, &scope.row.account_id)?
            != fixed_view_revision(scope.expected, &scope.row.account_id)?
    {
        return Ok(None);
    }
    let row = snapshot.characters[0].clone();
    if row.id != scope.row.id
        || row.account_id != scope.row.account_id
        || (row != *scope.row && source_selected_runtime(&snapshot, &row)? != *scope.row)
        || row.level != 20
        || row.job != 0
    {
        return Ok(None);
    }
    let Some(raw) = snapshot.globals.get("Guilds").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let book = normalize_book(raw)?;
    let member_key = row.id.to_string();
    if map(&book["People"])?.len() != roster.len() || map(&book["Groups"])?.len() != 1 {
        return Ok(None);
    }
    let member = &book["People"][&member_key];
    let guild = n(member, "Guild")?;
    let group = &book["Groups"][guild.to_string()];
    // Narrow first ordinary source founder; no cross-account, edited
    // permissions, active promotion, facility or unrelated guild ledger.
    if guild <= 0
        || n(group, "Id")? != guild
        || n(group, "Leader")? != i64::from(row.id)
        || n(group, "Tier")? != 1
        || n(group, "Promotion")? != 0
        || n(group, "Funds")? != 0
        || n(group, "Wins")? != 0
        || n(group, "Crystals")? != 0
        || book["EnvelopeAccounts"]
            .as_object()
            .is_none_or(|b| !b.is_empty())
    {
        return Ok(None);
    }
    let extension = &group["Extension"];
    for field in [
        "Permissions",
        "GradeNames",
        "Grades",
        "Facilities",
        "Circles",
        "Trainer",
    ] {
        if !map(&extension[field])?.is_empty() {
            return Ok(None);
        }
    }
    if extension["Benefits"]
        .as_array()
        .is_none_or(|v| !v.is_empty())
    {
        return Ok(None);
    }
    // Preserve the original sole-founder branch. The only additional
    // shape is the actual ordinary two-member guild from #534/#542:
    // this owner remains leader and the second physical role is a distinct
    // account's current original default-grade member, without any edits
    // to rights or guild assets. Do not use a client-supplied peer ID.
    if roster.len() == 2 {
        let Some(other) = roster.iter().find(|r| r.id != row.id) else {
            return Ok(None);
        };
        if other.account_id == row.account_id
            || other.level != 1
            || other.job != 2
            || n(&book["People"][other.id.to_string()], "Guild") != Ok(guild)
            || !book["Applications"]
                .as_object()
                .is_some_and(|m| m.is_empty())
        {
            return Ok(None);
        }
        let (day, _, _) = super::period(scope.now)?;
        let mut original = super::roll_member(super::member_defaults(), scope.now)?;
        original["Guild"] = json!(guild);
        original["Login"] = json!(day);
        original["Points"] = json!(100);
        original["Monthly"] = json!(100);
        original["Total"] = json!(100);
        if book["People"][other.id.to_string()] != original {
            return Ok(None);
        }
    }
    let logical = source_selected_runtime(&snapshot, &row)?;
    let state = logical.state()?;
    if state.get("blade_song").is_some_and(|v| !v.is_null())
        || state["gold"].as_i64() != Some(200000)
        || state.get("grow_type").map_or(Some(0), Value::as_u64) != Some(0)
        || state["tutorial_finished"].as_bool() != Some(true)
    {
        return Ok(None);
    }
    Ok(Some(Current {
        snapshot,
        roster,
        row,
        guild,
        book,
    }))
}

fn first_envelope(c: &Current) -> Result<bool, StoreError> {
    let e = &c.book["Groups"][c.guild.to_string()]["Extension"];
    Ok(n(e, "Revision")? == 0
        && n(e, "NextEnvelope")? == 1
        && n(e, "NextCircle")? == 1
        && map(&e["Receipts"])?.is_empty()
        && e["Envelopes"].as_array().is_some_and(Vec::is_empty))
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn wallet(amount: i64) -> EntryPacket {
    let mut body = vec![1];
    body.extend((amount as u32).to_le_bytes());
    body.extend([0; 8]);
    packet(0, 53, body)
}
pub(crate) fn reject_paid(error: u8, amount: i64) -> Vec<EntryPacket> {
    let mut body = vec![0, error, 0, 0];
    body.extend(u32::MAX.to_le_bytes());
    body.extend(PRODUCT.to_le_bytes());
    body.extend([0; 12]);
    vec![packet(1, 64, body), wallet(amount)]
}
fn canonical_bag(state: &Value, now: i64) -> Option<Vec<(i32, i64, i64)>> {
    if !canonical_position_metadata(state) || unmapped(state, false) {
        return None;
    }
    let raw = state["inventory"].as_array()?;
    let bag = inventory(state, now);
    let mut slots = BTreeSet::new();
    if raw.len() != bag.len()
        || bag.iter().any(|r| {
            !slots.insert(r.0)
                || !exact_triple(state, false, *r)
                || r.1 >= i64::from(u32::MAX)
                || r.2 > i64::from(i32::MAX)
        })
    {
        return None;
    }
    Some(bag)
}
fn unrelated(mut state: Value, paid: bool) -> Result<Value, StoreError> {
    let map = state.as_object_mut().ok_or_else(invalid)?;
    map.remove("inventory");
    if paid {
        map.remove("cera");
    }
    Ok(state)
}
fn wallet_exact(c: &Current, amount: i64) -> Result<bool, StoreError> {
    Ok(c.row.state()?["cera"].as_i64() == Some(amount)
        && c.snapshot.globals["AccountCera"][&c.row.account_id].as_i64() == Some(amount)
        && source_selected_runtime(&c.snapshot, &c.row)?.state()?["cera"].as_i64() == Some(amount))
}
pub(crate) fn buy(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
) -> Result<Result<Paid, Vec<EntryPacket>>, StoreError> {
    let Some(c) = fresh_current(store, &scope)? else {
        return Ok(Err(reject_paid(20, 0)));
    };
    let amount = c.row.state()?["cera"]
        .as_i64()
        .filter(|n| (0..=i64::from(i32::MAX)).contains(n));
    if amount == Some(0) && wallet_exact(&c, 0)? {
        return Ok(Err(reject_paid(11, 0)));
    }
    if !first_envelope(&c)? || !wallet_exact(&c, PRICE)? {
        return Ok(Err(reject_paid(20, 0)));
    }
    let logical = source_selected_runtime(&c.snapshot, &c.row)?;
    let before = logical.state()?;
    let Some(mut bag) = canonical_bag(&before, scope.now) else {
        return Ok(Err(reject_paid(20, PRICE)));
    };
    if bag.iter().any(|r| r.1 == ITEM) || crate::period_inventory::classify(ITEM) != 0 {
        return Ok(Err(reject_paid(20, PRICE)));
    }
    let end = (96 + expansion(&before)).min(120);
    let Some(slot) = (3..=8)
        .chain(65..=end)
        .find(|s| !locked(&before, *s) && !bag.iter().any(|r| r.0 == *s))
    else {
        return Ok(Err(reject_paid(20, PRICE)));
    };
    if slot_evidence(&before, slot) {
        return Ok(Err(reject_paid(20, PRICE)));
    }
    bag.push((slot, ITEM, 1));
    let mut state = before.clone();
    state["cera"] = json!(0);
    let Some(planned) = write_received_untimed(&logical, state, &bag, scope.now, |id| {
        (id == ITEM).then_some(0)
    })?
    else {
        return Ok(Err(reject_paid(20, PRICE)));
    };
    if unrelated(before, true)? != unrelated(planned.state()?, true)? {
        return Ok(Err(reject_paid(20, PRICE)));
    }
    let physical = source_selected_physical(&c.snapshot, &planned)?;
    let next = commit_projection(&c.snapshot, &c.row, &physical, scope.now)?;
    let old = c.row.state()?;
    let new_state = next.state()?;
    let Some(mut old_bag) = canonical_bag(&old, scope.now) else {
        return Ok(Err(reject_paid(20, PRICE)));
    };
    if old_bag.iter().any(|r| r.1 == ITEM)
        || unrelated(old, true)? != unrelated(new_state.clone(), true)?
    {
        return Ok(Err(reject_paid(20, PRICE)));
    }
    old_bag.push((slot, ITEM, 1));
    old_bag.sort_unstable();
    let Some(mut new_bag) = canonical_bag(&new_state, scope.now) else {
        return Ok(Err(reject_paid(20, PRICE)));
    };
    new_bag.sort_unstable();
    if old_bag != new_bag || new_state["cera"] != 0 {
        return Ok(Err(reject_paid(20, PRICE)));
    }
    let mut ack = vec![1, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(PRODUCT.to_le_bytes());
    ack.extend([0; 14]);
    let mut item = vec![0, 1, 0];
    item.extend(
        dof100_wire::InventoryRow153 {
            slot: slot as u16,
            template: ITEM as u32,
            quantity: 1,
            attributes: [0; 143],
        }
        .encode(),
    );
    crate::craft::NativeCraftView::read_display(&new_state)?.project_packet(0, 916, &mut item)?;
    let packets = vec![packet(1, 64, ack), packet(0, 916, item), wallet(0)];
    let saved = match store.save_native_cera_debit_stage(&c.snapshot, &next, PRICE) {
        Ok(v) => v,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Err(reject_paid(20, PRICE)));
        }
        Err(e) => return Err(e),
    };
    let row = saved
        .snapshot
        .characters
        .iter()
        .find(|r| r.id == c.row.id && r.account_id == c.row.account_id)
        .ok_or_else(invalid)?
        .clone();
    let authority = PaidEnvelope {
        row,
        globals: saved.snapshot.globals.clone(),
        revision: saved.snapshot.revision,
        slot,
    };
    Ok(Ok(Paid {
        saved,
        authority,
        packets,
    }))
}

pub(crate) fn give_body(body: &[u8]) -> Option<u8> {
    if body.len() != 18
        || body[..13].iter().any(|&b| b != 0)
        || body[13..17] != (ITEM as u32).to_le_bytes()
    {
        return None;
    }
    Some(body[17])
}
pub(crate) fn give(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
    proof: Option<&PaidEnvelope>,
    body: &[u8],
    receipt: &str,
    input: &str,
) -> Result<Result<Given, &'static str>, StoreError> {
    let Some(shares) = give_body(body) else {
        return Ok(Err(SHARES_INVALID));
    };
    let Some(mut c) = fresh_current(store, &scope)? else {
        return Ok(Err(STALE));
    };
    if shares != SHARES {
        return Ok(Err(SHARES_INVALID));
    }
    let Some(proof) = proof else {
        return Ok(Err(NO_HELD));
    };
    if proof.row != c.row
        || proof.revision != c.snapshot.revision
        || proof.globals != c.snapshot.globals
        || !first_envelope(&c)?
        || !wallet_exact(&c, 0)?
        || receipt.is_empty()
        || receipt.len() > 160
        || input.len() != 36
    {
        return Ok(Err(STALE));
    }
    let logical = source_selected_runtime(&c.snapshot, &c.row)?;
    let before = logical.state()?;
    let Some(mut bag) = canonical_bag(&before, scope.now) else {
        return Ok(Err(NO_HELD));
    };
    let held = bag
        .iter()
        .filter(|r| r.1 == ITEM)
        .copied()
        .collect::<Vec<_>>();
    if held != [(proof.slot, ITEM, 1)] || locked(&before, proof.slot) {
        return Ok(Err(NO_HELD));
    }
    bag.retain(|r| r.1 != ITEM);
    let spent = crate::period_inventory::write_remaining_inventory(&before, &bag, scope.now)?;
    if unrelated(before, false)? != unrelated(spent.clone(), false)? {
        return Ok(Err(NO_HELD));
    }
    let mut planned = logical;
    planned.state_json = spent.to_string();
    let physical = source_selected_physical(&c.snapshot, &planned)?;
    let next = commit_projection(&c.snapshot, &c.row, &physical, scope.now)?;
    let old = c.row.state()?;
    let after = next.state()?;
    let Some(mut old_bag) = canonical_bag(&old, scope.now) else {
        return Ok(Err(NO_HELD));
    };
    if old_bag
        .iter()
        .filter(|r| r.1 == ITEM)
        .copied()
        .collect::<Vec<_>>()
        != [(proof.slot, ITEM, 1)]
        || unrelated(old, false)? != unrelated(after.clone(), false)?
    {
        return Ok(Err(NO_HELD));
    }
    old_bag.retain(|r| r.1 != ITEM);
    old_bag.sort_unstable();
    let Some(mut after_bag) = canonical_bag(&after, scope.now) else {
        return Ok(Err(NO_HELD));
    };
    after_bag.sort_unstable();
    if old_bag != after_bag {
        return Ok(Err(NO_HELD));
    }
    let old_book = c.book.clone();
    let group_key = c.guild.to_string();
    let previous_circles = c.book["Groups"][&group_key]["Extension"]["Circles"].clone();
    let ext = &mut c.book["Groups"][&group_key]["Extension"];
    let ends = scope.now.checked_add(86400).ok_or_else(invalid)?;
    ext["Envelopes"] = json!([{"Id":1,"Item":ITEM,"Sender":c.row.name,"Shares":SHARES,"Total":TOTAL,"Ends":ends,"Takes":[]}]);
    ext["NextEnvelope"] = json!(2);
    ext["Revision"] = json!(1);
    ext["Receipts"][receipt] = json!({"Input":input,"Message":"公会红包已发送。","Value":1});
    normalize_extensions(&mut c.book, &c.roster, &c.snapshot.globals, scope.now)?;
    let mut observed = c.book.clone();
    let e = &mut observed["Groups"][&group_key]["Extension"];
    let prior = &old_book["Groups"][&group_key]["Extension"];
    for key in ["Revision", "NextEnvelope", "Envelopes", "Receipts"] {
        e[key] = prior[key].clone();
    }
    if observed != old_book {
        return Ok(Err(STALE));
    }
    let mut globals = c.snapshot.globals.clone();
    globals["Guilds"] = c.book;
    let mut ack = vec![1];
    ack.extend([0; 4]);
    ack.extend((ITEM as u32).to_le_bytes());
    ack.extend(1u32.to_le_bytes());
    let update =
        crate::ordinary3_pickup::item_update(&after, proof.slot, i64::from(u32::MAX), 0, 0)?;
    let packets = vec![packet(1, 1297, ack), packet(0, 14, update)];
    let saved = match store.save_native_world_stage(&c.snapshot, &next, &globals, true) {
        Ok(v) => v,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Err(SAVE_FAILURE));
        }
        Err(e) => return Err(e),
    };
    Ok(Ok(Given {
        saved,
        guild: c.guild,
        previous_circles,
        packets,
    }))
}

// F080: one first distinct ordinary recipient of the actual #558 paid
// envelope. No generic currency credit or second/share-chain activation.
const CLAIMED: &str = "该红包已领取、过期或领完。";
const MISSING: &str = "公会红包已不存在。";
const CLAIM_MESSAGE: &str = "红包奖励已保存到账号点券。";

pub(crate) fn claim_body(body: &[u8]) -> Option<u32> {
    if body.len() != 17 || body[..13].iter().any(|&b| b != 0) {
        return None;
    }
    Some(u32::from_le_bytes(body[13..17].try_into().ok()?))
}

/// Only the checked current-owner claim planner below can construct this
/// transaction input. The storage stage derives the owner wallet itself.
pub(crate) struct ClaimStage {
    next: CharacterRecord,
    guilds: Value,
    amount: i64,
}
impl ClaimStage {
    pub(crate) fn into_fields(self) -> (CharacterRecord, Value, i64) {
        (self.next, self.guilds, self.amount)
    }
}

fn original_receipt_key(key: &str, actor: u16, opcode: u16) -> bool {
    let parts = key.split(':').collect::<Vec<_>>();
    parts.len() == 5
        && parts[0].parse::<u16>().ok() == Some(actor)
        && parts[1].len() == 32
        && parts[1]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && parts[2].parse::<u64>().is_ok()
        && parts[3].parse::<u16>().is_ok()
        && parts[4].parse::<u16>().ok() == Some(opcode)
}

fn hex_input(body: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(body.len() * 2);
    for byte in body {
        write!(&mut out, "{byte:02X}").expect("writing to string cannot fail");
    }
    out
}

pub(crate) fn claim(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
    body: &[u8],
    receipt: &str,
    input: &str,
) -> Result<Result<Given, &'static str>, StoreError> {
    use crate::ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom};
    let Some(id) = claim_body(body) else {
        return Ok(Err(MISSING));
    };
    if scope.expected.account.id != scope.row.account_id
        || scope.expected.characters.len() != 1
        || scope.now <= 0
        || !original_receipt_key(receipt, scope.row.id, 1298)
        || input != hex_input(body)
    {
        return Ok(Err(STALE));
    }
    let (snapshot, roster) = match store.account_snapshot_with_all_characters(&scope.row.account_id)
    {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Err(STALE));
        }
        Err(e) => return Err(e),
    };
    if snapshot.revision != scope.expected.revision
        || snapshot.globals != scope.expected.globals
        || snapshot.account.id != scope.expected.account.id
        || snapshot.characters != scope.expected.characters
        || snapshot.characters.len() != 1
        || roster.len() != 2
        || crate::legacy_fixed::blocked(&snapshot.globals, &scope.row.account_id)
        || fixed_view_revision(&snapshot, &scope.row.account_id)?
            != fixed_view_revision(scope.expected, &scope.row.account_id)?
    {
        return Ok(Err(STALE));
    }
    let row = &snapshot.characters[0];
    let logical = source_selected_runtime(&snapshot, row)?;
    if row.id != scope.row.id
        || row.account_id != scope.row.account_id
        || (row != scope.row && logical != *scope.row)
        || row.level != 1
        || row.job != 2
    {
        return Ok(Err(STALE));
    }
    let Some(sender) = roster.iter().find(|r| r.id != row.id) else {
        return Ok(Err(STALE));
    };
    if sender.account_id == row.account_id || sender.level != 20 || sender.job != 0 {
        return Ok(Err(STALE));
    }
    let Some(raw) = snapshot.globals.get("Guilds").filter(|v| !v.is_null()) else {
        return Ok(Err(STALE));
    };
    let mut book = normalize_book(raw)?;
    if map(&book["People"])?.len() != 2
        || map(&book["Groups"])?.len() != 1
        || !book["Applications"]
            .as_object()
            .is_some_and(|m| m.is_empty())
    {
        return Ok(Err(STALE));
    }
    let current_member = &book["People"][row.id.to_string()];
    let guild = n(current_member, "Guild")?;
    let group_key = guild.to_string();
    let group = &book["Groups"][&group_key];
    if guild <= 0
        || n(group, "Id")? != guild
        || n(group, "Leader")? != i64::from(sender.id)
        || n(&book["People"][sender.id.to_string()], "Guild") != Ok(guild)
        || n(group, "Tier")? != 1
        || n(group, "Promotion")? != 0
        || n(group, "Funds")? != 0
        || n(group, "Wins")? != 0
        || n(group, "Crystals")? != 0
    {
        return Ok(Err(STALE));
    }
    let ext = &group["Extension"];
    for field in [
        "Permissions",
        "GradeNames",
        "Grades",
        "Facilities",
        "Circles",
        "Trainer",
    ] {
        if !map(&ext[field])?.is_empty() {
            return Ok(Err(STALE));
        }
    }
    if ext["Benefits"].as_array().is_none_or(|v| !v.is_empty()) {
        return Ok(Err(STALE));
    }
    let (day, _, _) = super::period(scope.now)?;
    let mut original = super::roll_member(super::member_defaults(), scope.now)?;
    original["Guild"] = json!(guild);
    original["Login"] = json!(day);
    original["Points"] = json!(100);
    original["Monthly"] = json!(100);
    original["Total"] = json!(100);
    if *current_member != original {
        return Ok(Err(STALE));
    }
    if id != 1 {
        return Ok(Err(MISSING));
    }
    let envelopes = ext["Envelopes"].as_array().ok_or_else(invalid)?;
    if envelopes.is_empty() {
        return Ok(Err(MISSING));
    }
    if envelopes.len() != 1 || n(ext, "NextEnvelope")? != 2 || n(ext, "NextCircle")? != 1 {
        return Ok(Err(STALE));
    }
    let envelope = &envelopes[0];
    let ends = n(envelope, "Ends")?;
    if n(envelope, "Id")? != 1
        || n(envelope, "Item")? != ITEM
        || envelope["Sender"].as_str() != Some(sender.name.as_str())
        || n(envelope, "Shares")? != i64::from(SHARES)
        || n(envelope, "Total")? != TOTAL
    {
        return Ok(Err(STALE));
    }
    let takes = envelope["Takes"].as_array().ok_or_else(invalid)?;
    if ends <= scope.now
        || takes
            .iter()
            .any(|t| t["Account"].as_str() == Some(row.account_id.as_str()))
    {
        return Ok(Err(CLAIMED));
    }
    if !takes.is_empty()
        || ends > scope.now.checked_add(86400).ok_or_else(invalid)?
        || n(ext, "Revision")? != 1
        || !map(&book["EnvelopeAccounts"])?.is_empty()
    {
        return Ok(Err(STALE));
    }
    let receipts = map(&ext["Receipts"])?;
    let mut original_give = [0u8; 18];
    original_give[13..17].copy_from_slice(&(ITEM as u32).to_le_bytes());
    original_give[17] = SHARES;
    let exact_send =
        json!({"Input":hex_input(&original_give),"Message":"公会红包已发送。","Value":1});
    if receipts.len() != 1
        || !receipts
            .iter()
            .any(|(k, v)| original_receipt_key(k, sender.id, 1297) && *v == exact_send)
    {
        return Ok(Err(STALE));
    }
    // Genuine first payer's prior receipt and contemporaneous physical
    // wallet/held consumption; no virtual prize or supplied amount.
    let sender_state = sender.state()?;
    let Some(sender_bag) = canonical_bag(&sender_state, scope.now) else {
        return Ok(Err(STALE));
    };
    if sender_state["cera"] != 0
        || snapshot.globals["AccountCera"][&sender.account_id] != 0
        || sender_bag.iter().any(|r| r.1 == ITEM)
        || row.state()?["cera"] != 0
        || logical.state()?["cera"] != 0
        || snapshot.globals["AccountCera"][&row.account_id] != 0
    {
        return Ok(Err(STALE));
    }
    // Source first share: Random.Shared.Next(1,min(3997,1600)).
    // Draw from trusted host entropy only after every genuine prerequisite.
    let amount = TrustedLootRandom.draw(DrawKind::NextRange, 1, 1600)?;
    let old_book = book.clone();
    let mut next = row.clone();
    let mut state = next.state()?;
    state["cera"] = json!(amount);
    next.state_json = state.to_string();
    let ext = &mut book["Groups"][&group_key]["Extension"];
    let previous_circles = ext["Circles"].clone();
    ext["Envelopes"][0]["Takes"] =
        json!([{"Account":row.account_id,"Name":row.name,"Amount":amount,"At":scope.now}]);
    ext["Receipts"][receipt] = json!({"Input":input,"Message":CLAIM_MESSAGE,"Value":amount});
    ext["Revision"] = json!(2);
    book["EnvelopeAccounts"][&row.account_id] = json!({"Day":day,"Spent":0,"Taken":1});
    normalize_extensions(&mut book, &roster, &snapshot.globals, scope.now)?;
    let mut observed = book.clone();
    let e = &mut observed["Groups"][&group_key]["Extension"];
    let prior = &old_book["Groups"][&group_key]["Extension"];
    for key in ["Revision", "Envelopes", "Receipts"] {
        e[key] = prior[key].clone();
    }
    observed["EnvelopeAccounts"] = old_book["EnvelopeAccounts"].clone();
    if observed != old_book {
        return Ok(Err(STALE));
    }
    let saved = match store.save_native_guild_envelope_claim_stage(
        &snapshot,
        ClaimStage {
            next,
            guilds: book,
            amount,
        },
    ) {
        Ok(v) => v,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Err(SAVE_FAILURE));
        }
        Err(e) => return Err(e),
    };
    let mut ack = vec![1];
    ack.extend([0; 8]);
    ack.extend((amount as u32).to_le_bytes());
    Ok(Ok(Given {
        saved,
        guild,
        previous_circles,
        packets: vec![packet(1, 1298, ack)],
    }))
}
