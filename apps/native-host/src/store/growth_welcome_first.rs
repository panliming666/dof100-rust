//! A030 detached dedicated typed current-own read-only adapter.
//! Fixed original #706 first welcome and #714 existing-own-zero prior.
//! Narrow current-owner welcome and natural Lv2 confirmation mutations.
//! No raw account credential/hash, unrelated world payload,
//! generic mail access or runtime registration. Exact whole source JSON
//! equality is checked in indexed RR before canonical comparison views.
use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::{
    growth_welcome_first::admission::{OwnRead, expected_registration, expected_retained_document},
    journey::service_day,
};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};

const LIMIT: usize = 33_554_432;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
fn exact_indexed_singleton(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    role: u16,
) -> Result<(), StoreError> {
    if owner.is_empty() || role == 0 {
        return Err(invalid());
    }
    let accounts: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_accounts")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let roles: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let own_accounts: u64 = tx.exec_first("SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner", params!{"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?.ok_or_else(invalid)?;
    let own_roles: u64 = tx.exec_first("SELECT COUNT(*) FROM cn100_characters WHERE character_id=:role AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",params!{"owner"=>owner,"role"=>role})
        .map_err(|_| StoreError::Unavailable)?.ok_or_else(invalid)?;
    if (accounts, roles, own_accounts, own_roles) != (1, 1, 1, 1) {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}

/// Only typed numeric own fields and raw world digest; no account or
/// unrelated global JSON leaves the DB. The later exact source registration
/// whole JSON comparison checks the independently read scalar times.
fn world_read(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
) -> Result<(i64, String, i64, i64, i32, i64), StoreError> {
    type World = (i64, String, String, String, String, String);
    let row: World = tx.exec_first(r#"
        SELECT revision,LOWER(SHA2(CAST(globals_json AS BINARY),256)),
            JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner),'.RegisteredAt'))),
            JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner),'.Revision'))),
            JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))),
            JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays')))
        FROM cn100_world WHERE singleton=1 AND revision>0 AND OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT'
          AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong'))=1
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner))))='OBJECT'
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner),'.RegisteredAt'))) IN ('INTEGER','UNSIGNED INTEGER')
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner),'.Revision'))) IN ('INTEGER','UNSIGNED INTEGER')
          AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.AccountCera'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AccountCera'))=1
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner)))) IN ('INTEGER','UNSIGNED INTEGER')
          AND JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner))))='0'
          AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.AdventureAccounts'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AdventureAccounts'))=1
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner))))='OBJECT'
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))) IN ('INTEGER','UNSIGNED INTEGER')
          AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))) IN ('INTEGER','UNSIGNED INTEGER')
    "#,params!{"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
    let (revision, world_digest, registered, kind, day, days) = row;
    if !digest(&world_digest) || revision <= 0 {
        return Err(StoreError::RevisionConflict);
    }
    Ok((
        revision,
        world_digest,
        registered.parse().map_err(|_| invalid())?,
        kind.parse().map_err(|_| invalid())?,
        day.parse().map_err(|_| invalid())?,
        days.parse().map_err(|_| invalid())?,
    ))
}

fn registration_matches(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    world_revision: i64,
    world_digest: &str,
    expected: &serde_json::Value,
) -> Result<(), StoreError> {
    let json = crate::source_state_json::state(expected)?;
    let matched: u64 = tx.exec_first(r#"
        SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision=:revision
          AND OCTET_LENGTH(globals_json)<=33554432 AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=:digest
          AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong'))='OBJECT'
          AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong'))=1
          AND CAST(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner))) AS JSON)=CAST(:expected AS JSON)
    "#,params!{"owner"=>owner,"revision"=>world_revision,"digest"=>world_digest,"expected"=>json})
        .map_err(|_|StoreError::Unavailable)?.ok_or_else(invalid)?;
    if matched != 1 {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}

fn own_role(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    role: u16,
    locked: bool,
) -> Result<(i32, CharacterRecord, String), StoreError> {
    let suffix = if locked { " FOR UPDATE" } else { "" };
    // Account raw and credential-derived digests never leave the query.
    let (account,ordinal):(String,i32)=tx.exec_first(format!(r#"
        SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner
          AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
          AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING'
          AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner
    {suffix}"#),params!{"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
    if account != owner || ordinal < 0 {
        return Err(StoreError::RevisionConflict);
    }
    type Role = (u16, String, u16, String, String, String);
    let (id,account,slot,name,raw,hash):Role=tx.exec_first(format!(r#"
        SELECT character_id,account_id,slot_value,character_name,snapshot_json,LOWER(SHA2(CAST(snapshot_json AS BINARY),256))
          FROM cn100_characters WHERE character_id=:role AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0
          AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
    {suffix}"#),params!{"owner"=>owner,"role"=>role}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
    if raw.len() > LIMIT || !digest(&hash) {
        return Err(invalid());
    }
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| invalid())?;
    let state = row.state()?;
    if id != role
        || account != owner
        || slot != 0
        || row.id != id
        || row.account_id != account
        || row.slot != slot
        || row.name != name
        || row.job != 2
        || !crate::growth_welcome_first::welcome_role(&row)
        || state.get("grow_type").and_then(serde_json::Value::as_u64) != Some(1)
        || state.get("blade_song").is_some()
        || state.get("cera").is_some_and(|v| v.as_i64() != Some(0))
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok((ordinal, row, hash))
}

/// A canonical comparison view is returned only after exact SQL whole JSON
/// equality, no arbitrary raw document/mail/body is brought into the host.
/// The only dynamic retained fields returned are typed created/expiry
/// times of the sole exact own source message, with current same-day bounds.
fn document_read(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    role: u16,
    registration_revision: i64,
    registered: i64,
    now: i64,
) -> Result<(JourneyDocument, Option<String>), StoreError> {
    let count: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_documents")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    if count == 0 && registration_revision == 1 {
        return Ok((
            JourneyDocument {
                revision: 0,
                document: None,
            },
            None,
        ));
    }
    if count != 1 {
        return Err(StoreError::RevisionConflict);
    }
    let expected = match registration_revision {
        1 => crate::mailbox::default_document(),
        3 | 4 => {
            let (created,expires):(String,String)=tx.exec_first(r#"
                SELECT JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt')),
                       JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt'))
                  FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox'
                    AND OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT'
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=1
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0]'))='OBJECT'
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ToAccount'))='STRING'
                    AND BINARY JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].ToAccount'))=BINARY :owner
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ToCharId')) IN ('INTEGER','UNSIGNED INTEGER')
                    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].ToCharId'))=CAST(:role AS CHAR)
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Id')) IN ('INTEGER','UNSIGNED INTEGER')
                    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].Id'))='1'
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Items'))='ARRAY' AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails[0].Items'))=1
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].Items[0].ItemId')) IN ('INTEGER','UNSIGNED INTEGER')
                    AND JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].Items[0].ItemId'))='490025807'
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt')) IN ('INTEGER','UNSIGNED INTEGER')
                    AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt')) IN ('INTEGER','UNSIGNED INTEGER')
            "#,params!{"owner"=>owner,"role"=>role}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
            let created: i64 = created.parse().map_err(|_| invalid())?;
            let expires: i64 = expires.parse().map_err(|_| invalid())?;
            let base = expires.checked_sub(30 * 86400).ok_or_else(invalid)?;
            let day = service_day(now)?;
            if created < registered
                || base < created
                || base > now
                || service_day(created)? != day
                || service_day(base)? != day
            {
                return Err(StoreError::RevisionConflict);
            }
            expected_retained_document(owner, role, created, expires)
        }
        _ => return Err(StoreError::RevisionConflict),
    };
    let json = crate::source_state_json::state(&expected)?;
    let (revision, hash): (i64, String) = tx
        .exec_first(
            r#"
        SELECT revision,LOWER(SHA2(CAST(payload AS BINARY),256)) FROM cn100_documents
          WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision>0 AND OCTET_LENGTH(payload)<=33554432
          AND JSON_TYPE(payload)='OBJECT' AND CAST(payload AS JSON)=CAST(:expected AS JSON)
    "#,
            params! {"expected"=>json},
        )
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if revision <= 0 || !digest(&hash) {
        return Err(StoreError::RevisionConflict);
    }
    Ok((
        JourneyDocument {
            revision,
            document: Some(expected),
        },
        Some(hash),
    ))
}

impl NativeMysqlStore {
    /// Private exact existing current-own comparison view, not a general
    /// document reader. Future caller must already prove actual current
    /// selected/roster ownership and real trusted time; no nested write.
    pub(crate) fn growth_welcome_current_read(
        &self,
        owner: &str,
        role: u16,
        now: i64,
    ) -> Result<OwnRead, StoreError> {
        if now <= 0 {
            return Err(invalid());
        }
        let today = service_day(now)?;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        exact_indexed_singleton(&mut tx, owner, role)?;
        let (
            world_revision,
            world_digest,
            registered,
            revision,
            adventure_login_day,
            adventure_login_days,
        ) = world_read(&mut tx, owner)?;
        if registered <= 0
            || registered > now
            || service_day(registered)? != today
            || adventure_login_day != today
            || adventure_login_days != 1
        {
            return Err(StoreError::RevisionConflict);
        }
        let (account_ordinal, row, role_digest) = own_role(&mut tx, owner, role, false)?;
        let own_registration =
            crate::growth_welcome_first::admission::expected_registration_for_row(
                &row, registered, revision,
            )
            .ok_or(StoreError::RevisionConflict)?;
        registration_matches(
            &mut tx,
            owner,
            world_revision,
            &world_digest,
            &own_registration,
        )?;
        let (document, document_digest) = if let Some(tier) =
            crate::growth_welcome_first::level20_archive::Tier::from_observed_role(&row, revision)
        {
            reward_archive::document_read_rewarded(&mut tx, &row, tier, registered, now)?
        } else {
            document_read(&mut tx, owner, role, revision, registered, now)?
        };
        // Exact actual same-transaction RosterRead for pending first only,
        // with private prior raw digests and default/absent document guard.
        let pending_roster_read = if revision == 1 {
            let actual = super::growth_roster_designation::compare_pending_for_welcome(
                &mut tx, owner, role,
            )?;
            if actual.view.revision != world_revision
                || actual.view.account != owner
                || actual.view.row != row
                || actual.view.own_cera != Some(0)
                || actual.view.own_registration.as_ref() != Some(&own_registration)
            {
                return Err(StoreError::RevisionConflict);
            }
            Some(actual)
        } else {
            None
        };
        tx.commit().map_err(|_| StoreError::Unavailable)?;
        Ok(OwnRead {
            row,
            world_revision,
            world_digest,
            role_digest,
            account_ordinal,
            own_cera: 0,
            own_registration,
            adventure_login_day,
            adventure_login_days,
            document,
            document_digest,
            pending_roster_read,
        })
    }
}

fn lock_world(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    revision: i64,
    hash: &str,
) -> Result<String, StoreError> {
    let complement:Option<String>=tx.exec_first(r#"SELECT LOWER(SHA2(CAST(JSON_REMOVE(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner))) AS BINARY),256)) FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' AND BINARY LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest FOR UPDATE"#,params!{"owner"=>owner,"revision"=>revision,"digest"=>hash}).map_err(|_|StoreError::Unavailable)?;
    complement
        .filter(|v| digest(v))
        .ok_or(StoreError::RevisionConflict)
}
fn lock_document(
    tx: &mut mysql::Transaction<'_>,
    doc: &JourneyDocument,
    hash: Option<&str>,
) -> Result<(), StoreError> {
    match (&doc.document, doc.revision, hash) {
        (None, 0, None) => {
            let count: u64 = tx
                .query_first("SELECT COUNT(*) FROM cn100_documents")
                .map_err(|_| StoreError::Unavailable)?
                .ok_or_else(invalid)?;
            if count != 0 {
                return Err(StoreError::RevisionConflict);
            }
        }
        (Some(expected), rev, Some(hash)) if rev > 0 => {
            let value = crate::source_state_json::state(expected)?;
            let found:Option<i64>=tx.exec_first(r#"SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest AND CAST(payload AS JSON)=CAST(:expected AS JSON) FOR UPDATE"#,params!{"revision"=>rev,"digest"=>hash,"expected"=>value}).map_err(|_|StoreError::Unavailable)?;
            if found != Some(rev) {
                return Err(StoreError::RevisionConflict);
            }
        }
        _ => return Err(StoreError::RevisionConflict),
    }
    Ok(())
}
fn write_document(
    tx: &mut mysql::Transaction<'_>,
    before: &JourneyDocument,
    before_hash: Option<&str>,
    after: &JourneyDocument,
) -> Result<String, StoreError> {
    use sha2::{Digest, Sha256};
    let payload = crate::source_state_json::state(after.document.as_ref().ok_or_else(invalid)?)?;
    if payload.len() > LIMIT || before.revision.checked_add(1) != Some(after.revision) {
        return Err(invalid());
    }
    match (before.revision,before_hash,&before.document){
 (0,None,None)=>tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",params!{"payload"=>&payload}),
 (rev,Some(hash),Some(_)) if rev>0=>tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND BINARY LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",params!{"payload"=>&payload,"revision"=>rev,"digest"=>hash}),
 _=>return Err(invalid())
 }.map_err(|_|StoreError::Unavailable)?;
    if tx.affected_rows() != 1 {
        return Err(StoreError::RevisionConflict);
    }
    let hash = format!("{:x}", Sha256::digest(payload.as_bytes()));
    lock_document(tx, after, Some(&hash))?;
    Ok(hash)
}
fn write_registration(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    old_rev: i64,
    old_hash: &str,
    old_image: &serde_json::Value,
    next_image: &serde_json::Value,
) -> Result<(i64, String), StoreError> {
    let next = old_rev.checked_add(1).ok_or_else(invalid)?;
    registration_matches(tx, owner, old_rev, old_hash, old_image)?;
    let json = crate::source_state_json::state(next_image)?;
    if json.len() > LIMIT {
        return Err(invalid());
    }
    tx.exec_drop("UPDATE cn100_world SET globals_json=JSON_SET(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner)),CAST(:expected AS JSON)),revision=revision+1 WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)<=33554432 AND BINARY LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest",params!{"owner"=>owner,"expected"=>json,"revision"=>old_rev,"digest"=>old_hash}).map_err(|_|StoreError::Unavailable)?;
    if tx.affected_rows() != 1 {
        return Err(StoreError::RevisionConflict);
    }
    let (revision, hash, _, _, _, _) = world_read(tx, owner)?;
    if revision != next {
        return Err(StoreError::RevisionConflict);
    }
    registration_matches(tx, owner, next, &hash, next_image)?;
    Ok((next, hash))
}

// Known stages are produced only by the exact current-owner welcome command.
pub(crate) struct KnownWelcomeMail {
    plan: crate::growth_welcome_first::FirstWelcome,
    document_hash: String,
    world_complement: String,
}
pub(crate) struct KnownWelcomeFirst {
    mail: KnownWelcomeMail,
    world_hash: String,
}
pub(crate) struct KnownWelcomeInfo {
    first: KnownWelcomeFirst,
}
impl KnownWelcomeMail {
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.plan.document_after
    }
}
impl KnownWelcomeFirst {
    pub(crate) fn registration(&self) -> &serde_json::Value {
        &self.mail.plan.registration_after_first
    }
    pub(crate) fn revision(&self) -> i64 {
        self.mail.plan.world_after_first
    }
}
impl KnownWelcomeInfo {
    pub(crate) fn registration(&self) -> &serde_json::Value {
        &self.first.mail.plan.registration_after_info
    }
    pub(crate) fn revision(&self) -> i64 {
        self.first.mail.plan.world_after_info
    }
}
fn lock_stage(
    tx: &mut mysql::Transaction<'_>,
    prior: &OwnRead,
    revision: i64,
    hash: &str,
    registration: &serde_json::Value,
    doc: &JourneyDocument,
    doc_hash: Option<&str>,
) -> Result<String, StoreError> {
    let owner = &prior.row.account_id;
    let role = prior.row.id;
    let complement = lock_world(tx, owner, revision, hash)?;
    lock_document(tx, doc, doc_hash)?;
    exact_indexed_singleton(tx, owner, role)?;
    let (ordinal, row, role_hash) = own_role(tx, owner, role, true)?;
    if ordinal != prior.account_ordinal || row != prior.row || role_hash != prior.role_digest {
        return Err(StoreError::RevisionConflict);
    }
    let observed = world_read(tx, owner)?;
    if observed.0 != revision
        || observed.1 != hash
        || observed.4 != prior.adventure_login_day
        || observed.5 != prior.adventure_login_days
    {
        return Err(StoreError::RevisionConflict);
    }
    registration_matches(tx, owner, revision, hash, registration)?;
    Ok(complement)
}
impl NativeMysqlStore {
    pub(crate) fn commit_welcome_mail(
        &self,
        opaque: &crate::game::growth_welcome_delivery::WelcomeCurrent<'_>,
    ) -> Result<KnownWelcomeMail, StoreError> {
        let prior = opaque.prior();
        let plan = opaque.first_plan()?;
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let complement = lock_stage(
            &mut tx,
            prior,
            prior.world_revision,
            &prior.world_digest,
            &plan.registration_before,
            &prior.document,
            prior.document_digest.as_deref(),
        )?;
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let result = (|| {
            let document_hash = write_document(
                &mut tx,
                &plan.document_before,
                prior.document_digest.as_deref(),
                &plan.document_after,
            )?;
            let after = lock_stage(
                &mut tx,
                prior,
                prior.world_revision,
                &prior.world_digest,
                &plan.registration_before,
                &plan.document_after,
                Some(&document_hash),
            )?;
            if after != complement || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            Ok(document_hash)
        })();
        let document_hash = match result {
            Ok(h) => h,
            Err(e) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(e);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(KnownWelcomeMail {
            plan,
            document_hash,
            world_complement: complement,
        })
    }
    pub(crate) fn commit_welcome_first(
        &self,
        opaque: &crate::game::growth_welcome_delivery::WelcomeCurrent<'_>,
        mail: KnownWelcomeMail,
    ) -> Result<KnownWelcomeFirst, StoreError> {
        let prior = opaque.prior();
        let plan = &mail.plan;
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let complement = lock_stage(
            &mut tx,
            prior,
            prior.world_revision,
            &prior.world_digest,
            &plan.registration_before,
            &plan.document_after,
            Some(&mail.document_hash),
        )?;
        if complement != mail.world_complement || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let result = (|| {
            let (revision, hash) = write_registration(
                &mut tx,
                &prior.row.account_id,
                prior.world_revision,
                &prior.world_digest,
                &plan.registration_before,
                &plan.registration_after_first,
            )?;
            let after = lock_stage(
                &mut tx,
                prior,
                revision,
                &hash,
                &plan.registration_after_first,
                &plan.document_after,
                Some(&mail.document_hash),
            )?;
            if revision != plan.world_after_first || after != complement || !opaque.still_current()
            {
                return Err(StoreError::RevisionConflict);
            }
            Ok(hash)
        })();
        let world_hash = match result {
            Ok(h) => h,
            Err(e) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(e);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(KnownWelcomeFirst { mail, world_hash })
    }
    pub(crate) fn verify_welcome_first(
        &self,
        opaque: &crate::game::growth_welcome_delivery::WelcomeCurrent<'_>,
        first: &KnownWelcomeFirst,
    ) -> Result<bool, StoreError> {
        if !opaque.still_current() {
            return Ok(false);
        }
        let prior = opaque.prior();
        let plan = &first.mail.plan;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let valid = lock_stage(
            &mut tx,
            prior,
            plan.world_after_first,
            &first.world_hash,
            &plan.registration_after_first,
            &plan.document_after,
            Some(&first.mail.document_hash),
        )
        .is_ok_and(|complement| complement == first.mail.world_complement)
            && opaque.still_current();
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(valid)
    }
    pub(crate) fn commit_welcome_info(
        &self,
        opaque: &crate::game::growth_welcome_delivery::WelcomeCurrent<'_>,
        sent: crate::game::growth_welcome_delivery::SentInfo,
    ) -> Result<KnownWelcomeInfo, StoreError> {
        let prior = opaque.prior();
        let first = sent.into_known();
        let plan = &first.mail.plan;
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let complement = lock_stage(
            &mut tx,
            prior,
            plan.world_after_first,
            &first.world_hash,
            &plan.registration_after_first,
            &plan.document_after,
            Some(&first.mail.document_hash),
        )?;
        if complement != first.mail.world_complement || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let result = (|| {
            let (revision, hash) = write_registration(
                &mut tx,
                &prior.row.account_id,
                plan.world_after_first,
                &first.world_hash,
                &plan.registration_after_first,
                &plan.registration_after_info,
            )?;
            let after = lock_stage(
                &mut tx,
                prior,
                revision,
                &hash,
                &plan.registration_after_info,
                &plan.document_after,
                Some(&first.mail.document_hash),
            )?;
            if revision != plan.world_after_info || after != complement || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            Ok(())
        })();
        if let Err(e) = result {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(e);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(KnownWelcomeInfo { first })
    }
    /// Exactly one source-owned Rev3 -> Rev4 confirmation. No mailbox write,
    /// role/wallet change, reward, preference change or dungeon authority.
    pub(crate) fn commit_natural_lv2_confirmation(
        &self,
        opaque: &crate::game::growth_welcome_delivery::ConfirmationCurrent<'_>,
    ) -> Result<KnownNaturalLv2Confirmation, StoreError> {
        let prior = opaque.prior();
        let registered = prior.own_registration["RegisteredAt"]
            .as_i64()
            .ok_or_else(invalid)?;
        let expected = expected_registration(&prior.row.account_id, prior.row.id, 2, registered, 3)
            .ok_or_else(invalid)?;
        let next = expected_registration(&prior.row.account_id, prior.row.id, 2, registered, 4)
            .ok_or_else(invalid)?;
        if prior.row.level != 2 || prior.own_registration != expected || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let complement = lock_stage(
            &mut tx,
            prior,
            prior.world_revision,
            &prior.world_digest,
            &expected,
            &prior.document,
            prior.document_digest.as_deref(),
        )?;
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let result = (|| {
            let (revision, hash) = write_registration(
                &mut tx,
                &prior.row.account_id,
                prior.world_revision,
                &prior.world_digest,
                &expected,
                &next,
            )?;
            let after = lock_stage(
                &mut tx,
                prior,
                revision,
                &hash,
                &next,
                &prior.document,
                prior.document_digest.as_deref(),
            )?;
            if after != complement || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            Ok(KnownNaturalLv2Confirmation {
                revision,
                hash,
                registration: next,
            })
        })();
        let known = match result {
            Ok(known) => known,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(known)
    }
}

pub(crate) struct KnownNaturalLv2Confirmation {
    revision: i64,
    hash: String,
    registration: serde_json::Value,
}
impl KnownNaturalLv2Confirmation {
    pub(crate) fn revision(&self) -> i64 {
        self.revision
    }
    pub(crate) fn registration(&self) -> &serde_json::Value {
        &self.registration
    }
    pub(crate) fn matches_retained(&self, before: &OwnRead, fresh: &OwnRead) -> bool {
        fresh.world_revision == self.revision
            && fresh.world_digest == self.hash
            && fresh.own_registration == self.registration
            && fresh.row == before.row
            && fresh.role_digest == before.role_digest
            && fresh.account_ordinal == before.account_ordinal
            && fresh.own_cera == before.own_cera
            && fresh.adventure_login_day == before.adventure_login_day
            && fresh.adventure_login_days == before.adventure_login_days
            && fresh.document == before.document
            && fresh.document_digest == before.document_digest
            && fresh.pending_roster_read.is_none()
    }
}

#[path = "acceleration9501_paid.rs"]
mod acceleration9501_paid;
pub(crate) use acceleration9501_paid::{
    Verified9501Settled, Verified9502Paid, Verified9502Settled, Verified9503Paid,
    Verified9503Settled, Verified9507Paid, Verified9507Settled, VerifiedAcceleration9501Entry,
    VerifiedLevel10Claim,
};

pub(crate) use acceleration9501_paid::Verified9503Reward;

#[path = "growth_welcome_level20_archive.rs"]
mod reward_archive;
