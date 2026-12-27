//! C96 inbox projection and C134 header mutations over the authoritative auction
//! document. Header edits never grant assets or change a character's inventory.
use crate::{
    mailbox::default_document,
    store::{CharacterRecord, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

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
        && (string(v, "ToAccount").is_empty() || string(v, "ToAccount") == row.account_id)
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
fn activity(out: &mut Vec<EntryPacket>, msg: &str, feedback: bool) -> Result<(), StoreError> {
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
fn align(mails: &mut [Value], row: &CharacterRecord, now: i64) -> Result<usize, StoreError> {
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
    let previous = store.load_journey_document()?;
    let mut doc = previous.document.clone().unwrap_or_else(default_document);
    let mail = doc["Mails"].as_array_mut().ok_or_else(invalid)?;
    let repaired = align(mail, row, now)?;
    let mut changed = repaired > 0;
    if opcode == 96 {
        let before = mail.len();
        mail.retain(|m| number(m, "ExpiresAt") > now);
        changed |= mail.len() != before;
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
                Ok(_) => {
                    doc = staged;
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
        saved = !changed
            || store
                .commit_auction_document(&previous, doc.clone())
                .is_ok();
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
/// family; item attachments keep all their value until a complete dedicated
/// placement and notification implementation is available.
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
pub struct WalletClaim {
    pub prepared: Option<crate::store::PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn wallet_candidate(
    row: &CharacterRecord,
    mail: &Value,
    now: i64,
) -> Result<Result<CharacterRecord, &'static str>, StoreError> {
    let mut state = row.state()?;
    let mut receipts = match state.get("mail_receipts").filter(|v| !v.is_null()) {
        Some(v) => match v.as_object() {
            Some(map) => map.clone(),
            None => return Ok(Err("邮件状态有变化，请重新打开邮箱")),
        },
        None => serde_json::Map::new(),
    };
    receipts.retain(|_, v| !v.as_i64().is_some_and(|until| until <= now));
    let key = format!("{}/{}/wallet", id(mail), number(mail, "CreatedAt"));
    if receipts.contains_key(&key) {
        return Ok(Err("余额到账记录需要核对，未重复入账"));
    }
    let gold = number(mail, "Gold");
    let cera = number(mail, "Cera");
    if id(mail) == 0 || number(mail, "ExpiresAt") <= now || gold < 0 || cera < 0 {
        return Ok(Err("邮件状态有变化，请重新打开邮箱"));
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
            return Ok(Err(reason));
        };
        state[name] = json!(amount);
    }
    receipts.insert(key, json!(number(mail, "ExpiresAt")));
    state["mail_receipts"] = Value::Object(receipts);
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    Ok(Ok(candidate))
}

pub fn claim_wallet_only(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
) -> Result<Option<WalletClaim>, StoreError> {
    let fail = || {
        Some(WalletClaim {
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
    let previous = store.load_journey_document()?;
    let mut doc = previous.document.clone().unwrap_or_else(default_document);
    let mails = doc["Mails"].as_array_mut().ok_or_else(invalid)?;
    let repaired = align(mails, &row, now)?;
    // Establish the whole batch's support before the first independent grant;
    // unknown IDs are normal stale entries, but non-wallet live claims are not
    // represented by a misleading success/partial result.
    for id_ in &claims {
        if let Some((at, index)) = find_claim(mails, *id_, &row, now) {
            let m = &mails[at];
            if index.is_some() || items(m).iter().any(|a| !flag(a, "Claimed")) {
                return Ok(None);
            }
        }
    }
    let mut prepared = None;
    let mut row = row;
    let mut claimed = Vec::new();
    let mut deferred = Vec::new();
    let mut stale = 0;
    for claim in claims {
        let Some((at, _)) = find_claim(mails, claim, &row, now) else {
            stale += 1;
            continue;
        };
        let m = &mut mails[at];
        if !wallet(m) {
            stale += 1;
            continue;
        }
        let candidate = match wallet_candidate(&row, m, now)? {
            Ok(c) => c,
            Err(reason) => {
                deferred.push(reason);
                continue;
            }
        };
        let saved = match store.save_mail_wallet_stage(&snapshot, &candidate, number(m, "Cera")) {
            Ok(saved) => saved,
            Err(_) => {
                deferred.push("到账记录未能保存，请重新打开邮箱后重试");
                continue;
            }
        };
        snapshot = saved.snapshot.clone();
        row = saved.character.clone();
        prepared = Some(saved);
        m["GoldClaimed"] = json!(true);
        m["Claimed"] = json!(!has_value(m));
        m["Read"] = json!(true);
        claimed.push((id(m), claim));
    }
    let saved = (repaired == 0 && claimed.is_empty())
        || store
            .commit_auction_document(&previous, doc.clone())
            .is_ok();
    let page = inbox_page(&doc, &row, now)?;
    let mut ack = vec![1];
    ack.extend((claimed.len() as u32).to_le_bytes());
    for (id, claim) in &claimed {
        ack.extend(id.to_le_bytes());
        ack.extend(claim.to_le_bytes());
        ack.extend(0u32.to_le_bytes());
    }
    let mut out = vec![
        packet(1, 95, ack),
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
        let mut reasons: Vec<(&str, usize)> = Vec::new();
        for why in &deferred {
            if let Some((_, count)) = reasons.iter_mut().find(|(r, _)| *r == *why) {
                *count += 1;
            } else {
                reasons.push((why, 1));
            }
        }
        for (reason, count) in reasons {
            activity(
                &mut out,
                &format!("邮箱 · 本次领取（{count} 项）未取出，{reason}。"),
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
        let after = row.state()?;
        let before = prior.state()?;
        let mut cera = vec![1];
        cera.extend((balance(&after, "cera") as u32).to_le_bytes());
        cera.extend([0; 8]);
        out.push(packet(0, 53, cera));
        let mut lines = Vec::new();
        let gold = balance(&after, "gold") - balance(&before, "gold");
        let cera = balance(&after, "cera") - balance(&before, "cera");
        if gold > 0 {
            lines.push(format!("金币增加 {gold}"));
        }
        if cera > 0 {
            lines.push(format!("点券增加 {cera}"));
        }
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
    Ok(Some(WalletClaim {
        prepared,
        packets: out,
    }))
}
