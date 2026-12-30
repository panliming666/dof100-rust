//! Detached A144 dedicated indexed own first daily-claim CAS draft.
//! No runtime registration, generic mailbox access, arbitrary desired
//! document, caller-selected assets, or new client authority. Only the
//! future sealed private actual A091 first-entry witness can call the
//! fixed source-shaped document-only transaction. Broader A092/A100
//! ordinary states are deliberately outside this optional projection.
use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::{
    festival::NativeFestivalCatalog, game::pixel_entry_delivery::daily_claim::VerifiedDailyClaim,
    mailbox, pixel_daily_side_claim::ExpectedDailyClaim,
};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
const LIMIT: usize = 33_554_432;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
/// SQL-side canonical whole document outside the one current own source
/// field. Before any raw transfer, exact canonical optional own default,
/// first entry or one unclaimed first daily result; no foreign mail,
/// account, other documents, hidden history or unrelated object.
const DOC_SHAPE: &str = r#"
 OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT'
 AND JSON_REMOVE(payload,'$.Festivals','$.Mails','$.NextId')=CAST(:doc_fixed AS JSON)
 AND JSON_TYPE(JSON_EXTRACT(payload,'$.Festivals'))='OBJECT'
 AND JSON_TYPE(JSON_EXTRACT(payload,'$.NextId'))='INTEGER'
 AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails'))='ARRAY'
 AND (
    (JSON_UNQUOTE(JSON_EXTRACT(payload,'$.NextId'))='1'
     AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=0
     AND (
          JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=0 OR
          (JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=1
           AND (
             JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))=CAST(:own_default AS JSON)
             OR JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))=CAST(:own_entered AS JSON)
           ))
     ))
    OR
    (JSON_UNQUOTE(JSON_EXTRACT(payload,'$.NextId'))='2'
     AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=1
     AND JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))=CAST(:own_claimed AS JSON)
     AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=1
     AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0]'))='OBJECT'
     AND JSON_REMOVE(JSON_EXTRACT(payload,'$.Mails[0]'),'$.CreatedAt','$.ExpiresAt')=CAST(:mail_fixed AS JSON)
     AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt'))='INTEGER'
     AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt'))='INTEGER'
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
    if default["Town601"]["Version"] != 0
        || default["Pixel"]["Revision"] != 0
        || default["Pixel"]["DailyClaims"] != 0
        || default["Pixel"]["PixelCoins"] != 500
    {
        return Err(invalid());
    }
    let mut entered = default.clone();
    entered["Town601"]["Version"] = json!(1);
    entered["Pixel"]["Day"] = json!(day);
    entered["Pixel"]["Revision"] = json!(1);
    entered["Pixel"]["LastConnect"] = json!(day);
    entered["Pixel"]["PixelBossMask"] = json!(0);
    entered["Pixel"]["Today"] = json!({"0":1,"3":0});
    entered["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
    let mut claimed = entered.clone();
    claimed["Pixel"]["DailyClaims"] = json!(1);
    claimed["Pixel"]["PixelCoins"] = json!(1000);
    claimed["Pixel"]["Revision"] = json!(2);
    let mail = json!({"Id":1,"ToCharId":role,"ToAccount":owner,
        "Sender":"像素勇士大创造","Title":"像素勇士大创造","Body":"像素勇士大创造任务奖励已送达。",
        "Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":490020712,"Count":40,"Claimed":false}],
        "Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let query = format!(
        "SELECT revision,CASE WHEN {DOC_SHAPE} THEN payload ELSE NULL END,CASE WHEN {DOC_SHAPE} THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'{suffix}"
    );
    let found: Option<(i64, Option<String>, Option<String>)> = tx
        .exec_first(
            query,
            params! {
                "owner"=>owner,
                "doc_fixed"=>crate::source_state_json::state(&base)?,
                "own_default"=>crate::source_state_json::state(&default)?,
                "own_entered"=>crate::source_state_json::state(&entered)?,
                "own_claimed"=>crate::source_state_json::state(&claimed)?,
                "mail_fixed"=>crate::source_state_json::state(&mail)?
            },
        )
        .map_err(|_| StoreError::Unavailable)?;
    match found {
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
// Canonical bounded raw document remains private inside the transaction.
struct CanonicalDocument {
    saved: JourneyDocument,
    digest: Option<String>,
    raw: Option<String>,
}
#[derive(Clone, PartialEq)]
pub(crate) struct DailyClaimRead {
    revision: i64,
    world_digest: String,
    account_ordinal: i32,
    row_digest: String,
    document_digest: Option<String>,
    row: CharacterRecord,
    document: JourneyDocument,
}
impl DailyClaimRead {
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
    view: DailyClaimRead,
    // Only bounded canonical prior own document; never a raw account/world.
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
    // world/account payload or credential data is returned from SQL.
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
    // Before any role/document payload, only aggregate counts of this
    // isolated current ordinary owner. Existing world lock protects the
    // singleton shape from the ordinary write path during the CAS.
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
    // Lock order is world -> exact bounded canonical document -> indexed
    // actual own account -> indexed actual own role.
    let canonical = canonical_doc(tx, owner, selected, day, locked)?;
    // The account lock and projection deliberately contain no password,
    // account payload, or credential-derived hash. Only current indexed
    // own Id + ordinal and typed equality of the serialized Id in SQL.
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
        view: DailyClaimRead {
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

/// Known result only, constructed exclusively after real successful SQL
/// commit in this module. No public constructor or arbitrary cache adoption.
pub(crate) struct KnownDailyClaim {
    saved: DailyClaimRead,
    expected: ExpectedDailyClaim,
}
impl KnownDailyClaim {
    pub(crate) fn saved(&self) -> &JourneyDocument {
        self.saved.document()
    }
    pub(crate) fn fresh(&self) -> &DailyClaimRead {
        &self.saved
    }
    pub(crate) fn expected(&self) -> &ExpectedDailyClaim {
        &self.expected
    }
}

impl NativeMysqlStore {
    /// Exact isolated own RR read. The only raw data is bounded current
    /// own physical role and SQL-canonical private document.
    pub(crate) fn pixel_daily_claim_read(
        &self,
        owner: &str,
        selected: u16,
        day: i32,
    ) -> Result<DailyClaimRead, StoreError> {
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

    /// Exactly one source-shaped first daily claim. The sealed proposal
    /// holds the actual shared auction/header locks and real witness. It
    /// carries no arbitrary desired write. There is no insert fallback:
    /// genuine first A091 entry already committed an existing document.
    pub(crate) fn commit_pixel_daily_claim_current(
        &self,
        mut opaque: VerifiedDailyClaim<'_>,
    ) -> Result<KnownDailyClaim, StoreError> {
        let owner = opaque.prior().row().account_id.clone();
        let selected = opaque.prior().row().id;
        let day = opaque.day();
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
        let revision = locked.view.document.revision;
        let next = revision
            .checked_add(1)
            .filter(|x| revision > 0 && *x > 0)
            .ok_or_else(invalid)?;
        let raw = locked.raw_document.ok_or(StoreError::RevisionConflict)?;
        if locked.view.document.document.is_none() || locked.view.document_digest.is_none() {
            return Err(StoreError::RevisionConflict);
        }
        // Real current owner/profile/day and source timestamps, sampled
        // from the actual live host while the exact SQL prior is locked.
        let expected = opaque
            .locked_expected(&locked.view)?
            .ok_or(StoreError::RevisionConflict)?;
        let payload = crate::source_state_json::state(expected.document())?;
        if payload.len() > LIMIT || !opaque.still_current()? {
            return Err(StoreError::RevisionConflict);
        }
        tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND BINARY payload=BINARY :raw",
            params!{"payload"=>&payload,"revision"=>revision,"raw"=>&raw})
            .map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // Verify the actual post-image under the same locked bounded SQL
        // canonical projection. An unsupported SQL shape must roll back,
        // never leave a known durable image that cannot be read.
        let after = match current_read(&mut tx, &owner, selected, day, true) {
            Ok(after) => after,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        let still_current = match opaque.still_current() {
            Ok(valid) => valid,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        if !after.view.same_physical(&locked.view)
            || after.view.document.revision != next
            || after.view.document.document.as_ref() != Some(expected.document())
            || after.view.document_digest.is_none()
            || !still_current
        {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let known = KnownDailyClaim {
            saved: after.view,
            expected,
        };
        // Known commit is authoritative. Do not leave an obsolete shared
        // document merely because current publication eligibility changed.
        opaque.adopt_known_cache(&known);
        Ok(known)
    }
}
