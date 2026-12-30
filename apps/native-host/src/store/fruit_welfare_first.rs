//! Detached A046 dedicated current-own natural minute CAS draft.
//! No runtime registration, generic grant/attachment claim, arbitrary
//! desired state, client clock or fake time. Only the private actual
//! continuous real-clock witness can propose one exact source minute.
//! No credential-derived account digest, raw account/world or foreign
//! mail/role transfer.
use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::{
    festival::NativeFestivalCatalog, game::fruit_welfare_first_delivery::VerifiedFruitMinute,
    mailbox, town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
const LIMIT: usize = 33_554_432;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
// Complete static source default document/member equality before any
// raw transfer. Dynamic values may only be exact typed own source timer
// fields or one source-shaped own unclaimed first box mail; source model
// still validates all actual values and natural real-clock continuity.
const DOC_SHAPE: &str = r#"
 OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT'
 AND JSON_REMOVE(payload,'$.Festivals','$.Mails','$.NextId')=CAST(:doc_fixed AS JSON)
 AND JSON_TYPE(JSON_EXTRACT(payload,'$.Festivals'))='OBJECT'
 AND JSON_TYPE(JSON_EXTRACT(payload,'$.NextId'))='INTEGER'
 AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails'))='ARRAY'
 AND (
   (JSON_UNQUOTE(JSON_EXTRACT(payload,'$.NextId'))='1'
    AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=0
    AND (JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=0 OR
      (JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=1
       AND JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))=CAST(:own_default AS JSON))))
   OR
   (JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=1
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))))='OBJECT'
    AND JSON_REMOVE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))),'$.WelfareTime','$.FruitTime03')=CAST(:own_fixed AS JSON)
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime')))='OBJECT'
    AND JSON_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime')))=4
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime.Through'))) IN ('INTEGER','UNSIGNED INTEGER')
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime.TotalMs')))='INTEGER'
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime.TodayMs')))='INTEGER'
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime.Day')))='INTEGER'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.WelfareTime.Day')))=CAST(:day AS CHAR)
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03')))='OBJECT'
    AND JSON_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03')))=4
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Day')))='INTEGER'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Day')))=CAST(:day AS CHAR)
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Elapsed')))='INTEGER'
    AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Sent')))='INTEGER'
    AND (
      (JSON_UNQUOTE(JSON_EXTRACT(payload,'$.NextId'))='1'
       AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=0
       AND JSON_UNQUOTE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Sent')))='0'
       AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Recipients')))='NULL')
      OR
      (JSON_UNQUOTE(JSON_EXTRACT(payload,'$.NextId'))='2'
       AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=1
       AND JSON_UNQUOTE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Sent')))='1'
       AND JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.FruitTime03.Recipients'))=CAST(:own_recipients AS JSON)
       AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0]'))='OBJECT'
       AND JSON_REMOVE(JSON_EXTRACT(payload,'$.Mails[0]'),'$.CreatedAt','$.ExpiresAt','$.OnlineProof.Created')=CAST(:mail_fixed AS JSON)
       AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt'))='INTEGER'
       AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt'))='INTEGER'
       AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].OnlineProof.Created'))='INTEGER'
       AND JSON_EXTRACT(payload,'$.Mails[0].OnlineProof.Created')=JSON_EXTRACT(payload,'$.Mails[0].CreatedAt'))
    )
   )
 )
"#;
fn canonical_doc(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    role: u16,
    day: i32,
    locked: bool,
) -> Result<CanonicalDocument, StoreError> {
    let mut base = mailbox::default_document();
    if base["NextId"] != 1 || base["Mails"] != json!([]) || base["Festivals"] != json!({}) {
        return Err(invalid());
    }
    let fixed = base.as_object_mut().ok_or_else(invalid)?;
    for key in ["Festivals", "Mails", "NextId"] {
        fixed.remove(key).ok_or_else(invalid)?;
    }
    let default = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    if default["WelfareTime"] != json!({"Through":0,"TotalMs":0,"Day":-1,"TodayMs":0})
        || default["FruitTime03"] != json!({"Day":-1,"Elapsed":0,"Sent":0,"Recipients":null})
    {
        return Err(invalid());
    }
    let mut own_fixed = default.clone();
    let object = own_fixed.as_object_mut().ok_or_else(invalid)?;
    object.remove("WelfareTime").ok_or_else(invalid)?;
    object.remove("FruitTime03").ok_or_else(invalid)?;
    let mut raw = [0u8; 153];
    raw[2..6].copy_from_slice(&490008930u32.to_le_bytes());
    raw[6..10].copy_from_slice(&1u32.to_le_bytes());
    raw[11..13].copy_from_slice(&45u16.to_le_bytes());
    let mail = json!({
        "FruitBox":490008930,"OnlineProof":{"Event":2347,"MailId":1,"Character":role,
            "Account":owner,"Item":490008930,"Quantity":1},
        "Id":1,"ToCharId":role,"ToAccount":owner,"Sender":"卡妮娜","Title":"在线福利 · 30分钟",
        "Body":"消暑果汁机 · 今天已累计在线 30 分钟，附件为突变草莓礼盒 ×1。请收取后在消耗品栏打开。",
        "Gold":0,"Cera":0,"Items":[{"RawItem":STANDARD.encode(raw),"Transfer":null,"ItemId":490008930,"Count":1,"Claimed":false}],
        "Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false
    });
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let query = format!(
        "SELECT revision,CASE WHEN {DOC_SHAPE} THEN payload ELSE NULL END,CASE WHEN {DOC_SHAPE} THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'{suffix}"
    );
    let prior: Option<(i64, Option<String>, Option<String>)> = tx
        .exec_first(
            query,
            params! {
                "owner"=>owner,"day"=>day,
                "doc_fixed"=>crate::source_state_json::state(&base)?,
                "own_default"=>crate::source_state_json::state(&default)?,
                "own_fixed"=>crate::source_state_json::state(&own_fixed)?,
                "own_recipients"=>crate::source_state_json::state(&json!([role,0,0,0]))?,
                "mail_fixed"=>crate::source_state_json::state(&mail)?
            },
        )
        .map_err(|_| StoreError::Unavailable)?;
    match prior {
        None => Ok(CanonicalDocument {
            saved: JourneyDocument {
                revision: 0,
                document: None,
            },
            digest: None,
            raw: None,
        }),
        Some((revision, Some(raw), Some(hash)))
            if revision > 0 && raw.len() <= LIMIT && digest(&hash) =>
        {
            let document: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
            if !document.is_object() {
                return Err(invalid());
            }
            Ok(CanonicalDocument {
                saved: JourneyDocument {
                    revision,
                    document: Some(document),
                },
                digest: Some(hash),
                raw: Some(raw),
            })
        }
        _ => Err(StoreError::RevisionConflict),
    }
}
struct CanonicalDocument {
    saved: JourneyDocument,
    digest: Option<String>,
    raw: Option<String>,
}
#[derive(Clone, PartialEq)]
pub(crate) struct FruitWelfareRead {
    revision: i64,
    world_digest: String,
    account_ordinal: i32,
    row_digest: String,
    document_digest: Option<String>,
    row: CharacterRecord,
    document: JourneyDocument,
}
impl FruitWelfareRead {
    pub(crate) fn world_revision(&self) -> i64 {
        self.revision
    }
    pub(crate) fn row(&self) -> &CharacterRecord {
        &self.row
    }
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
    }
    fn same_physical(&self, other: &Self) -> bool {
        self.revision == other.revision
            && self.world_digest == other.world_digest
            && self.account_ordinal == other.account_ordinal
            && self.row_digest == other.row_digest
            && self.row == other.row
    }
}

struct CurrentRead {
    view: FruitWelfareRead,
    raw_document: Option<String>,
}
fn current_read(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    selected: u16,
    day: i32,
    locked: bool,
) -> Result<CurrentRead, StoreError> {
    let suffix = if locked { " FOR UPDATE" } else { "" };
    // World first, serializing existing ordinary roster writers. No
    // raw world or credential-derived account digest enters this view.
    let world_query = format!(
        "SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END FROM cn100_world WHERE singleton=1{suffix}"
    );
    let (revision, world_digest): (i64, Option<String>) = tx
        .query_first(world_query)
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let world_digest = world_digest.filter(|s| digest(s)).ok_or_else(invalid)?;
    if revision <= 0 {
        return Err(StoreError::RevisionConflict);
    }
    // Aggregate isolated scope before any role/document raw transfer.
    let account_count: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_accounts")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let role_count: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let own_accounts:u64=tx.exec_first("SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",params!{"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or_else(invalid)?;
    let own_roles:u64=tx.exec_first("SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",params!{"owner"=>owner,"id"=>selected}).map_err(|_|StoreError::Unavailable)?.ok_or_else(invalid)?;
    if (account_count, role_count, own_accounts, own_roles) != (1, 1, 1, 1) {
        return Err(StoreError::RevisionConflict);
    }
    // World -> bounded canonical document -> exact indexed own account
    // metadata -> exact indexed own role. No account snapshot/digest.
    let canonical = canonical_doc(tx, owner, selected, day, locked)?;
    let account_query = format!(
        "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner{suffix}"
    );
    let (account_id, account_ordinal): (String, i32) = tx
        .exec_first(account_query, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if account_id != owner || account_ordinal < 0 {
        return Err(StoreError::RevisionConflict);
    }
    let row_query = format!(
        "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN snapshot_json ELSE NULL END,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0{suffix}"
    );
    type OwnRoleProjection = (u16, String, u16, String, Option<String>, Option<String>);
    let found: OwnRoleProjection = tx
        .exec_first(row_query, params! {"owner"=>owner,"id"=>selected})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    let (id, indexed, slot, name, raw, row_digest) = found;
    let row_digest = row_digest.filter(|s| digest(s)).ok_or_else(invalid)?;
    let raw = raw.filter(|s| s.len() <= LIMIT).ok_or_else(invalid)?;
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| invalid())?;
    if id != selected
        || indexed != owner
        || slot != 0
        || row.id != id
        || row.account_id != indexed
        || row.slot != slot
        || row.name != name
        || row.level != 1
        || row.job != 2
        || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok(CurrentRead {
        view: FruitWelfareRead {
            revision,
            world_digest,
            account_ordinal,
            row_digest,
            document_digest: canonical.digest,
            row,
            document: canonical.saved,
        },
        raw_document: canonical.raw,
    })
}

/// Constructed only after a real known successful commit. Expected
/// packets are private data and never sent by this store. Future caller
/// must still independently recheck fresh exact current owner/document.
pub(crate) struct KnownFruitMinute {
    saved: FruitWelfareRead,
    packets: Vec<EntryPacket>,
    current: bool,
}
impl KnownFruitMinute {
    pub(crate) fn saved(&self) -> &FruitWelfareRead {
        &self.saved
    }
    pub(crate) fn current_packets(&self) -> Option<&[EntryPacket]> {
        self.current.then_some(self.packets.as_slice())
    }
}

impl NativeMysqlStore {
    pub(crate) fn fruit_welfare_first_read(
        &self,
        owner: &str,
        selected: u16,
        day: i32,
    ) -> Result<FruitWelfareRead, StoreError> {
        if owner.is_empty() || selected == 0 || day <= 0 {
            return Err(invalid());
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let current = current_read(&mut tx, owner, selected, day, false)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(current.view)
    }

    /// Single source-shaped minute, or exact valid early no-write. The
    /// proposal holds actual cache/header locks, carries the real prior
    /// continuous timer, and is consumed here. The store never accepts a
    /// desired document or clock value from an arbitrary caller.
    pub(crate) fn commit_fruit_welfare_current(
        &self,
        mut opaque: VerifiedFruitMinute<'_>,
    ) -> Result<Option<KnownFruitMinute>, StoreError> {
        let owner = opaque.prior().row().account_id.clone();
        let selected = opaque.prior().row().id;
        let day = opaque.day()?;
        if owner.is_empty() || selected == 0 || day <= 0 {
            return Err(invalid());
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let locked = current_read(&mut tx, &owner, selected, day, true)?;
        if &locked.view != opaque.prior() {
            return Err(StoreError::RevisionConflict);
        }
        let Some(plan) = opaque.locked_expected(&locked.view)? else {
            tx.rollback().map_err(|_| StoreError::Unavailable)?;
            opaque.finish_no_write()?;
            return Ok(None);
        };
        let revision = locked.view.document.revision;
        let next = revision
            .checked_add(1)
            .filter(|x| revision >= 0 && *x > 0)
            .ok_or_else(invalid)?;
        if plan.expected() != &locked.view.document {
            return Err(StoreError::RevisionConflict);
        }
        let payload = crate::source_state_json::state(plan.document())?;
        let packets = plan.earned_packets(locked.view.row())?;
        if payload.len() > LIMIT || !opaque.still_current(&plan)? {
            return Err(StoreError::RevisionConflict);
        }
        match (
            &locked.raw_document,
            &locked.view.document_digest,
            &locked.view.document.document,
        ) {
            // Exact known absent initial document only. Pure real timer
            // independently rejects any non-default or discontinuous prior.
            (None, None, None) if revision == 0 => {
                tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params!{"payload"=>&payload})
                    .map_err(|error|match error{
                        mysql::Error::MySqlError(error) if error.code==1062=>StoreError::RevisionConflict,
                        _=>StoreError::Unavailable,
                    })?;
            }
            (Some(raw), Some(_), Some(_)) if revision > 0 => {
                tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND BINARY payload=BINARY :raw",
                    params!{"payload"=>&payload,"revision"=>revision,"raw"=>raw})
                    .map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    tx.rollback()
                        .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                    return Err(StoreError::RevisionConflict);
                }
            }
            _ => return Err(StoreError::RevisionConflict),
        }
        // The exact resulting document must also pass the same bounded
        // SQL canonical gate and fresh physical equality while locked.
        // A failed post-image gate is rolled back, never treated as known.
        let after = match current_read(&mut tx, &owner, selected, day, true) {
            Ok(after) => after,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        let still_current = match opaque.still_current(&plan) {
            Ok(valid) => valid,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        if !after.view.same_physical(&locked.view)
            || after.view.document.revision != next
            || after.view.document.document.as_ref() != Some(plan.document())
            || after.view.document_digest.is_none()
            || !still_current
        {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut known = KnownFruitMinute {
            saved: after.view,
            packets,
            current: false,
        };
        known.current = opaque.finish_known(&known, plan);
        if !known.current {
            known.packets.clear();
        }
        Ok(Some(known))
    }
}
