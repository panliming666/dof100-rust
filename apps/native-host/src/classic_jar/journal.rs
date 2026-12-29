//! Pending, character receipt and flattening are independent source stages.
use super::{Distribution, Draw, Request, Reward, debit, distribute, invalid, validate_draws};
use crate::{
    journey::NativeJourneyCatalog,
    store::{CharacterRecord, StoreError},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub struct BatchPlan {
    pub character: CharacterRecord,
    pub key: String,
    pub pending: Value,
    pub flattened: Value,
    pub batch: Value,
    pub letters: Vec<Reward>,
}
pub fn key(value: &str) -> Result<String, StoreError> {
    let bytes = value.as_bytes();
    if bytes.len() != 36
        || bytes.iter().enumerate().any(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *b != b'-'
            } else {
                !b.is_ascii_hexdigit()
            }
        })
        || bytes.iter().filter(|b| **b != b'-').all(|b| *b == b'0')
    {
        return Err(invalid());
    }
    Ok(value.to_ascii_lowercase())
}
pub fn new_key() -> Result<String, StoreError> {
    let mut b = [0; 16];
    getrandom::fill(&mut b).map_err(|_| StoreError::Unavailable)?;
    b[6] = b[6] & 15 | 64;
    b[8] = b[8] & 63 | 128;
    Ok(format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0],
        b[1],
        b[2],
        b[3],
        b[4],
        b[5],
        b[6],
        b[7],
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    ))
}
pub fn prior_revision(document: &Value, owner: &str) -> Result<Option<i64>, StoreError> {
    let festival = NativeJourneyCatalog::pinned()?.festival(document, owner)?;
    let revision = match festival.get("LastClassic").filter(|v| !v.is_null()) {
        None => 0,
        Some(value) => {
            value.as_object().ok_or_else(invalid)?;
            match value.get("Revision") {
                None => 0,
                Some(n) => n.as_i64().ok_or_else(invalid)?,
            }
        }
    };
    Ok((0..i64::MAX).contains(&revision).then_some(revision))
}
pub fn prepare(
    document: &Value,
    row: &CharacterRecord,
    request: Request,
    draws: &[Draw],
    receipt: &str,
    now: i64,
    mail_enabled: bool,
) -> Result<Option<BatchPlan>, StoreError> {
    if request.mode > 1 || draws.len() != request.count() {
        return Err(invalid());
    }
    if prior_revision(document, &row.account_id)?.is_none() {
        return Ok(None);
    }
    let Some(cost) = debit(row, request, now)? else {
        return Ok(None);
    };
    validate_draws(draws)?;
    let distribution = distribute(&cost, draws, now)?;
    prepare_distribution(
        document,
        row,
        draws,
        receipt,
        now,
        mail_enabled,
        distribution,
    )
}
pub(crate) fn prepare_distribution(
    document: &Value,
    row: &CharacterRecord,
    draws: &[Draw],
    receipt: &str,
    now: i64,
    mail_enabled: bool,
    distribution: Distribution,
) -> Result<Option<BatchPlan>, StoreError> {
    let Some(revision) = prior_revision(document, &row.account_id)? else {
        return Ok(None);
    };
    validate_draws(draws)?;
    let receipt = key(receipt)?;
    if document.get("Pending").is_some_and(|p| !p.is_null()) {
        return Ok(None);
    }
    let catalog = NativeJourneyCatalog::pinned()?;
    let mut added = catalog.document(None)?;
    added["NextId"] = document["NextId"].clone();
    added["BotGoldPool"] = document["BotGoldPool"].clone();
    let first = added["NextId"].as_u64().ok_or_else(invalid)?;
    let mut next = first;
    let mut mails = Vec::new();
    let mut ids = Vec::new();
    for letter in &distribution.letters {
        if !mail_enabled {
            return Ok(None);
        }
        let expiry = now.checked_add(30 * 86400).ok_or_else(invalid)?;
        mails.push(json!({"Id":next,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":"土罐","Title":"土罐的袖珍罐","Body":"背包空间不足或需要单独接收，奖励已寄送。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":letter.item,"Count":letter.count,"Claimed":false}],"CreatedAt":now,"ExpiresAt":expiry,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false}));
        ids.push(next);
        next = next.wrapping_add(1);
    }
    // Original unchecked ulong increment is followed by this monotonic guard.
    if next < first {
        return Ok(None);
    }
    added["NextId"] = json!(next);
    added["Mails"] = json!(mails);
    let batch = json!({"Character":row.id,"Revision":revision+1,"Draws":draws,"MailIds":ids,"BagRewards":distribution.bag_rewards});
    let mut festival = catalog.festival(document, &row.account_id)?;
    festival["LastClassic"] = batch.clone();
    added["Festivals"][&row.account_id] = festival;
    let change = json!({"Key":receipt,"Replaces":0,"Closed":[],"Added":added});
    let mut pending = document.clone();
    pending
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert("Pending".into(), change.clone());
    let flattened = apply_change(document, &change)?;
    Ok(Some(BatchPlan {
        character: distribution.character,
        key: receipt,
        pending,
        flattened,
        batch,
        letters: distribution.letters,
    }))
}
fn append(document: &mut Value, added: &Value, field: &str) -> Result<(), StoreError> {
    let incoming = added[field].as_array().ok_or_else(invalid)?;
    document[field]
        .as_array_mut()
        .ok_or_else(invalid)?
        .extend(incoming.iter().cloned());
    Ok(())
}
fn apply_change(document: &Value, change: &Value) -> Result<Value, StoreError> {
    let mut out = document.clone();
    let added = &change["Added"];
    let closed = change["Closed"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|n| n.as_u64().ok_or_else(invalid))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let replaces = change["Replaces"].as_u64().ok_or_else(invalid)?;
    if !closed.is_empty() {
        out["Listings"]
            .as_array_mut()
            .ok_or_else(invalid)?
            .retain(|l| !l["Id"].as_u64().is_some_and(|id| closed.contains(&id)));
        out["Bids"].as_array_mut().ok_or_else(invalid)?.retain(|b| {
            !b["ListingId"]
                .as_u64()
                .is_some_and(|id| closed.contains(&id))
        });
    }
    if replaces != 0 {
        out["Listings"]
            .as_array_mut()
            .ok_or_else(invalid)?
            .retain(|l| l["Id"].as_u64() != Some(replaces));
        let bids = out["Bids"].as_array_mut().ok_or_else(invalid)?;
        if added["Bids"].as_array().ok_or_else(invalid)?.is_empty() {
            bids.retain(|b| b["ListingId"].as_u64() != Some(replaces));
        } else {
            for bid in bids
                .iter_mut()
                .filter(|b| b["ListingId"].as_u64() == Some(replaces))
            {
                bid["Refunded"] = json!(true);
            }
        }
    }
    out["NextId"] = added["NextId"].clone();
    out["BotGoldPool"] = added["BotGoldPool"].clone();
    for field in ["Listings", "Mails"] {
        append(&mut out, added, field)?;
    }
    for (owner, festival) in added["Festivals"].as_object().ok_or_else(invalid)? {
        out["Festivals"]
            .as_object_mut()
            .ok_or_else(invalid)?
            .insert(owner.clone(), festival.clone());
    }
    for field in ["Bids", "History"] {
        append(&mut out, added, field)?;
    }
    let history = out["History"].as_array_mut().ok_or_else(invalid)?;
    if history.len() > 2000 {
        history.drain(..history.len() - 2000);
    }
    out.as_object_mut()
        .ok_or_else(invalid)?
        .shift_remove("Pending");
    Ok(out)
}
/// Matching role-file receipts apply a paid proposal once. Cleanup persistence
/// is deliberately left to the caller's next independent document stage.
pub fn recover(document: &Value, latest: &str) -> Result<(Value, bool), StoreError> {
    let Some(change) = document.get("Pending").filter(|p| !p.is_null()) else {
        return Ok((document.clone(), false));
    };
    let receipt = key(change["Key"].as_str().ok_or_else(invalid)?)?;
    let added = &change["Added"];
    if change["Closed"].as_array().is_none()
        || !added.is_object()
        || added.get("Pending").is_some_and(|p| !p.is_null())
        || added["NextId"].as_u64().ok_or_else(invalid)?
            < document["NextId"].as_u64().ok_or_else(invalid)?
    {
        return Err(invalid());
    }
    for field in ["Listings", "History", "Bids", "Mails"] {
        added[field].as_array().ok_or_else(invalid)?;
    }
    let mut out = if key(latest).ok().as_ref() == Some(&receipt) {
        apply_change(document, change)?
    } else {
        document.clone()
    };
    out.as_object_mut()
        .ok_or_else(invalid)?
        .shift_remove("Pending");
    Ok((out, true))
}
