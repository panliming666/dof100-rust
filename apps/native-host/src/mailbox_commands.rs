//! C96 inbox projection and C134 header mutations over the authoritative auction
//! document. Header edits never grant assets or change a character's inventory.
use crate::{
    mailbox::{default_document, recipient_account},
    store::{
        CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError,
    },
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[path = "mailbox_commands/mail_record.rs"]
pub mod mail_record;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn number(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or_default()
}
fn flag(v: &Value, key: &str) -> bool {
    v[key].as_bool().unwrap_or_default()
}
fn string<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn items(v: &Value) -> &[Value] {
    v["Items"].as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn id(v: &Value) -> u64 {
    v["Id"].as_u64().unwrap_or_default()
}
fn recipient(v: &Value, row: &CharacterRecord, now: i64) -> bool {
    number(v, "ToCharId") == i64::from(row.id)
        && recipient_account(v).is_ok_and(|owner| owner.is_empty() || owner == row.account_id)
        && number(v, "ExpiresAt") > now
}
fn wallet(v: &Value) -> bool {
    !flag(v, "Claimed")
        && !flag(v, "GoldClaimed")
        && (number(v, "Gold") > 0 || number(v, "Cera") > 0)
}
fn has_value(v: &Value) -> bool {
    !flag(v, "Claimed") && (wallet(v) || items(v).iter().any(|a| !flag(a, "Claimed")))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Kinds {
    equipment: BTreeSet<u32>,
    pet: BTreeSet<u32>,
}
fn fresh_row(item: i64, count: i64) -> Result<[u8; 153], StoreError> {
    static KINDS: OnceLock<Kinds> = OnceLock::new();
    let kinds = KINDS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../resources/native-entry/mailbox-item-kinds.json"
        ))
        .expect("pinned mailbox catalog")
    });
    let mut row = [0u8; 153];
    let item = item as u32;
    row[2..6].copy_from_slice(&item.to_le_bytes());
    if kinds.pet.contains(&item) {
        row[6..10].copy_from_slice(&1u32.to_le_bytes());
        row[22..26].fill(255);
        return Ok(row);
    }
    let gear = kinds.equipment.contains(&item)
        || matches!(item / 1_000_000, 100 | 101 | 102 | 104 | 106 | 108 | 109);
    let amount = if gear {
        999_999_998
    } else {
        count.clamp(1, i64::from(u32::MAX)) as u32
    };
    row[6..10].copy_from_slice(&amount.to_le_bytes());
    row[11..13].copy_from_slice(&45u16.to_le_bytes());
    row[13] = u8::from(gear);
    Ok(row)
}

fn dstr(out: &mut Vec<u8>, val: &str, max: usize) -> Result<(), StoreError> {
    let mut raw = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(val)
        .map_err(|_| invalid())?;
    raw.truncate(max); // Source truncates bytes, even midway through the final character.
    out.extend((raw.len() as u32).to_le_bytes());
    out.extend(raw);
    Ok(())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) fn activity(
    out: &mut Vec<EntryPacket>,
    msg: &str,
    feedback: bool,
) -> Result<(), StoreError> {
    let mut b = vec![2];
    dstr(&mut b, msg, 1000)?;
    if feedback {
        let mut short = b.clone();
        short[0] = 3;
        out.push(packet(0, 488, b));
        out.push(packet(0, 488, short));
    } else {
        out.push(packet(0, 488, b));
    }
    Ok(())
}
pub(crate) fn activity_short(out: &mut Vec<EntryPacket>, msg: &str) -> Result<(), StoreError> {
    let mut body = vec![3];
    dstr(&mut body, msg, 1000)?;
    out.push(packet(0, 488, body));
    Ok(())
}
fn online_mail(v: &Value) -> bool {
    !v["OnlineProof"].is_null()
        || number(v, "FruitBox") != 0
        || string(v, "Sender") == "累积在线得好礼"
        || (string(v, "Sender") == "探险迷妹" && string(v, "Title") == "黄金之沙 神秘之瞳")
        || (string(v, "Sender") == "卡妮娜" && string(v, "Title").starts_with("在线福利 · "))
}
fn online_prize(m: &Value, event: i64, item: i64, count: i64) -> bool {
    let title = string(m, "Title");
    let sender = string(m, "Sender");
    match event {
        2347 => [490008930, 490008931, 490008932, 490008933]
            .iter()
            .position(|i| *i == number(m, "FruitBox"))
            .is_some_and(|k| {
                item == number(m, "FruitBox")
                    && count == 1
                    && sender == "卡妮娜"
                    && title == format!("在线福利 · {}分钟", (k + 1) * 30)
            }),
        2403 => {
            sender == "探险迷妹"
                && title == "黄金之沙 神秘之瞳"
                && count == 1
                && [
                    490009802, 490009803, 490009804, 490009805, 490009770, 490009771,
                ]
                .contains(&item)
        }
        313 => {
            sender == "累积在线得好礼"
                && (0..4).any(|k| {
                    let daily = [490021322, 490021775, 490021625, 490021324][k];
                    let period = [
                        (490021328, 1),
                        (490021324, 5),
                        (490021330, 1),
                        (490021464, 1),
                    ][k];
                    (title == format!("在线 {} 分钟", (k + 1) * 30) && item == daily && count == 1)
                        || (title == format!("累积在线 {} 天", (k + 1) * 5)
                            && (item, count) == period)
                })
        }
        _ => false,
    }
}
fn align(
    mails: &mut [Value],
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<usize, StoreError> {
    let mut repaired = 0;
    // C# AlignOnlineLetters first restores only provable timer letters.
    for m in mails.iter_mut() {
        if flag(m, "Claimed")
            || number(m, "Gold") != 0
            || number(m, "Cera") != 0
            || string(m, "ToAccount") != row.account_id
            || !recipient(m, row, now)
        {
            continue;
        }
        let proof = &m["OnlineProof"];
        let (item, count) = if !proof.is_null() {
            if proof["MailId"].as_u64() != Some(id(m))
                || number(proof, "Created") != number(m, "CreatedAt")
                || number(proof, "Character") != i64::from(row.id)
                || string(proof, "Account") != row.account_id
                || !online_prize(
                    m,
                    number(proof, "Event"),
                    number(proof, "Item"),
                    number(proof, "Quantity"),
                )
            {
                continue;
            }
            (number(proof, "Item"), number(proof, "Quantity"))
        } else {
            let item = number(m, "FruitBox");
            if item == 0 || !online_prize(m, 2347, item, 1) {
                continue;
            }
            (item, 1)
        };
        if items(m).is_empty() {
            m["Items"] = json!([{"RawItem":STANDARD.encode(fresh_row(item,count)?),"Transfer":null,"ItemId":item,"Count":count,"Claimed":false}]);
            repaired += 1;
        } else if items(m).len() == 1 {
            let one = &items(m)[0];
            if !flag(one, "Claimed")
                && one["GmGear"].is_null()
                && number(one, "ItemId") == item
                && number(one, "Count") == count
            {
                let raw = one["RawItem"]
                    .as_str()
                    .and_then(|s| STANDARD.decode(s).ok());
                if !raw.is_some_and(|b| {
                    b.len() == 153
                        && b[2..6] == (item as u32).to_le_bytes()
                        && b[6..10] == (count as u32).to_le_bytes()
                }) {
                    m["Items"][0]["RawItem"] = json!(STANDARD.encode(fresh_row(item, count)?));
                    repaired += 1;
                }
            }
        }
    }
    let state = row.state()?;
    if let Some(receipts) = state["mail_receipts"].as_object() {
        // Source AlignInbox first repairs provable online mail, then checks
        // the literal key in the actual role returned by FindCharacter. A
        // zero/blocked shared pool keeps historical physical bytes; a positive
        // pool exposes the source's reserialized logical inventory view.
        if !row.state_json.contains("\"mail_receipts\"")
            && !crate::selection_switch::source_selected_runtime(snapshot, row)?
                .state_json
                .contains("\"mail_receipts\"")
        {
            return Ok(repaired);
        }
        for m in mails {
            if !recipient(m, row, now) || flag(m, "Claimed") {
                continue;
            }
            let prefix = format!("{}/{}/", id(m), number(m, "CreatedAt"));
            let live = |suffix: &str| {
                receipts
                    .get(&format!("{prefix}{suffix}"))
                    .and_then(Value::as_i64)
                    .is_some_and(|until| until > now)
            };
            let mut changed = false;
            if let Some(attachments) = m["Items"].as_array_mut() {
                for (i, a) in attachments.iter_mut().enumerate() {
                    if !flag(a, "Claimed") && live(&i.to_string()) {
                        a["Claimed"] = json!(true);
                        changed = true;
                    }
                }
            }
            if wallet(m) && live("wallet") {
                m["GoldClaimed"] = json!(true);
                changed = true;
            }
            if changed {
                m["Read"] = json!(true);
                m["Claimed"] = json!(!has_value(m));
                repaired += 1;
            }
        }
    }
    Ok(repaired)
}

pub struct InboxPage {
    pub outside: usize,
    pub unread: usize,
    pub waiting: usize,
    pub body: Vec<u8>,
}
pub fn inbox_page(doc: &Value, row: &CharacterRecord, now: i64) -> Result<InboxPage, StoreError> {
    let mut all = doc["Mails"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|m| recipient(m, row, now))
        .collect::<Vec<_>>();
    all.sort_by_key(|m| {
        (
            std::cmp::Reverse(has_value(m)),
            std::cmp::Reverse(number(m, "CreatedAt")),
        )
    });
    let mut visible = 0;
    let mut rows = 0;
    for m in &all {
        let need = if has_value(m) {
            items(m)
                .iter()
                .filter(|x| !flag(x, "Claimed"))
                .count()
                .max(1)
        } else {
            0
        };
        if visible >= 50 || (rows > 0 && rows + need > 255) {
            break;
        }
        visible += 1;
        rows += need;
    }
    let mut body = vec![0, 0];
    let mut summaries = 0;
    for m in &all[..visible] {
        let gold = if wallet(m) {
            let n = number(m, "Gold");
            if n > 0 { n } else { number(m, "Cera") }
        } else {
            0
        };
        let mut first = true;
        for (i, a) in items(m).iter().enumerate() {
            if flag(m, "Claimed") || flag(a, "Claimed") {
                continue;
            }
            if summaries >= 255 {
                break;
            }
            let claim = id(m).wrapping_mul(1000).wrapping_add(i as u64 + 1);
            let item = number(a, "ItemId");
            let raw = if item <= 0 {
                None
            } else if a["RawItem"].is_null() {
                Some(fresh_row(item, number(a, "Count"))?)
            } else {
                Some(
                    STANDARD
                        .decode(a["RawItem"].as_str().ok_or_else(invalid)?)
                        .map_err(|_| invalid())?
                        .try_into()
                        .map_err(|_| invalid())?,
                )
            };
            summary(
                &mut body,
                m,
                claim,
                item,
                if first { gold } else { 0 },
                raw,
                now,
            )?;
            first = false;
            summaries += 1;
        }
        if first && gold > 0 && summaries < 255 {
            summary(&mut body, m, id(m), 0, gold, None, now)?;
            summaries += 1;
        }
        if summaries >= 255 {
            break;
        }
    }
    body[0] = summaries as u8;
    body.extend(0u16.to_le_bytes());
    body.extend((visible as u16).to_le_bytes());
    for m in &all[..visible] {
        body.extend(id(m).to_le_bytes());
        body.extend(0u32.to_le_bytes());
        dstr(&mut body, string(m, "Sender"), 29)?;
        let mut text = string(m, "Body").to_owned();
        if online_mail(m) {
            if flag(m, "Claimed")
                || !items(m).is_empty() && items(m).iter().all(|a| flag(a, "Claimed"))
            {
                text = format!("【附件已领取】{text}");
            } else if items(m).is_empty() {
                text = format!("【当前没有可领取的附件】{text}");
            }
        }
        dstr(&mut body, &text, 511)?;
        body.extend((number(m, "CreatedAt") as u32).to_le_bytes());
        body.extend((if flag(m, "Read") { 2u16 } else { 1 }).to_le_bytes());
        body.push(0);
    }
    Ok(InboxPage {
        outside: all.len() - visible,
        unread: all.iter().filter(|m| !flag(m, "Read")).count(),
        waiting: all[visible..].iter().filter(|m| has_value(m)).count(),
        body,
    })
}

fn summary(
    body: &mut Vec<u8>,
    m: &Value,
    claim: u64,
    item: i64,
    gold: i64,
    raw: Option<[u8; 153]>,
    now: i64,
) -> Result<(), StoreError> {
    body.extend(claim.to_le_bytes());
    body.extend(0u32.to_le_bytes());
    dstr(body, string(m, "Sender"), 29)?;
    body.extend((gold as u32).to_le_bytes());
    body.extend((item as u32).to_le_bytes());
    let mut summary = [0u8; 16];
    if let Some(raw) = raw {
        summary[0] = 1;
        summary[1..5].copy_from_slice(&raw[6..10]);
        summary[5..7].copy_from_slice(&raw[11..13]);
        summary[7] = raw[13];
        summary[8..16].copy_from_slice(&raw[14..22]);
        body.extend(summary);
        body.extend(raw);
    } else {
        body.extend([0u8; 169]);
    }
    body.extend((number(m, "ExpiresAt").saturating_sub(now).max(0) as u32).to_le_bytes());
    body.extend(id(m).to_le_bytes());
    body.push(0);
    Ok(())
}
fn parse_state(body: &[u8]) -> Option<(Vec<u64>, u16)> {
    let count = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
    if !(1..=100).contains(&count) || body.len() != 4 + 8 * count + 2 {
        return None;
    }
    let state = u16::from_le_bytes(body[4 + 8 * count..].try_into().ok()?);
    if !matches!(state, 0 | 2 | 3) {
        return None;
    }
    let mut seen = BTreeSet::new();
    let ids = body[4..4 + 8 * count]
        .chunks_exact(8)
        .map(|b| u64::from_le_bytes(b.try_into().expect("exact chunk")))
        .filter(|id| seen.insert(*id))
        .collect();
    Some((ids, state))
}

/// Production dispatch. A rejected document CAS cannot produce a successful
/// state ACK; the subsequent inbox page comes from the original header view.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut shared = None;
    let mut pending = BTreeSet::new();
    execute_inner(
        store,
        selected,
        opcode,
        body,
        now,
        InboxAuthority {
            shared: &mut shared,
            pending: &mut pending,
            live: false,
        },
    )
}

/// Live handler and entry/claim/card paths use the same process cache. Do
/// not reload an older SQL payload at the same revision (C71 can leave the
/// original source with an intentional runtime-only document difference).
pub(crate) fn execute_shared(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    now: i64,
    shared: &mut Option<JourneyDocument>,
    pending: &mut BTreeSet<(u16, String)>,
) -> Result<Vec<EntryPacket>, StoreError> {
    execute_inner(
        store,
        selected,
        opcode,
        body,
        now,
        InboxAuthority {
            shared,
            pending,
            live: true,
        },
    )
}
struct InboxAuthority<'a> {
    shared: &'a mut Option<JourneyDocument>,
    pending: &'a mut BTreeSet<(u16, String)>,
    live: bool,
}
fn execute_inner(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    now: i64,
    authority: InboxAuthority<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let InboxAuthority {
        shared,
        pending,
        live,
    } = authority;
    if !matches!(opcode, 96 | 134) {
        return Err(invalid());
    }
    let fail = || vec![packet(1, opcode, vec![0, 20, 0])];
    let Some(selected) = selected else {
        return Ok(fail());
    };
    let edit = if opcode == 134 {
        let Some(e) = parse_state(body) else {
            return Ok(fail());
        };
        Some(e)
    } else {
        None
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|x| x.id == selected.id) else {
        return Ok(Vec::new());
    };
    if shared.is_none() {
        if live {
            crate::ordinary3_session::initialize_shared_auction_cache(store, &snapshot, shared)?;
        } else {
            *shared = Some(store.load_journey_document()?);
        }
    }
    let previous = shared.as_ref().ok_or_else(invalid)?.clone();
    let mut doc = previous.document.clone().unwrap_or_else(default_document);
    let mail = doc["Mails"].as_array_mut().ok_or_else(invalid)?;
    let repaired = align(mail, &snapshot, row, now)?;
    let mut changed = repaired > 0;
    if opcode == 96 {
        let before = mail.len();
        mail.retain(|m| number(m, "ExpiresAt") > now);
        changed |= mail.len() != before;
    }
    let owner = (row.id, row.account_id.clone());
    if changed {
        pending.insert(owner.clone());
    }
    let mut applied = Vec::new();
    let mut state_failed = false;
    let mut saved = false;
    if let Some((ids, state)) = edit {
        let mut staged = doc.clone();
        let mail = staged["Mails"].as_array_mut().ok_or_else(invalid)?;
        for id_ in ids {
            let Some(pos) = mail
                .iter()
                .position(|m| id(m) == id_ && recipient(m, row, now))
            else {
                continue;
            };
            let m = &mut mail[pos];
            if state == 0 {
                if !flag(m, "Claimed")
                    && (number(m, "Gold") > 0 || number(m, "Cera") > 0 || !items(m).is_empty())
                {
                    continue;
                }
                mail.remove(pos);
            } else if state == 2 {
                m["Read"] = json!(true);
            } else {
                m["Saved"] = json!(true);
            }
            applied.push((id_, state));
        }
        if !applied.is_empty() {
            match store.commit_auction_document(&previous, staged.clone()) {
                Ok(committed) => {
                    doc = staged;
                    *shared = Some(committed);
                    pending.clear();
                    saved = true;
                }
                Err(_) => {
                    applied.clear();
                    state_failed = true;
                }
            }
        }
    }
    if !saved {
        // Source AlignInbox/expiry changes already happened in the runtime
        // cache even if their header save failed; keep the original revision.
        if changed && live {
            *shared = Some(JourneyDocument {
                revision: previous.revision,
                document: Some(doc.clone()),
            });
        }
        if !pending.contains(&owner) {
            saved = true;
        } else if let Ok(committed) = store.commit_auction_document(&previous, doc.clone()) {
            *shared = Some(committed);
            pending.clear();
            saved = true;
        }
    }
    let page = inbox_page(&doc, row, now)?;
    let mut ack = vec![1];
    if opcode == 96 {
        ack.extend((page.outside.min(i16::MAX as usize) as u16).to_le_bytes());
    } else {
        ack.extend((applied.len() as u32).to_le_bytes());
        for (id, state) in applied {
            ack.extend(id.to_le_bytes());
            ack.extend(state.to_le_bytes());
        }
    }
    let mut out = vec![
        packet(1, opcode, ack),
        packet(0, 97, page.body),
        packet(
            0,
            99,
            (page.unread.min(u16::MAX as usize) as u16)
                .to_le_bytes()
                .to_vec(),
        ),
    ];
    if !saved {
        activity(
            &mut out,
            "邮箱 · 邮件状态尚未保存，重新打开时会按到账记录核对。已经到账的奖励无需再领。",
            true,
        )?;
    } else if repaired > 0 {
        activity(
            &mut out,
            &format!("邮箱 · 已按投递和到账记录核对 {repaired} 项附件状态。"),
            false,
        )?;
    }
    if page.waiting > 0 {
        activity(
            &mut out,
            &format!(
                "邮箱 · 另有 {} 封待领。领完本页的附件或余额，后面的信会自动显示。",
                page.waiting
            ),
            true,
        )?;
    }
    if state_failed {
        activity(&mut out, "邮箱 · 邮件状态修改未保存，请重新操作。", true)?;
    }
    Ok(out)
}

/// C95 accepts a trailing suffix like the source and consumes each distinct
/// live claim ID once. For now the production caller admits the wallet-only
/// and source-verified plain stack families; other attachments keep all their
/// value until a complete dedicated placement implementation is available.
fn claim_ids(body: &[u8]) -> Option<Vec<u64>> {
    let count = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
    if !(1..=100).contains(&count) || body.len() < 4 + count * 8 {
        return None;
    }
    let mut seen = BTreeSet::new();
    Some(
        body[4..4 + count * 8]
            .chunks_exact(8)
            .map(|x| u64::from_le_bytes(x.try_into().expect("exact chunk")))
            .filter(|id| seen.insert(*id))
            .collect(),
    )
}
fn find_claim(
    mails: &[Value],
    claim: u64,
    row: &CharacterRecord,
    now: i64,
) -> Option<(usize, Option<usize>)> {
    let mut whole = None;
    for (at, m) in mails.iter().enumerate() {
        if !recipient(m, row, now) || flag(m, "Claimed") {
            continue;
        }
        if id(m) == claim {
            whole = Some((at, None));
        }
        let Some(base) = id(m).checked_mul(1000) else {
            continue;
        };
        let Some(index) = claim
            .checked_sub(base)
            .and_then(|v| v.checked_sub(1))
            .and_then(|v| usize::try_from(v).ok())
        else {
            continue;
        };
        if items(m).get(index).is_some_and(|a| !flag(a, "Claimed")) {
            return Some((at, Some(index)));
        }
    }
    whole
}
fn balance(state: &Value, key: &str) -> i64 {
    state[key]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .map_or(0, |v| i64::from(v.max(0)))
}
pub struct MailClaim {
    pub coin_credited: bool,
    pub prepared: Option<crate::store::PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}

// Verified untimed ordinary-source families and the separately screened
// ordinary-mail material catalog. Arbitrary item IDs, specialized inventory
// and unverified receipt-name families remain outside this path.
fn ordinary_recovery(item: i64) -> bool {
    matches!(item, 8474 | 1107 | 1113)
}
fn plain_range(item: i64) -> Option<i32> {
    match item {
        1065 | 6002 | 6004 | 490022652..=490022658 | 490022661 | 490022662 => Some(65),
        _ if ordinary_recovery(item) => Some(65),
        3027 | 3028 | 3030 | 3142 | 3151 | 3156 | 10002610 | 10002617 => Some(121),
        3610 | 3619 => Some(233),
        _ => crate::plain_material_catalog::mail_lookup(item).map(|entry| entry.start),
    }
}
fn selected_attachments(mail: &Value, index: Option<usize>) -> Vec<usize> {
    items(mail)
        .iter()
        .enumerate()
        .filter(|(i, a)| !flag(a, "Claimed") && index.is_none_or(|at| at == *i))
        .map(|(i, _)| i)
        .collect()
}
fn selected_wallet(mail: &Value, index: Option<usize>) -> bool {
    wallet(mail)
        && (index.is_none() || index == items(mail).iter().position(|a| !flag(a, "Claimed")))
}
const DANJIN_COIN: i64 = 490026073;
fn journey_coin_letter(mail: &Value, i: usize) -> bool {
    i == 0
        && items(mail).len() == 1
        && number(mail, "Gold") == 0
        && number(mail, "Cera") == 0
        && string(mail, "Sender") == "土罐"
        && string(mail, "Title") == "阿拉德流浪之旅"
        && string(mail, "Body") == "[与土罐携手 阿拉德流浪之旅]活动奖励已送达， 请注意查收。"
        && number(&items(mail)[0], "ItemId") == DANJIN_COIN
}
// Weekly attendance original standard letters (FestivalRules.WeekStamps
// and TotalStamps). This grants only the already-delivered unopened object;
// C160/C510 box contents and C44 target actions are separate source routes.
fn attendance_item(item: i64) -> Option<(&'static str, i64)> {
    Some(match item {
        490022652 => ("第1周签到礼盒", 1),
        490022653 => ("第2周签到礼盒", 1),
        490022654 => ("第3周签到礼盒", 1),
        490022655 => ("第4周签到礼盒", 1),
        490022656 => ("第5周签到礼盒", 1),
        490022657 => ("第6周签到礼盒", 1),
        490022658 => ("第7周签到礼盒", 1),
        490022661 => ("Lv100史诗跨界石", 2),
        490022662 => ("Lv100史诗自选礼盒 (武器除外)", 1),
        _ => return None,
    })
}
fn attendance_letter(mail: &Value, i: usize) -> bool {
    i == 0
        && items(mail).len() == 1
        && number(mail, "Gold") == 0
        && number(mail, "Cera") == 0
        && string(mail, "Sender") == "赛丽亚"
        && string(mail, "Title") == "周周惊喜乐开怀"
        && string(mail, "Body") == "[周周惊喜乐开怀] 签到奖励已送达，请查收。"
        && number(mail, "ExpiresAt").checked_sub(number(mail, "CreatedAt")) == Some(30 * 86400)
        && attendance_item(number(&items(mail)[0], "ItemId"))
            .is_some_and(|(_, count)| number(&items(mail)[0], "Count") == count)
}
fn mail_item_name(item: i64) -> String {
    attendance_item(item)
        .map(|(name, _)| name.to_owned())
        .unwrap_or_else(|| format!("物品 {item}"))
}
// Original dedicated stock contains this legacy stone. Accept only an
// existing canonical dedicated attachment with no supplemental item state;
// unknown or timed raw formats must remain unclaimed.
const RAW_MAIL_STONE: i64 = 100400000;
fn raw_stone(mail: &Value, i: usize) -> Option<Vec<u8>> {
    let a = &items(mail)[i];
    if number(a, "ItemId") != RAW_MAIL_STONE
        || items(mail).len() != 1
        || !a["Transfer"].is_null()
        || !a["GmGear"].is_null()
        || online_mail(mail)
    {
        return None;
    }
    let raw = STANDARD.decode(a["RawItem"].as_str()?).ok()?;
    (raw.len() == 153
        && raw[2..6] == (RAW_MAIL_STONE as u32).to_le_bytes()
        && raw[6..10] == 999999998u32.to_le_bytes()
        && raw[10..114].iter().all(|&x| x == 0)
        && raw[117..].iter().all(|&x| x == 0))
    .then_some(raw)
}
fn place_raw_stone(state: &mut Value, raw: &[u8], count: i64) -> Result<(), ClaimIssue> {
    let fail = |reason| ClaimIssue {
        item: RAW_MAIL_STONE,
        tab: 0,
        reason,
    };
    let camps = &raw[114..117];
    if count != 1
        || camps.iter().any(|c| !(1..=5).contains(c))
        || camps.iter().collect::<BTreeSet<_>>().len() != 3
    {
        return Err(fail("请核对附件资料或数量"));
    }
    let mut inventory = match state.get("talisman_inventory").filter(|v| !v.is_null()) {
        None => Vec::new(),
        Some(v) => v
            .as_array()
            .cloned()
            .ok_or_else(|| fail("请核对附件资料或数量"))?,
    };
    let mut used = BTreeSet::new();
    for item in &inventory {
        let Some(slot) = item["Slot"].as_i64() else {
            return Err(fail("请核对附件资料或数量"));
        };
        if !used.insert(slot) || !(0..=319).contains(&slot) || item["Item"].as_u64().is_none() {
            return Err(fail("请核对附件资料或数量"));
        }
    }
    let Some(slot) = (0..80).find(|slot| !used.contains(slot)) else {
        return Err(fail("护石栏没有足够空位"));
    };
    inventory.push(json!({"Slot":slot,"Item":RAW_MAIL_STONE,"Sockets":STANDARD.encode(camps)}));
    state["talisman_inventory"] = json!(inventory);
    Ok(())
}
// Only original, already-delivered plain pet food. No raw instance,
// transfer metadata, online proof reconstruction or new mail creation.
// Source GiftCatalog.CreatureConsumableIds contains exactly these three.
fn pet_food_template(item: i64) -> bool {
    matches!(item, 24..=26)
}
fn plain_pet_food(mail: &Value, i: usize) -> bool {
    let a = &items(mail)[i];
    items(mail).len() == 1
        && pet_food_template(number(a, "ItemId"))
        && a["RawItem"].is_null()
        && a["Transfer"].is_null()
        && a["GmGear"].is_null()
        && !online_mail(mail)
}
pub(crate) fn grant_jar_food(state: &mut Value, count: i64) -> bool {
    place_pet_food(state, 24, count).is_ok()
}
fn place_pet_food(state: &mut Value, item: i64, count: i64) -> Result<(), ClaimIssue> {
    let fail = |reason| ClaimIssue {
        item,
        tab: 0,
        reason,
    };
    let capacity = || fail("宠物消耗品栏没有足够空位或超过叠加上限");
    if !pet_food_template(item) || !(1..=i64::from(i32::MAX)).contains(&count) {
        return Err(fail("请核对附件资料或数量"));
    }
    let mut pets = match state.get("pet_inventory").filter(|v| !v.is_null()) {
        None => Vec::new(),
        Some(v) => v
            .as_array()
            .cloned()
            .ok_or_else(|| fail("请核对附件资料或数量"))?,
    };
    let mut slots = BTreeSet::new();
    let mut creatures = BTreeSet::new();
    for p in &pets {
        let slot = p["Slot"]
            .as_i64()
            .filter(|s| matches!(*s,0..=271|1000|1001|1027..=1029))
            .ok_or_else(|| fail("请核对附件资料或数量"))?;
        let serial = p["Serial"]
            .as_u64()
            .filter(|&n| (1..=u64::from(u32::MAX)).contains(&n))
            .ok_or_else(|| fail("请核对附件资料或数量"))?;
        let valid_item = p["Item"]
            .as_u64()
            .is_some_and(|n| (1..=u64::from(u32::MAX)).contains(&n));
        if !valid_item
            || !slots.insert(slot)
            || (matches!(slot, 0..=159 | 1000 | 1001) && !creatures.insert(serial))
        {
            return Err(fail("请核对附件资料或数量"));
        }
    }
    if let Some(existing) = pets.iter_mut().find(|p| {
        p["Slot"].as_i64().is_some_and(|v| (216..=271).contains(&v)) && number(p, "Item") == item
    }) {
        let quantity = number(existing, "Serial")
            .checked_add(count)
            .filter(|n| *n <= i64::from(i32::MAX))
            .ok_or_else(capacity)?;
        existing["Serial"] = json!(quantity);
    } else {
        if pets.len() >= 277 {
            return Err(capacity());
        }
        let slot = (216..=271)
            .find(|s| !slots.contains(s))
            .ok_or_else(capacity)?;
        pets.push(json!({"Slot":slot,"Item":item,"Serial":count,"Name":"",
            "Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}));
    }
    state["pet_inventory"] = json!(pets);
    Ok(())
}
// Source-confirmed ordinary non-myth equipment, already present in the
// recipient's letter. Do not interpret raw or transfer records, generated
// attributes, or unidentified/timed templates as ordinary fresh objects.
// Only explicit, source-confirmed ordinary free-binding templates, with
// matching wear metadata and repair limits. No raw, transfer, voucher, or
// named/dedicated attachment is promoted by the catalog.
fn gear_mail_catalog() -> Option<std::collections::BTreeMap<i64, u16>> {
    use std::io::Read;
    let bytes = include_bytes!("../resources/native-entry/ordinary-gear-mail-catalog.tsv.gz");
    let mut data = String::new();
    flate2::read::GzDecoder::new(bytes.as_slice())
        .take(262145)
        .read_to_string(&mut data)
        .ok()?;
    if data.len() > 262144 {
        return None;
    }
    let mut lines = data.lines();
    if lines.next()? != "schema=1"
        || lines.next()? != "source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        || lines.next()? != "item\tinternal\tdurability"
    {
        return None;
    }
    let mut rows = std::collections::BTreeMap::new();
    let mut last = 0;
    for line in lines {
        let mut fields = line.split('\t');
        let item: i64 = fields.next()?.parse().ok()?;
        let internal: i32 = fields.next()?.parse().ok()?;
        let durability: u16 = fields.next()?.parse().ok()?;
        if fields.next().is_some()
            || item <= last
            || !(10000..1000000).contains(&item)
            || !matches!(internal, 11..=16 | 21..=23)
            || ((21..=23).contains(&internal) != (durability == 0))
            || crate::ordinary_armor_catalog::lookup(item)?.internal != internal
            || crate::period_inventory::classify(item) != 0
            || crate::repair_catalog::max_durability(item as u32).ok() != Some(durability)
        {
            return None;
        }
        last = item;
        rows.insert(item, durability);
    }
    (rows.len() == 2834).then_some(rows)
}
fn gear_mail_durability(item: i64) -> Option<u16> {
    static CATALOG: OnceLock<Option<std::collections::BTreeMap<i64, u16>>> = OnceLock::new();
    CATALOG
        .get_or_init(gear_mail_catalog)
        .as_ref()?
        .get(&item)
        .copied()
}
fn plain_gear(mail: &Value, i: usize) -> bool {
    let a = &items(mail)[i];
    items(mail).len() == 1
        && gear_mail_durability(number(a, "ItemId")).is_some()
        && a["RawItem"].is_null()
        && a["Transfer"].is_null()
        && a["GmGear"].is_null()
        && !online_mail(mail)
}
fn place_plain_gear(state: &Value, bag: &mut Vec<(i32, i64, i64)>, item: i64, count: i64) -> bool {
    let end = 40 + crate::tutorial_flags::expansion(state);
    let used = bag.iter().map(|r| r.0).collect::<BTreeSet<_>>();
    if gear_mail_durability(item).is_none()
        || count <= 0
        || count > i64::from(end - 8)
        || used.len() != bag.len()
    {
        return false;
    }
    let free = (9..=end)
        .filter(|slot| !used.contains(slot) && !crate::tutorial_flags::locked(state, *slot))
        .take(count as usize)
        .collect::<Vec<_>>();
    if free.len() != count as usize {
        return false;
    }
    bag.extend(free.into_iter().map(|slot| (slot, item, 1)));
    true
}
fn plain_recovery_attachment(mail: &Value, i: usize) -> bool {
    let a = &items(mail)[i];
    items(mail).len() == 1
        && !string(mail, "ToAccount").is_empty()
        && mail["Gold"].as_i64() == Some(0)
        && mail["Cera"].as_i64() == Some(0)
        && !online_mail(mail)
        && mail.as_object().is_some_and(|fields| {
            fields.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "FruitBox"
                        | "OnlineProof"
                        | "Id"
                        | "ToCharId"
                        | "ToAccount"
                        | "Sender"
                        | "Title"
                        | "Body"
                        | "Gold"
                        | "Cera"
                        | "Items"
                        | "CreatedAt"
                        | "ExpiresAt"
                        | "Read"
                        | "Claimed"
                        | "GoldClaimed"
                        | "Saved"
                )
            })
        })
        && a.as_object().is_some_and(|fields| {
            fields.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "RawItem" | "Transfer" | "GmGear" | "ItemId" | "Count" | "Claimed"
                )
            })
        })
        && a["Claimed"].as_bool() == Some(false)
        && a["ItemId"].as_i64().is_some_and(ordinary_recovery)
        && a["Count"].as_i64().is_some()
}
// Journal overflow contains one ordinary, untimed roll. Use the same
// stack limits and tab rules on collection as on the original draw.
fn jar_letter(mail: &Value, i: usize) -> bool {
    let [a] = items(mail) else { return false };
    i == 0
        && string(mail, "Sender") == "土罐"
        && string(mail, "Title") == "土罐的袖珍罐"
        && number(mail, "Gold") == 0
        && number(mail, "Cera") == 0
        && !flag(a, "Claimed")
        && a["RawItem"].is_null()
        && a["Transfer"].is_null()
        && a["GmGear"].is_null()
        && crate::classic_jar::mail_reward(number(a, "ItemId"), number(a, "Count"))
}
fn allowed_plain_attachment(mail: &Value, i: usize) -> bool {
    let a = &items(mail)[i];
    let item = number(a, "ItemId");
    ((plain_range(item).is_some()
        && attendance_item(item).is_none()
        && (!ordinary_recovery(item) || plain_recovery_attachment(mail, i)))
        || attendance_letter(mail, i)
        || journey_coin_letter(mail, i))
        && a["RawItem"].is_null()
        && a["Transfer"].is_null()
        && a["GmGear"].is_null()
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct ClaimIssue {
    item: i64,
    tab: i32,
    reason: &'static str,
}
fn issue(reason: &'static str) -> ClaimIssue {
    ClaimIssue {
        item: 0,
        tab: 0,
        reason,
    }
}
fn bag_tab(slot: i32) -> &'static str {
    match slot {
        1 => "复活币",
        3..=8 => "快捷栏",
        9..=64 => "装备栏",
        65..=120 => "消耗品栏",
        121..=176 => "材料栏",
        177..=232 => "任务栏",
        233..=288 => "副职业栏",
        289..=344 => "徽章栏",
        363..=368 => "小晶块仓库",
        _ => "背包",
    }
}
// Reject ambiguous recovery destinations instead of overwriting a raw
// expired row, opaque positional metadata or a nonordinary old instance.
fn recovery_slot_clean(state: &Value, slot: i32, expected: Option<(i64, i64)>) -> bool {
    let Some(rows) = state["inventory"].as_array() else {
        return false;
    };
    let slots = rows
        .iter()
        .filter(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(slot)))
        .collect::<Vec<_>>();
    let raw_matches = match (expected, slots.as_slice()) {
        (None, []) => true,
        (Some((item, count)), [raw]) => raw.as_array().is_some_and(|row| {
            row.len() == 3 && row[1].as_i64() == Some(item) && row[2].as_i64() == Some(count)
        }),
        _ => false,
    };
    fn has_slot(value: &Value, slot: i32) -> bool {
        match value {
            Value::Object(map) => map
                .iter()
                .any(|(key, val)| key.parse::<i32>().ok() == Some(slot) || has_slot(val, slot)),
            Value::Array(values) => values.iter().any(|val| has_slot(val, slot)),
            _ => {
                value.as_i64() == Some(i64::from(slot))
                    || value
                        .as_str()
                        .is_some_and(|v| v.parse::<i32>().ok() == Some(slot))
            }
        }
    }
    raw_matches
        && state.as_object().is_some_and(|root| {
            root.iter().all(|(name, value)| {
                let normalized = name.to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "inventory"
                        | "equipment"
                        | "skills"
                        | "pet_inventory"
                        | "avatar_inventory"
                        | "talisman_inventory"
                        | "accepted_quests"
                        | "completed_quests"
                        | "personal_cargo_items"
                ) {
                    return true;
                }
                !normalized.contains("unknown_slot")
                    && !normalized.ends_with("_slot_metadata")
                    && (name == "inventory_expansion_stage"
                        || name == "inventory_locks"
                        || !normalized.starts_with("inventory_"))
                    && !normalized.starts_with("bag_")
                    && !((value.is_array() || value.is_object()) && has_slot(value, slot))
                    && name.parse::<i32>().ok() != Some(slot)
            })
        })
}
fn plain_place(
    state: &Value,
    bag: &mut Vec<(i32, i64, i64)>,
    start: i32,
    item: i64,
    count: i64,
) -> bool {
    let end = start + 31 + crate::tutorial_flags::expansion(state);
    let allowed = |slot| {
        ((start..=end).contains(&slot) || (start == 65 && (3..=8).contains(&slot)))
            && !crate::tutorial_flags::locked(state, slot)
    };
    let capacity = if matches!(item, 10002610 | 10002617) {
        1000
    } else {
        crate::plain_material_catalog::mail_lookup(item)
            .map_or(i64::from(i32::MAX), |entry| entry.capacity)
    };
    if !(1..=capacity).contains(&count) {
        return false;
    }
    let recovery = ordinary_recovery(item);
    if recovery
        && (crate::period_inventory::classify(item) != 0
            || bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len())
    {
        return false;
    }
    if let Some(old) = bag
        .iter_mut()
        .find(|r| r.1 == item && r.2 <= capacity - count && allowed(r.0))
    {
        if recovery && !recovery_slot_clean(state, old.0, Some((old.1, old.2))) {
            return false;
        }
        old.2 += count;
        return true;
    }
    let used = bag.iter().map(|r| r.0).collect::<BTreeSet<_>>();
    if used.len() != bag.len() {
        return false;
    }
    let quick = (3..=8).filter(|_| start == 65);
    let Some(slot) = quick
        .chain(start..=end)
        .find(|p| !used.contains(p) && allowed(*p))
    else {
        return false;
    };
    if recovery && !recovery_slot_clean(state, slot, None) {
        return false;
    }
    bag.push((slot, item, count));
    true
}
fn mail_candidate(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    mail: &Value,
    attachment_indices: &[usize],
    take_wallet: bool,
    now: i64,
) -> Result<Result<CharacterRecord, ClaimIssue>, StoreError> {
    let coin = attachment_indices.len() == 1 && journey_coin_letter(mail, attachment_indices[0]);
    let projected = if attachment_indices.is_empty() || coin {
        row.clone()
    } else {
        crate::inventory::runtime_row(snapshot, row, now)?
    };
    let mut state = projected.state()?;
    let mut receipts = match state.get("mail_receipts").filter(|v| !v.is_null()) {
        Some(v) => match v.as_object() {
            Some(map) => map.clone(),
            None => return Ok(Err(issue("邮件状态有变化，请重新打开邮箱"))),
        },
        None => serde_json::Map::new(),
    };
    receipts.retain(|_, v| v.as_i64().is_none_or(|until| until > now));
    let prefix = format!("{}/{}/", id(mail), number(mail, "CreatedAt"));
    let expiry = number(mail, "ExpiresAt");
    let gold = if take_wallet { number(mail, "Gold") } else { 0 };
    let cera = if take_wallet { number(mail, "Cera") } else { 0 };
    if id(mail) == 0 || expiry <= now || gold < 0 || cera < 0 {
        return Ok(Err(issue("邮件状态有变化，请重新打开邮箱")));
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let mut bag_changed = false;
    for &i in attachment_indices {
        let a = &items(mail)[i];
        let item = number(a, "ItemId");
        let count = number(a, "Count");
        if !(1..=i64::from(i32::MAX)).contains(&count) {
            return Ok(Err(ClaimIssue {
                item,
                tab: 0,
                reason: "请核对附件资料或数量",
            }));
        }
        let key = format!("{prefix}{i}");
        if receipts.contains_key(&key) {
            return Ok(Err(ClaimIssue {
                item,
                tab: 0,
                reason: "到账记录需要核对，未重复入账",
            }));
        }
        if crate::campaign86::k_profile() && jar_letter(mail, i) {
            let Some(received) =
                crate::classic_jar::place_reward(&projected, item, count as i32, now)?
            else {
                return Ok(Err(issue("背包空间不足，请整理后再领取土罐奖励")));
            };
            state = received.state()?;
            receipts.insert(key, json!(expiry));
            continue;
        }
        if coin {
            receipts.insert(key, json!(expiry));
            continue;
        }
        if let Some(raw) = raw_stone(mail, i) {
            if let Err(reason) = place_raw_stone(&mut state, &raw, count) {
                return Ok(Err(reason));
            }
            receipts.insert(key, json!(expiry));
            continue;
        }
        if plain_pet_food(mail, i) {
            if let Err(reason) = place_pet_food(&mut state, item, count) {
                return Ok(Err(reason));
            }
            receipts.insert(key, json!(expiry));
            continue;
        }
        if plain_gear(mail, i) {
            if !place_plain_gear(&state, &mut bag, item, count) {
                return Ok(Err(ClaimIssue {
                    item,
                    tab: 9,
                    reason: "请检查该栏空位、锁定格及叠加上限",
                }));
            }
            bag_changed = true;
            receipts.insert(key, json!(expiry));
            continue;
        }
        let Some(start) = plain_range(item) else {
            return Err(invalid());
        };
        if !plain_place(&state, &mut bag, start, item, count) {
            return Ok(Err(ClaimIssue {
                item,
                tab: start,
                reason: if start == 65 {
                    "请检查该栏和快捷栏的空位、锁定格及叠加上限"
                } else {
                    "请检查该栏空位、锁定格及叠加上限"
                },
            }));
        }
        bag_changed = true;
        receipts.insert(key, json!(expiry));
    }
    if bag_changed {
        let Some(received) =
            crate::tutorial_flags::write_received_untimed(&projected, state, &bag, now, |item| {
                gear_mail_durability(item).or_else(|| plain_range(item).map(|_| 0))
            })?
        else {
            return Ok(Err(issue("背包变动未能保存，请稍后重试")));
        };
        state = received.state()?;
    }
    if take_wallet {
        let key = format!("{prefix}wallet");
        if receipts.contains_key(&key) {
            return Ok(Err(issue("余额到账记录需要核对，未重复入账")));
        }
        for (name, credit, reason) in [
            ("gold", gold, "领取后金币余额会超过上限"),
            ("cera", cera, "领取后点券余额会超过上限"),
        ] {
            if credit == 0 {
                continue;
            }
            let Some(amount) = balance(&state, name)
                .checked_add(credit)
                .filter(|v| *v <= i64::from(i32::MAX))
            else {
                return Ok(Err(issue(reason)));
            };
            state[name] = json!(amount);
        }
        receipts.insert(key, json!(expiry));
    }
    state["mail_receipts"] = Value::Object(receipts);
    // Match source CommitCharacterState fixed-pool strip and switch pruning;
    // the mail family above never mutates the shared fixed material rows.
    Ok(Ok(crate::ordinary3_pickup::commit_candidate(
        snapshot, row, state, now,
    )?))
}

fn plain_bag_receipts(
    out: &mut Vec<EntryPacket>,
    prior: &CharacterRecord,
    row: &CharacterRecord,
    now: i64,
) -> Result<(), StoreError> {
    let before = crate::tutorial_flags::inventory(&prior.state()?, now);
    let after = crate::tutorial_flags::inventory(&row.state()?, now);
    let mut lines: Vec<(&str, i64, i64)> = Vec::new();
    for (slot, item, count) in after {
        let old = before
            .iter()
            .find(|r| r.0 == slot && r.1 == item)
            .map_or(0, |r| r.2);
        let added = count - old;
        if added <= 0 {
            continue;
        }
        let tab = bag_tab(slot);
        if let Some((_, _, n)) = lines.iter_mut().find(|(t, i, _)| *t == tab && *i == item) {
            *n += added;
        } else {
            lines.push((tab, item, added));
        }
    }
    let origin = format!("邮箱 · {}", row.name);
    if lines.len() == 1 {
        let (tab, item, amount) = lines[0];
        return activity(
            out,
            &format!("{origin} · {} ×{amount} 已放入{tab}", mail_item_name(item)),
            true,
        );
    }
    if lines.is_empty() {
        return Ok(());
    }
    let mut tabs = Vec::new();
    for &(tab, _, _) in &lines {
        if !tabs.contains(&tab) {
            tabs.push(tab);
        }
    }
    for tab in &tabs {
        let prefix = format!("{origin} · 已放入{tab}  ");
        let mut line = prefix.clone();
        for &(_, item, count) in lines.iter().filter(|(t, _, _)| t == tab) {
            let value = format!("{} ×{count}", mail_item_name(item));
            if line != prefix && line.encode_utf16().count() + value.encode_utf16().count() > 52 {
                activity(out, &line, false)?;
                line = prefix.clone();
            }
            if line != prefix {
                line.push('、');
            }
            line.push_str(&value);
        }
        if line != prefix {
            activity(out, &line, false)?;
        }
    }
    let total = lines.iter().map(|(_, _, n)| *n).sum::<i64>();
    let mut short = vec![3];
    dstr(
        &mut short,
        &format!(
            "{origin} · 共 {total} 件已放入{}，明细见消息栏",
            tabs.join("、")
        ),
        1000,
    )?;
    out.push(packet(0, 488, short));
    Ok(())
}
pub fn claim_mail_supported(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
) -> Result<Option<MailClaim>, StoreError> {
    let mut shared = None;
    let mut pending = BTreeSet::new();
    claim_mail_inner(
        store,
        selected,
        body,
        now,
        &mut shared,
        &mut pending,
        ClaimMode::Detached,
    )
}
/// Shared-cache service; the game dispatcher supplies its current authorized actor.
/// Public for isolated Source/SQL parity callers; it exposes no network route.
pub fn claim_mail_shared(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
    shared: &mut Option<JourneyDocument>,
    pending: &mut BTreeSet<(u16, String)>,
) -> Result<Option<MailClaim>, StoreError> {
    claim_mail_inner(store, selected, body, now, shared, pending, ClaimMode::Live)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ClaimMode {
    Detached,
    Live,
    PandaCurrent,
}
pub(crate) fn claim_mail_current_panda(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
    shared: &mut Option<JourneyDocument>,
    pending: &mut BTreeSet<(u16, String)>,
    current: bool,
) -> Result<Option<MailClaim>, StoreError> {
    claim_mail_inner(
        store,
        selected,
        body,
        now,
        shared,
        pending,
        if current {
            ClaimMode::PandaCurrent
        } else {
            ClaimMode::Live
        },
    )
}
fn panda_item(mail: &Value, i: usize) -> bool {
    matches!(number(&items(mail)[i], "ItemId"), 490026238 | 490026239)
}
fn claim_mail_inner(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
    shared: &mut Option<JourneyDocument>,
    pending: &mut BTreeSet<(u16, String)>,
    mode: ClaimMode,
) -> Result<Option<MailClaim>, StoreError> {
    let live = mode != ClaimMode::Detached;
    let fail = || {
        Some(MailClaim {
            coin_credited: false,
            prepared: None,
            packets: vec![packet(1, 95, vec![0, 20, 0])],
        })
    };
    let Some(selected) = selected else {
        return Ok(fail());
    };
    let Some(claims) = claim_ids(body) else {
        return Ok(fail());
    };
    let mut snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot
        .characters
        .iter()
        .find(|x| x.id == selected.id)
        .cloned()
    else {
        return Ok(fail());
    };
    let prior = row.clone();
    let state = row.state()?;
    // Do not publish an empty dedicated inventory over stored jade/compass rows.
    if ["jade_inventory", "miang_compasses"]
        .iter()
        .any(|key| match state.get(*key) {
            None | Some(Value::Null) => false,
            Some(v) => v.as_array().is_none_or(|a| !a.is_empty()),
        })
    {
        return Ok(None);
    }
    if shared.is_none() {
        if live {
            crate::ordinary3_session::initialize_shared_auction_cache(store, &snapshot, shared)?;
        } else {
            *shared = Some(store.load_journey_document()?);
        }
    }
    let previous = shared.as_ref().ok_or_else(invalid)?.clone();
    let mut doc = previous.document.clone().unwrap_or_else(default_document);
    let mails = doc["Mails"].as_array_mut().ok_or_else(invalid)?;
    let repaired = align(mails, &snapshot, &row, now)?;
    // Dedicated Panda batches use only exact current source-owned visible
    // attachment IDs. Whole-letter and mixed material/bag paths stay closed.
    let panda_batch = claims.iter().any(|id| {
        find_claim(mails, *id, &row, now).is_some_and(|(at, index)| {
            selected_attachments(&mails[at], index)
                .iter()
                .any(|i| panda_item(&mails[at], *i))
        })
    });
    let panda_durable = if panda_batch {
        if mode != ClaimMode::PandaCurrent
            || repaired > 0
            || !pending.is_empty()
            || snapshot.characters.len() != 1
        {
            return Ok(fail());
        }
        let durable = store.load_journey_document()?;
        if durable != previous {
            return Ok(fail());
        }
        for id in &claims {
            if let Some((at, index)) = find_claim(mails, *id, &row, now) {
                if index != Some(0)
                    || selected_wallet(&mails[at], index)
                    || selected_attachments(&mails[at], index) != [0]
                    || crate::panda_match::PandaAttachment::from_document(
                        &snapshot, &row, &durable, *id, now,
                    )
                    .is_none()
                {
                    return Ok(fail());
                }
            }
        }
        Some(durable)
    } else {
        None
    };
    // Establish the whole batch's support before the first independent grant;
    // unknown IDs are normal stale entries, but unsupported live claims are not
    // represented by a misleading success/partial result.
    for id_ in &claims {
        if let Some((at, index)) = find_claim(mails, *id_, &row, now) {
            let m = &mails[at];
            if selected_attachments(m, index).into_iter().any(|i| {
                !(panda_durable.is_some()
                    || allowed_plain_attachment(m, i)
                    || (string(m, "ToAccount") == row.account_id
                        && ((crate::campaign86::k_profile() && jar_letter(m, i))
                            || raw_stone(m, i).is_some()
                            || plain_pet_food(m, i)
                            || plain_gear(m, i))))
            }) {
                return Ok(None);
            }
        }
    }
    let owner = (row.id, row.account_id.clone());
    if repaired > 0 {
        pending.insert(owner.clone());
        if live {
            *shared = Some(JourneyDocument {
                revision: previous.revision,
                document: Some(doc.clone()),
            });
        }
    }
    let mut prepared = None;
    let mut row = row;
    let mut claimed = Vec::new();
    let mut coin_total = 0i64;
    let mut panda_totals = BTreeMap::<i64, i64>::new();
    let mut raw_stones_received = 0i64;
    let mut pet_food_received = false;
    let mut deferred = Vec::new();
    let mut stale = 0;
    for claim in claims {
        let mails = doc["Mails"].as_array_mut().ok_or_else(invalid)?;
        let Some((at, index)) = find_claim(mails, claim, &row, now) else {
            stale += 1;
            continue;
        };
        let m = &mut mails[at];
        let indices = selected_attachments(m, index);
        let take_wallet = selected_wallet(m, index);
        if indices.is_empty() && !take_wallet {
            stale += 1;
            continue;
        }
        let panda_proof = if let Some(durable) = panda_durable.as_ref() {
            crate::panda_match::PandaAttachment::from_document(&snapshot, &row, durable, claim, now)
        } else {
            None
        };
        if panda_durable.is_some() && panda_proof.is_none() {
            deferred.push(issue("邮件状态有变化，请重新打开邮箱"));
            continue;
        }
        let planned = if let Some(proof) = panda_proof.as_ref() {
            match proof.receipt_candidate(&snapshot, now) {
                Ok(next) => Ok(next),
                Err(_) => Err(issue("到账记录需要核对，未重复入账")),
            }
        } else {
            mail_candidate(&snapshot, &row, m, &indices, take_wallet, now)?
        };
        let candidate = match planned {
            Ok(c) => c,
            Err(reason) => {
                deferred.push(reason);
                continue;
            }
        };
        if indices.iter().any(|&i| raw_stone(m, i).is_some())
            && crate::medal_rune::talisman_inventory(&candidate).is_err()
        {
            deferred.push(issue("背包变动未能保存，请稍后重试"));
            continue;
        }
        let food = indices.iter().any(|&i| plain_pet_food(m, i));
        if food
            && (crate::pet_inventory::read_pets(&candidate)
                .and_then(|pets| {
                    crate::pet_inventory::pet_details_body(&pets)
                        .and_then(|_| crate::pet_inventory::pet_bag_body(&pets))
                })
                .is_err()
                || crate::worn_inventory::ordinary_worn13_and_weapon14(&candidate, now).is_err())
        {
            deferred.push(issue("背包变动未能保存，请稍后重试"));
            continue;
        }
        let coin = if indices.len() == 1 && journey_coin_letter(m, indices[0]) {
            number(&items(m)[indices[0]], "Count")
        } else {
            0
        };
        let committed = if let Some(proof) = panda_proof.as_ref() {
            store.save_mail_panda_coin_stage(&snapshot, &candidate, proof, now)
        } else if coin > 0 {
            store.save_mail_danjin_coin_stage(&snapshot, &candidate, coin, now)
        } else {
            store.save_mail_wallet_stage(
                &snapshot,
                &candidate,
                if take_wallet { number(m, "Cera") } else { 0 },
            )
        };
        let saved = match committed {
            Ok(saved) => {
                coin_total += coin;
                if let Some(proof) = panda_proof.as_ref() {
                    let (item, count) = proof.material();
                    *panda_totals.entry(item).or_default() += count;
                }
                saved
            }
            Err(StoreError::CommitOutcomeUnknown) if panda_proof.is_some() => {
                return Err(StoreError::CommitOutcomeUnknown);
            }
            Err(_) => {
                deferred.push(if coin > 0 {
                    ClaimIssue {
                        item: DANJIN_COIN,
                        tab: 0,
                        reason: "冒险团入账未完成，请检查余额上限后重试",
                    }
                } else {
                    issue("到账记录未能保存，请重新打开邮箱后重试")
                });
                continue;
            }
        };
        snapshot = saved.snapshot.clone();
        row = saved.character.clone();
        prepared = Some(saved);
        pet_food_received |= food;
        raw_stones_received += indices
            .iter()
            .filter(|&&i| raw_stone(m, i).is_some())
            .count() as i64;
        for index in indices {
            m["Items"][index]["Claimed"] = json!(true);
        }
        if take_wallet {
            m["GoldClaimed"] = json!(true);
        }
        m["Claimed"] = json!(!has_value(m));
        m["Read"] = json!(true);
        claimed.push((id(m), claim));
        pending.insert(owner.clone());
        // Original ReceiveMail is already durable. The source mutates the
        // header in its live auction state before the independent header save.
        if live {
            *shared = Some(JourneyDocument {
                revision: previous.revision,
                document: Some(doc.clone()),
            });
        }
    }
    let saved = if !pending.contains(&owner) {
        true
    } else if let Ok(committed) = store.commit_auction_document(&previous, doc.clone()) {
        *shared = Some(committed);
        pending.clear();
        true
    } else {
        false
    };
    let page = inbox_page(&doc, &row, now)?;
    let mut ack = vec![1];
    ack.extend((claimed.len() as u32).to_le_bytes());
    for (id, claim) in &claimed {
        ack.extend(id.to_le_bytes());
        ack.extend(claim.to_le_bytes());
        ack.extend(0u32.to_le_bytes());
    }
    let mut out = vec![
        packet(
            1,
            95,
            if claimed.is_empty() && !deferred.is_empty() {
                vec![0, 20, 0]
            } else {
                ack
            },
        ),
        packet(0, 97, page.body),
        packet(
            0,
            99,
            (page.unread.min(u16::MAX as usize) as u16)
                .to_le_bytes()
                .to_vec(),
        ),
    ];
    if !saved {
        activity(
            &mut out,
            "邮箱 · 邮件状态尚未保存，重新打开时会按到账记录核对。已经到账的奖励无需再领。",
            true,
        )?;
    } else if repaired > 0 {
        activity(
            &mut out,
            &format!("邮箱 · 已按投递和到账记录核对 {repaired} 项附件状态。"),
            false,
        )?;
    }
    if page.waiting > 0 {
        activity(
            &mut out,
            &format!(
                "邮箱 · 另有 {} 封待领。领完本页的附件或余额，后面的信会自动显示。",
                page.waiting
            ),
            true,
        )?;
    }
    if !deferred.is_empty() || stale > 0 {
        let mut reasons: Vec<(ClaimIssue, usize)> = Vec::new();
        for why in &deferred {
            if let Some((_, count)) = reasons.iter_mut().find(|(r, _)| *r == *why) {
                *count += 1;
            } else {
                reasons.push((*why, 1));
            }
        }
        for (reason, count) in reasons {
            let name = if reason.item == DANJIN_COIN {
                "土罐的特制金币".into()
            } else if reason.item > 0 {
                mail_item_name(reason.item)
            } else {
                "本次领取".to_owned()
            };
            let location = if reason.tab > 0 {
                format!("{}，", bag_tab(reason.tab))
            } else {
                String::new()
            };
            activity(
                &mut out,
                &format!(
                    "邮箱 · {name}（{count} 项）未取出，{location}{}。",
                    reason.reason
                ),
                false,
            )?;
        }
        let mut status = format!("邮箱 · 本次成功 {} 项。", claimed.len());
        if !deferred.is_empty() {
            status.push_str(&format!(
                "有 {} 项未取出，仍留在原信，详见消息栏。",
                deferred.len()
            ));
        }
        if stale > 0 {
            status.push_str(&format!("{stale} 项已无可取内容，列表已刷新。"));
        }
        activity(&mut out, &status, true)?;
    }
    if !claimed.is_empty() {
        out.push(packet(
            0,
            13,
            crate::inventory::main_bag_body(&snapshot, &row, now)?,
        ));
        for c in [47, 48] {
            out.push(packet(0, 13, vec![c, 0, 0]));
        }
        out.push(packet(0, 13, crate::medal_rune::medal_inventory(&row)?));
        if pet_food_received {
            let pets = crate::pet_inventory::read_pets(&row)?;
            out.push(packet(
                0,
                105,
                crate::pet_inventory::pet_details_body(&pets)?,
            ));
            out.push(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?));
            let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(&row, now)?;
            out.push(packet(0, 13, worn));
            out.push(packet(0, 14, weapon));
        }
        if raw_stones_received > 0 {
            out.push(packet(0, 13, crate::medal_rune::talisman_inventory(&row)?));
        }
        let after = row.state()?;
        let before = prior.state()?;
        let mut cera = vec![1];
        cera.extend((balance(&after, "cera") as u32).to_le_bytes());
        cera.extend([0; 8]);
        out.push(packet(0, 53, cera));
        if coin_total > 0 || !panda_totals.is_empty() {
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&snapshot, now)?;
            let progress = crate::adventure_session::AdventureProgress::read(&snapshot, now)?;
            out.push(packet(
                0,
                13,
                crate::inventory::arad_inventory_body(&progress.materials)?,
            ));
            out.push(packet(0, 1331, profile.info_body(row.id, false)?));
        }
        let mut lines = Vec::new();
        let gold = balance(&after, "gold") - balance(&before, "gold");
        let cera = balance(&after, "cera") - balance(&before, "cera");
        if gold > 0 {
            lines.push(format!("金币增加 {gold}"));
        }
        if cera > 0 {
            lines.push(format!("点券增加 {cera}"));
        }
        if coin_total > 0 {
            lines.push(format!("土罐的特制金币 ×{coin_total} 已存入冒险团共用材料"));
        }
        for (item, count) in &panda_totals {
            let label = if *item == 490026238 {
                "熊猫硬币"
            } else {
                "竹子硬币"
            };
            lines.push(format!("{label} ×{count} 已存入冒险团共用材料"));
        }
        if raw_stones_received > 0 {
            lines.push(format!(
                "{} ×{raw_stones_received} 已存入护石栏",
                mail_item_name(RAW_MAIL_STONE)
            ));
        }
        plain_bag_receipts(&mut out, &prior, &row, now)?;
        let origin = format!("邮箱 · {}", row.name);
        for line in &lines {
            activity(&mut out, &format!("{origin} · {line}。"), false)?;
        }
        if !lines.is_empty() {
            let label = if lines.len() == 1 {
                format!("{origin} · {}。", lines[0])
            } else {
                format!(
                    "{origin} · {} 项余额或专栏奖励已到账，明细见消息栏。",
                    lines.len()
                )
            };
            let mut short = vec![3];
            dstr(&mut short, &label, 1000)?;
            out.push(packet(0, 488, short));
        }
    }
    Ok(Some(MailClaim {
        coin_credited: coin_total > 0 || !panda_totals.is_empty(),
        prepared,
        packets: out,
    }))
}

#[cfg(test)]
mod gear_mail_tests {
    use super::*;
    #[test]
    fn jar_letter_checks_exact_item_count_and_shape() {
        let mut m = json!({"Sender":"土罐","Title":"土罐的袖珍罐","Gold":0,"Cera":0,"Items":[{"ItemId":490711018,"Count":1,"Claimed":false}]});
        assert!(jar_letter(&m, 0));
        assert!(!jar_letter(&m, 1));
        m["Items"][0]["Count"] = json!(99999);
        assert!(!jar_letter(&m, 0));
        m["Items"][0]["Count"] = json!(1);
        m["Items"][0]["Transfer"] = json!({});
        assert!(!jar_letter(&m, 0));
        m["Items"][0]["Transfer"] = Value::Null;
        m["Sender"] = json!("test");
        assert!(!jar_letter(&m, 0));
    }
    #[test]
    fn recovery_attachment_preserves_original_state() {
        let mut state = json!({"inventory":[[90,1107,7]],"inventory_locks":{"91":true}});
        assert!(recovery_slot_clean(&state, 90, Some((1107, 7))));
        assert!(!recovery_slot_clean(&state, 90, None));
        assert!(!recovery_slot_clean(&state, 91, None));
        state["inventory"][0] = json!([90, 1107, 7, 1]);
        assert!(!recovery_slot_clean(&state, 90, Some((1107, 7))));
        state["inventory"][0] = json!([90, 1107, 7]);
        state["unknown_slot_metadata"] = json!({"90":{"opaque":1}});
        assert!(!recovery_slot_clean(&state, 90, Some((1107, 7))));
        let mut mail = json!({"ToAccount":"synthetic","Gold":0,"Cera":0,"Items":[{"ItemId":1107,"Count":1,"Claimed":false}]});
        assert!(allowed_plain_attachment(&mail, 0));
        mail["Items"][0]["opaque"] = json!(1);
        assert!(!allowed_plain_attachment(&mail, 0));
    }
    #[test]
    fn ordinary_gear_mail_catalog() {
        let admitted = gear_mail_catalog().expect("validated ordinary attachment catalog");
        assert_eq!(admitted.len(), 2834);
        assert_eq!(admitted.values().filter(|&&v| v == 0).count(), 195);
        for (item, durability) in admitted {
            assert_eq!(gear_mail_durability(item), Some(durability));
            let row = fresh_row(item, 1).unwrap();
            assert_eq!(&row[2..6], &(item as u32).to_le_bytes());
            assert_eq!(&row[6..10], &999999998u32.to_le_bytes());
            assert_eq!(row[13], 1);
        }
        for item in [0, 10416, 10420, 10302653, 490022652] {
            assert_eq!(gear_mail_durability(item), None);
        }
    }
}
