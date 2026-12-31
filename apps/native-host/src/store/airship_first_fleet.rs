//! Narrow source first same-day own Fleet and Ship login document transaction.
//! Private opaque transaction only; no general document-write or dispatch API.
#[path = "airship_formation_evidence.rs"]
pub(super) mod formation_evidence;

use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::airship_first_fleet::{FirstFleetWrite, FleetLoginFact, FleetPhysical};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

const RECORD_LIMIT: usize = 33_554_432;
type IndexedRole = (u16, String, u16, String, Option<String>);

// World/account raw bytes remain in SQL. Transfer only exact raw digests,
// world revision and the fixed own Adventure login fact fields + digest.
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
    Option<String>,
);
fn current_world<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
) -> Result<(i64, String, Option<FleetLoginFact>), StoreError> {
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let statement = format!(
        r#"SELECT revision,
        CASE WHEN OCTET_LENGTH(globals_json)<=33554432 THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END,
        JSON_TYPE(globals_json),
        JSON_TYPE(JSON_EXTRACT(globals_json,'$.AdventureAccounts')),
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner)))),
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))),
        CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay')))='INTEGER'
            THEN JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))) ELSE NULL END,
        JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))),
        CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays')))='INTEGER'
            THEN JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))) ELSE NULL END,
        CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner))))='OBJECT'
            THEN LOWER(SHA2(CAST(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner))) AS BINARY),256)) ELSE NULL END
        FROM cn100_world WHERE singleton=1{suffix}"#
    );
    let (revision, digest, root, accounts, own, day_type, day, days_type, days, fact_digest): WorldProjection =
        sql.exec_first(statement, params! {"owner"=>owner})
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
    if revision <= 0 || root != "OBJECT" || accounts.as_deref().is_some_and(|kind| kind != "OBJECT")
    {
        return Err(StoreError::InvalidRecord);
    }
    let fact = match (
        own.as_deref(),
        day_type.as_deref(),
        day,
        days_type.as_deref(),
        days,
        fact_digest,
    ) {
        (None, None, None, None, None, None) => None,
        (Some("OBJECT"), Some("INTEGER"), Some(day), Some("INTEGER"), Some(days), Some(digest)) => {
            Some(FleetLoginFact::from_indexed_store(
                day.parse::<i32>().map_err(|_| StoreError::InvalidRecord)?,
                days.parse::<i64>().map_err(|_| StoreError::InvalidRecord)?,
                digest,
            )?)
        }
        _ => return Err(StoreError::InvalidRecord),
    };
    Ok((revision, digest.ok_or(StoreError::InvalidRecord)?, fact))
}

fn current_own_account<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
) -> Result<String, StoreError> {
    if owner.is_empty() {
        return Err(StoreError::InvalidRecord);
    }
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let statement = format!(
        r#"SELECT account_id,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432
        AND JSON_TYPE(snapshot_json)='OBJECT'
        AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING'
        AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner
        THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END
        FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner{suffix}"#
    );
    let (indexed, digest): (String, Option<String>) = sql
        .exec_first(statement, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if indexed != owner {
        return Err(StoreError::RevisionConflict);
    }
    digest.ok_or(StoreError::InvalidRecord)
}

fn current_own_single_role<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    selected: u16,
    locked: bool,
) -> Result<CharacterRecord, StoreError> {
    // Source proof and existing planner admit the single ordinary physical
    // role scope only. Aggregate count rejects any wider physical roster
    // without fetching its payload.
    let total: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    if total != 1 {
        return Err(StoreError::RevisionConflict);
    }
    let statement = if locked {
        "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 FOR UPDATE"
    } else {
        "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0"
    };
    let (id, indexed_owner, slot, name, raw): IndexedRole = sql
        .exec_first(statement, params! {"owner"=>owner,"id"=>selected})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    let raw = raw.ok_or(StoreError::InvalidRecord)?;
    if raw.len() > RECORD_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if id == 0
        || id != selected
        || indexed_owner != owner
        || slot != 0
        || row.id != id
        || row.account_id != indexed_owner
        || row.slot != slot
        || row.name != name
        || row.level != 1
        || row.job != 2
        || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok(row)
}

fn singleton_owner_scope<Q: Queryable>(sql: &mut Q) -> Result<(), StoreError> {
    // Only scalar aggregate counts, never foreign row content.
    let accounts: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_accounts")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    let roles: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    if accounts != 1 || roles != 1 {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}

// Compare all unchanging document and own archive fields in SQL before
// raw payload crosses the store boundary. The only variable content is
// the source fleet/side integer fields and bounded integer site arrays.
// No mail/listing/history/third-owner or arbitrary nested field transfer.
const DOCUMENT_SHAPE: &str = r#"
    OCTET_LENGTH(payload)<=33554432
    AND JSON_TYPE(payload)='OBJECT'
    AND JSON_REMOVE(payload,'$.Festivals')=CAST(:doc_default AS JSON)
    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Festivals'))='OBJECT'
    AND (
      JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=0 OR
      (JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=1
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))))='OBJECT'
        AND JSON_REMOVE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))),
            '$.Air2557.Day', '$.Air2557.Version', '$.Air2557.BoxSites', '$.Air2557.TreasureSites', '$.Ship.Day', '$.Ship.Revision', '$.Ship.LastConnect', '$.Ship.Today')=CAST(:own_fixed AS JSON)
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.Day')))='INTEGER'
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.Version')))='INTEGER'
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Ship.Day')))='INTEGER'
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Ship.Revision')))='INTEGER'
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Ship.LastConnect')))='INTEGER'
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites')))='ARRAY'
        AND (JSON_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites')))=0 OR
             (JSON_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites')))=10
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[0]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[1]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[2]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[3]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[4]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[5]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[6]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[7]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[8]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.BoxSites[9]')))='INTEGER'))
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.TreasureSites')))='ARRAY'
        AND (JSON_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.TreasureSites')))=0 OR
             (JSON_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.TreasureSites')))=3
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.TreasureSites[0]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.TreasureSites[1]')))='INTEGER'
              AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Air2557.TreasureSites[2]')))='INTEGER'))
        AND JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Ship.Today')))='OBJECT'
        AND (JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Ship.Today'))=CAST('{}' AS JSON)
             OR JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner),'.Ship.Today'))=CAST('{"1":1,"7":1}' AS JSON)))
    )
"#;
fn current_document<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
) -> Result<Option<(i64, String)>, StoreError> {
    current_document_mode(sql, owner, locked, None)
}

fn current_document_mode<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
    cross: Option<(u16, i32)>,
) -> Result<Option<(i64, String)>, StoreError> {
    let mut doc = crate::journey::NativeJourneyCatalog::pinned()?.document(None)?;
    doc.as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .remove("Festivals")
        .ok_or(StoreError::InvalidRecord)?;
    let mut own = crate::festival::NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    if let Some((role, day)) = cross {
        if role == 0 || day <= 0 {
            return Err(StoreError::InvalidRecord);
        }
        doc["NextId"] = serde_json::json!(2);
        doc["Mails"] = serde_json::json!([{
            "Id":1,"ToCharId":role,"ToAccount":owner,
            "Sender":"像素勇士大创造","Title":"像素勇士大创造","Body":"像素勇士大创造任务奖励已送达。",
            "Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":490020712,"Count":40,"Claimed":false}],
            "Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false
        }]);
        own["Town601"]["Version"] = serde_json::json!(1);
        let pixel = &mut own["Pixel"];
        pixel["Day"] = serde_json::json!(day);
        pixel["Revision"] = serde_json::json!(2);
        pixel["LastConnect"] = serde_json::json!(day);
        pixel["PixelBossMask"] = serde_json::json!(0);
        pixel["Today"] = serde_json::json!({"0":1,"3":0});
        pixel["Total"] = serde_json::json!({"0":1,"1":1,"2":1,"17":0});
        pixel["DailyClaims"] = serde_json::json!(1);
        pixel["PixelCoins"] = serde_json::json!(1000);
    }
    for (section, keys) in [
        (
            "Air2557",
            &["Day", "Version", "BoxSites", "TreasureSites"][..],
        ),
        ("Ship", &["Day", "Revision", "LastConnect", "Today"][..]),
    ] {
        let map = own[section]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        for key in keys {
            map.remove(*key).ok_or(StoreError::InvalidRecord)?;
        }
    }
    let doc_default = crate::source_state_json::state(&doc)?;
    let own_fixed = crate::source_state_json::state(&own)?;
    let suffix = if locked { " FOR UPDATE" } else { "" };
    // For the independent A146 branch only, compare the same full canonical
    // document with the single already-known own Pixel attachment; its two
    // timestamps are the sole additional integer fields and validated in Rust.
    let shape = if cross.is_some() {
        DOCUMENT_SHAPE
            .replace(
                "JSON_REMOVE(payload,'$.Festivals')",
                "JSON_REMOVE(payload,'$.Festivals','$.Mails[0].CreatedAt','$.Mails[0].ExpiresAt')",
            )
            .replace(
                "JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=0 OR",
                "FALSE OR",
            )
            + " AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt'))='INTEGER' AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt'))='INTEGER'"
    } else {
        DOCUMENT_SHAPE.to_owned()
    };
    let statement = format!(
        "SELECT revision,CASE WHEN {shape} THEN payload ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'{suffix}"
    );
    let raw: Option<(i64, Option<String>)> = sql
        .exec_first(
            statement,
            params! {"owner"=>owner,"doc_default"=>doc_default,"own_fixed"=>own_fixed},
        )
        .map_err(|_| StoreError::Unavailable)?;
    match raw {
        None if cross.is_none() => Ok(None),
        Some((revision, Some(payload))) if revision > 0 && payload.len() <= RECORD_LIMIT => {
            Ok(Some((revision, payload)))
        }
        _ => Err(StoreError::InvalidRecord),
    }
}

impl NativeMysqlStore {
    /// Dedicated read-only RR source owner proof, not the generic
    /// account_snapshot all-role query. Actual game endpoint/current
    /// selection and config/day are checked by the private caller.
    pub(crate) fn first_fleet_owner_snapshot(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<FleetPhysical, StoreError> {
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
        singleton_owner_scope(&mut tx)?;
        let (revision, world_digest, prior) = current_world(&mut tx, owner, false)?;
        let account_digest = current_own_account(&mut tx, owner, false)?;
        let role = current_own_single_role(&mut tx, owner, selected, false)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        FleetPhysical::from_indexed_store(revision, world_digest, account_digest, role, prior)
    }

    /// Bounded own-scope current document, never a generic record selector.
    /// Full canonical own/default shape is validated by the opaque planner.
    pub(crate) fn first_fleet_document(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<JourneyDocument, StoreError> {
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
        singleton_owner_scope(&mut tx)?;
        let _ = current_own_account(&mut tx, owner, false)?;
        let _ = current_own_single_role(&mut tx, owner, selected, false)?;
        let saved = match current_document(&mut tx, owner, false)? {
            None => JourneyDocument {
                revision: 0,
                document: None,
            },
            Some((revision, raw)) => {
                let value: Value =
                    serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
                if !value.is_object() {
                    return Err(StoreError::InvalidRecord);
                }
                JourneyDocument {
                    revision,
                    document: Some(value),
                }
            }
        };
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(saved)
    }

    /// Independent exact same-day prior Pixel receipt plus initial Fleet only.
    pub(crate) fn first_cross_fleet_document(
        &self,
        owner: &str,
        selected: u16,
        day: i32,
        now: i64,
    ) -> Result<JourneyDocument, StoreError> {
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
        singleton_owner_scope(&mut tx)?;
        let _ = current_own_account(&mut tx, owner, false)?;
        let row = current_own_single_role(&mut tx, owner, selected, false)?;
        let (revision, raw) = current_document_mode(&mut tx, owner, false, Some((selected, day)))?
            .ok_or(StoreError::InvalidRecord)?;
        let value: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if !crate::airship_first_fleet::exact_cross_document(&row, &value, day, now) {
            return Err(StoreError::InvalidRecord);
        }
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(JourneyDocument {
            revision,
            document: Some(value),
        })
    }

    pub(crate) fn commit_first_fleet_current(
        &self,
        opaque: FirstFleetWrite,
    ) -> Result<JourneyDocument, StoreError> {
        let parts = opaque.into_parts();
        let expected = parts.expected;
        let snapshot = parts.snapshot;
        let document = parts.next;
        let cross = parts.cross;
        let own = snapshot.row();
        if snapshot.revision() <= 0
            || !document.is_object()
            || own.account_id.is_empty()
            || own.id == 0
        {
            return Err(StoreError::InvalidRecord);
        }
        let next = expected
            .revision
            .checked_add(1)
            .filter(|v| *v > 0)
            .ok_or(StoreError::InvalidRecord)?;
        let payload = crate::source_state_json::state(&document)?;
        if payload.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        // Existing world → exact document → own indexed physical lock order;
        // world serializes ordinary roster writes. Never update other rows.
        let locked_revision: i64 = tx
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if locked_revision != snapshot.revision() {
            return Err(StoreError::RevisionConflict);
        }
        singleton_owner_scope(&mut tx)?;
        let (revision, world_digest, _) = current_world(&mut tx, &own.account_id, true)?;
        if revision != snapshot.revision() || world_digest != snapshot.world_digest() {
            return Err(StoreError::RevisionConflict);
        }
        let cross_mode = cross.map(|(day, _)| (own.id, day));
        let stored = current_document_mode(&mut tx, &own.account_id, true, cross_mode)?;
        if let Some((day, now)) = cross
            && !expected.document.as_ref().is_some_and(|prior| {
                crate::airship_first_fleet::exact_cross_first_transition(
                    own, prior, &document, day, now,
                )
            })
        {
            return Err(StoreError::RevisionConflict);
        }
        match (&stored, expected.document.as_ref()) {
            (None, None) if expected.revision == 0 => {}
            (Some((revision, raw)), Some(prior))
                if *revision == expected.revision && *revision > 0 =>
            {
                if raw.len() > RECORD_LIMIT {
                    return Err(StoreError::InvalidRecord);
                }
                let value: Value =
                    serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
                if value != *prior {
                    return Err(StoreError::RevisionConflict);
                }
            }
            _ => return Err(StoreError::RevisionConflict),
        }
        if current_own_account(&mut tx, &own.account_id, true)? != snapshot.account_digest() {
            return Err(StoreError::RevisionConflict);
        }
        let role = current_own_single_role(&mut tx, &own.account_id, own.id, true)?;
        if &role != own {
            return Err(StoreError::RevisionConflict);
        }
        match stored {
            None => {
                tx.exec_drop(
                    "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params!{"payload"=>&payload},
                ).map_err(|error| match error {
                    mysql::Error::MySqlError(error) if error.code == 1062 => StoreError::RevisionConflict,
                    _ => StoreError::Unavailable,
                })?;
            }
            Some((revision, raw)) => {
                tx.exec_drop(
                    "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND BINARY payload=BINARY :raw",
                    params!{"payload"=>&payload,"revision"=>revision,"raw"=>raw},
                ).map_err(|_| StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        if let Some((day, now)) = cross {
            let actual = current_document_mode(&mut tx, &own.account_id, true, cross_mode)?
                .ok_or(StoreError::RevisionConflict)?;
            if actual.0 != next
                || serde_json::from_str::<Value>(&actual.1).ok().as_ref() != Some(&document)
                || !crate::airship_first_fleet::exact_cross_document(own, &document, day, now)
            {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(StoreError::RevisionConflict);
            }
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(JourneyDocument {
            revision: next,
            document: Some(document),
        })
    }
}
