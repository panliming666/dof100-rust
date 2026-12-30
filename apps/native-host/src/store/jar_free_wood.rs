//! Detached A072 private owner-only source-first wood document CAS.
//! No registration or generic account/mail/grant API.
use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::{
    jar_free_wood::{WoodPhysical, WoodWrite},
    town_entry::EntryPacket,
};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

const RECORD_LIMIT: usize = 33_554_432;

// Checked before raw transfer, not after JSON parsing: one exact source
// auction document, no foreign listing/bid/history/mail/festival payload.
// The pure model still requires *whole* canonical equality, including
// every own field and the exact unclaimed source mail shape.
const DOCUMENT_SHAPE: &str = r#"
    OCTET_LENGTH(payload)<=33554432
    AND JSON_TYPE(payload)='OBJECT' AND JSON_LENGTH(payload)=17
    AND JSON_CONTAINS_PATH(payload,'all','$.NextId','$.Listings','$.Bids','$.History','$.Mails',
        '$.GmDeliveries','$.StoryCardDeliveries','$.DevilHelperDeliveries','$.Level100Deliveries',
        '$.BladeSongDeliveries','$.AssaultGiftDays','$.Festivals','$.BotGoldPool','$.BotDailySpent',
        '$.BotDailyDate','$.BotListedCount','$.BotBoughtCount')=1
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.NextId'))='INTEGER'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.NextId')) IN ('1','2')
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.BotGoldPool')) IN ('INTEGER','UNSIGNED INTEGER')
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.BotGoldPool'))='5000000000'
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.BotDailySpent'))='INTEGER'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.BotDailySpent'))='0'
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.BotDailyDate'))='STRING'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.BotDailyDate'))=''
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.BotListedCount'))='INTEGER'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.BotListedCount'))='0'
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.BotBoughtCount'))='INTEGER'
    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.BotBoughtCount'))='0'
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Listings'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Listings'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Bids'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Bids'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.History'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.History'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.GmDeliveries'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.GmDeliveries'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.StoryCardDeliveries'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.StoryCardDeliveries'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.DevilHelperDeliveries'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.DevilHelperDeliveries'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Level100Deliveries'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Level100Deliveries'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.BladeSongDeliveries'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.BladeSongDeliveries'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.AssaultGiftDays'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.AssaultGiftDays'))=0
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Festivals'))='OBJECT'
    AND (
       JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=0 OR
       (JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=1
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))))='OBJECT')
    )
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails'))='ARRAY'
    AND (
       JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=0 OR
       (JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=1
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0]'))='OBJECT'
        AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails[0]'))=15
        AND JSON_CONTAINS_PATH(payload,'all','$.Mails[0].Id','$.Mails[0].ToCharId','$.Mails[0].ToAccount',
            '$.Mails[0].Sender','$.Mails[0].Title','$.Mails[0].Body','$.Mails[0].Gold','$.Mails[0].Cera',
            '$.Mails[0].Items','$.Mails[0].CreatedAt','$.Mails[0].ExpiresAt','$.Mails[0].Read',
            '$.Mails[0].Claimed','$.Mails[0].GoldClaimed','$.Mails[0].Saved')=1
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ToAccount'))='STRING'
        AND BINARY JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].ToAccount'))=BINARY :owner
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ToCharId'))='INTEGER'
        AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].ToCharId'))=CAST(:id AS CHAR)
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Items'))='ARRAY'
        AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails[0].Items'))=1
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Items[0]'))='OBJECT'
        AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails[0].Items[0]'))=5
        AND JSON_CONTAINS_PATH(payload,'all','$.Mails[0].Items[0].RawItem','$.Mails[0].Items[0].Transfer',
            '$.Mails[0].Items[0].ItemId','$.Mails[0].Items[0].Count','$.Mails[0].Items[0].Claimed')=1
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Items[0].RawItem'))='NULL'
        AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Items[0].Transfer'))='NULL')
    )
"#;
fn exact_indexed_singleton(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    selected: u16,
) -> Result<(), StoreError> {
    if owner.is_empty() || selected == 0 {
        return Err(StoreError::InvalidRecord);
    }
    let accounts: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_accounts")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    let roles: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    let own_accounts: u64 = tx.exec_first(
        "SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
        params!{"owner"=>owner}).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
    let own_roles: u64 = tx.exec_first(
        "SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
        params!{"id"=>selected,"owner"=>owner}).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
    if (accounts, roles, own_accounts, own_roles) != (1, 1, 1, 1) {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}
fn raw_document(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    id: u16,
    locked: bool,
) -> Result<Option<(i64, String)>, StoreError> {
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let query = format!(
        "SELECT revision,CASE WHEN {DOCUMENT_SHAPE} THEN payload ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'{suffix}"
    );
    let stored: Option<(i64, Option<String>)> = tx
        .exec_first(query, params! {"owner"=>owner,"id"=>id})
        .map_err(|_| StoreError::Unavailable)?;
    match stored {
        None => Ok(None),
        Some((revision, Some(raw))) if revision > 0 && raw.len() <= RECORD_LIMIT => {
            Ok(Some((revision, raw)))
        }
        Some(_) => Err(StoreError::InvalidRecord),
    }
}
fn typed_document(stored: Option<(i64, String)>) -> Result<JourneyDocument, StoreError> {
    match stored {
        None => Ok(JourneyDocument {
            revision: 0,
            document: None,
        }),
        Some((revision, raw)) => {
            let document: Value =
                serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
            if !document.is_object() {
                return Err(StoreError::InvalidRecord);
            }
            Ok(JourneyDocument {
                revision,
                document: Some(document),
            })
        }
    }
}
// Raw SHA256 computed from actual BINARY physical SQL image. Only the
// digest, revision and fixed current own coin type/zero projection leave
// SQL. Full globals may contain old unrelated owners; never transport it.
type WorldProjection = (
    i64,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);
fn world_identity(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    locked: bool,
) -> Result<(i64, String), StoreError> {
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let query = format!(
        r#"SELECT revision,
        CASE WHEN OCTET_LENGTH(globals_json)<=33554432 THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END,
        JSON_TYPE(globals_json),
        JSON_TYPE(JSON_EXTRACT(globals_json,'$.AdventureAccounts')),
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner)))),
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials'))),
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival'))),
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival.DanjinCoin'))),
        CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival.DanjinCoin')))='INTEGER'
            THEN JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival.DanjinCoin')))
            ELSE NULL END FROM cn100_world WHERE singleton=1{suffix}"#
    );
    let (revision, digest, root, accounts, account, materials, festival, coin_kind, coin): WorldProjection =
        tx.exec_first(query, params!{"owner"=>owner}).map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
    if revision <= 0
        || root != "OBJECT"
        || [accounts, account, materials, festival]
            .iter()
            .any(|kind| kind.as_deref().is_some_and(|kind| kind != "OBJECT"))
        || !matches!(
            (coin_kind.as_deref(), coin.as_deref()),
            (None, None) | (Some("INTEGER"), Some("0"))
        )
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok((revision, digest.ok_or(StoreError::InvalidRecord)?))
}
// Do not transport AccountRecord or its credential hash. Exact own typed
// indexed identity is checked in SQL before the BINARY digest is returned.
fn account_identity(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    locked: bool,
) -> Result<String, StoreError> {
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let query = format!(
        r#"SELECT account_id,
        CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432
            AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING'
            AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner
            THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END
        FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner{suffix}"#
    );
    let (id, digest): (String, Option<String>) = tx
        .exec_first(query, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if id != owner {
        return Err(StoreError::RevisionConflict);
    }
    digest.ok_or(StoreError::InvalidRecord)
}
pub(crate) struct WoodOwnerView {
    pub(crate) physical: WoodPhysical,
    pub(crate) document: JourneyDocument,
}
pub(crate) struct WoodCommitted {
    document: JourneyDocument,
    packets: Vec<EntryPacket>,
}
impl WoodCommitted {
    pub(crate) fn into_parts(self) -> (JourneyDocument, Vec<EntryPacket>) {
        (self.document, self.packets)
    }
}

impl NativeMysqlStore {
    /// Fresh dedicated RR owner read for this exact singleton fixture.
    /// Aggregate counts precede any payload read; no other account/role
    /// row is retrieved. Full own state is retained only for existing CAS.
    pub(crate) fn free_wood_owner_view(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<WoodOwnerView, StoreError> {
        if owner.is_empty() || selected == 0 {
            return Err(StoreError::InvalidRecord);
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
        exact_indexed_singleton(&mut tx, owner, selected)?;
        let (revision, world_digest) = world_identity(&mut tx, owner, false)?;
        let account_digest = account_identity(&mut tx, owner, false)?;
        let (id, indexed, slot, name, raw): (u16,String,u16,String,Option<String>) = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=:limit THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params!{"id"=>selected,"owner"=>owner,"limit"=>RECORD_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let row: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != selected
            || indexed != owner
            || slot != 0
            || row.id != id
            || row.account_id != indexed
            || row.slot != slot
            || row.name != name
            || row.job != 2
            || row.level != 1
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        let document = typed_document(raw_document(&mut tx, owner, selected, false)?)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(WoodOwnerView {
            physical: WoodPhysical::from_indexed_store(
                revision,
                world_digest,
                account_digest,
                row,
            )?,
            document,
        })
    }

    pub(crate) fn commit_free_wood_current(
        &self,
        opaque: WoodWrite,
    ) -> Result<WoodCommitted, StoreError> {
        let (physical, expected, document) = opaque.store_parts();
        let own = physical.row();
        if physical.revision() <= 0
            || !document.is_object()
            || own.id == 0
            || own.account_id.is_empty()
        {
            return Err(StoreError::InvalidRecord);
        }
        let next = expected
            .revision
            .checked_add(1)
            .filter(|v| *v > 0)
            .ok_or(StoreError::InvalidRecord)?;
        let payload = crate::source_state_json::state(document)?;
        if payload.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        // Same lock order as existing world/physical writes; never update
        // world, account or role rows for this source document-only grant.
        // Lock world revision first, then verify singleton physical counts
        // before the bounded own document/role payload crosses the SQL boundary.
        let locked_revision: i64 = tx
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if locked_revision != physical.revision() {
            return Err(StoreError::RevisionConflict);
        }
        exact_indexed_singleton(&mut tx, &own.account_id, own.id)?;
        let (revision, world_digest) = world_identity(&mut tx, &own.account_id, true)?;
        if revision != physical.revision() || world_digest != physical.world_digest() {
            return Err(StoreError::RevisionConflict);
        }
        // Validate and lock the exact prior document row before indexed
        // owner rows, in the existing world -> document -> physical order.
        // Preserve its original raw value as an additional update predicate.
        let stored = raw_document(&mut tx, &own.account_id, own.id, true)?;
        match (&stored, expected.document.as_ref()) {
            (None, None) if expected.revision == 0 => {}
            (Some((revision, raw)), Some(prior))
                if *revision == expected.revision && *revision > 0 =>
            {
                if raw.len() > 33_554_432 {
                    return Err(StoreError::InvalidRecord);
                }
                let current: Value =
                    serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
                if current != *prior {
                    return Err(StoreError::RevisionConflict);
                }
            }
            _ => return Err(StoreError::RevisionConflict),
        }
        if account_identity(&mut tx, &own.account_id, true)? != physical.account_digest() {
            return Err(StoreError::RevisionConflict);
        }
        // The proven singleton roster is checked using aggregate metadata,
        // never reading any unrelated account or character payload. The
        // world lock serializes all existing ordinary roster writers.
        let count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if count != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let indexed_role:Option<(u16,String,u16,String,Option<String>)>=tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner FOR UPDATE",
            params!{"id"=>own.id,"owner"=>&own.account_id},
        ).map_err(|_|StoreError::Unavailable)?;
        let (id, owner, slot, name, raw) = indexed_role.ok_or(StoreError::RevisionConflict)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let role: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != own.id
            || owner != own.account_id
            || slot != own.slot
            || name != own.name
            || role != *own
        {
            return Err(StoreError::RevisionConflict);
        }
        match stored {
            None => {
                tx.exec_drop(
                    "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params!{"payload"=>&payload},
                ).map_err(|error|match error{
                    mysql::Error::MySqlError(error) if error.code==1062=>StoreError::RevisionConflict,
                    _=>StoreError::Unavailable,
                })?;
            }
            Some((revision, raw)) => {
                tx.exec_drop(
                    "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND BINARY payload=BINARY :raw",
                    params!{"payload"=>&payload,"revision"=>revision,"raw"=>raw},
                ).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let document = JourneyDocument {
            revision: next,
            document: Some(document.clone()),
        };
        Ok(WoodCommitted {
            document,
            packets: opaque.into_committed_packets(),
        })
    }
}
