//! A032 second original-proven prior only: actual source #714
//! a3b6424d318c96f2e597dfdcf192ccf0519abc95, run52780790484/job163368867294.
//! Private read-only canonical current-own prior0 comparison, no runtime,
//! no credential-derived raw digest, no generic store or writer authority.
//! The actual earlier closed C4/ready and normal fresh-auth lifecycle must
//! independently be proven by a future nonserializable current owner witness.
use super::{
    CharacterRecord, KnownRosterDesignation, LIMIT, NativeMysqlStore, OwnerView, RosterRead,
    RosterWriteOutcome, StoreError, current_read, digest, doc_guard, invalid, singleton_counts,
};
use crate::journey::service_day;
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};

/// Prior exact same-day own zero, no registered state; only typed Adventure
/// day/days and existing exact RosterRead metadata, never a fabricated
/// closed-ready event. The existing first-missing reader remains unchanged.
#[derive(Clone, PartialEq)]
pub(crate) struct PriorZeroRead {
    pub(crate) read: RosterRead,
    pub(crate) adventure_day: i32,
    pub(crate) adventure_days: i64,
}
impl std::fmt::Debug for PriorZeroRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PriorZeroRead(redacted)")
    }
}
impl PriorZeroRead {
    pub(crate) fn world_digest(&self) -> &str {
        &self.read.world_digest
    }
}

fn current_prior_zero(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    selected: u16,
    actual_day: i32,
    locked: bool,
) -> Result<PriorZeroRead, StoreError> {
    if owner.is_empty() || selected == 0 || actual_day <= 0 {
        return Err(invalid());
    }
    // Exact source prior absent registration and already-present own Cera0.
    // Only own typed Adventure login metadata and exact world/complement
    // digests are selected; no arbitrary world JSON transported.
    type World = (i64, String, String, String, String);
    let suffix = if locked { " FOR UPDATE" } else { "" };
    let (revision,world_digest,unrelated_digest,day,days):World=tx.exec_first(format!(r#"
        SELECT revision,LOWER(SHA2(CAST(globals_json AS BINARY),256)),
          LOWER(SHA2(CAST(JSON_REMOVE(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner)),CONCAT('$.AccountCera.',JSON_QUOTE(:owner))) AS BINARY),256)),
          JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))),
          JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays')))
          FROM cn100_world WHERE singleton=1 AND revision>0 AND OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT'
            AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong'))=0
            AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.AccountCera'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AccountCera'))=1
            AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner)))) IN ('INTEGER','UNSIGNED INTEGER')
            AND JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner))))='0'
            AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.AdventureAccounts'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AdventureAccounts'))=1
            AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner))))='OBJECT'
            AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))) IN ('INTEGER','UNSIGNED INTEGER')
            AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))) IN ('INTEGER','UNSIGNED INTEGER')
    {suffix}"#),params!{"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
    let day: i32 = day.parse().map_err(|_| invalid())?;
    let days: i64 = days.parse().map_err(|_| invalid())?;
    if revision <= 0
        || !digest(&world_digest)
        || !digest(&unrelated_digest)
        || day != actual_day
        || days != 1
    {
        return Err(StoreError::RevisionConflict);
    }
    singleton_counts(tx, owner, selected)?;
    // The existing exact source default-or-absent document guard; no
    // mailbox payload is transported and no owner item is imported.
    let document = doc_guard(tx, locked)?;
    if !matches!(&document, super::DocGuard::Absent) {
        let exact_key: u64 = tx.query_first("SELECT COUNT(*) FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox'")
            .map_err(|_| StoreError::Unavailable)?.ok_or_else(invalid)?;
        if exact_key != 1 {
            return Err(StoreError::RevisionConflict);
        }
    }
    let (account,account_ordinal):(String,i32)=tx.exec_first(format!(r#"
        SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner
          AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
          AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING'
          AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner
    {suffix}"#),params!{"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
    if account != owner || account_ordinal < 0 {
        return Err(StoreError::RevisionConflict);
    }
    type Role = (u16, String, u16, String, String, String);
    let (id,account,slot,name,raw,role_digest):Role=tx.exec_first(format!(r#"
        SELECT character_id,account_id,slot_value,character_name,snapshot_json,LOWER(SHA2(CAST(snapshot_json AS BINARY),256))
          FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0
          AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
    {suffix}"#),params!{"owner"=>owner,"id"=>selected}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
    if raw.len() > LIMIT || !digest(&role_digest) {
        return Err(invalid());
    }
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| invalid())?;
    let state = row.state()?;
    if id != selected
        || account != owner
        || slot != 0
        || row.id != id
        || row.account_id != account
        || row.slot != slot
        || row.name != name
        || row.job != 2
        || !crate::growth_roster_designation::supported_designation_role(&row)
        || state.get("grow_type").and_then(serde_json::Value::as_u64) != Some(1)
        || state.get("blade_song").is_some()
        || state.get("cera").is_some_and(|v| v.as_i64() != Some(0))
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok(PriorZeroRead {
        read: RosterRead {
            view: OwnerView {
                revision,
                account: owner.to_owned(),
                row,
                own_registration: None,
                own_cera: Some(0),
                physical_role_cera: 0,
            },
            world_digest,
            unrelated_digest,
            account_ordinal,
            role_digest,
            document,
        },
        adventure_day: day,
        adventure_days: days,
    })
}

impl NativeMysqlStore {
    /// Future caller must already prove actual current owner and the
    /// actual prior closed C4/ready lifecycle; this is only a typed RR
    /// comparison read, not a registration or writer authority.
    pub(crate) fn growth_roster_prior_zero_read(
        &self,
        owner: &str,
        role: u16,
        now: i64,
    ) -> Result<PriorZeroRead, StoreError> {
        if now <= 0 {
            return Err(invalid());
        }
        let day = service_day(now)?;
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
        let prior = current_prior_zero(&mut tx, owner, role, day, false)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(prior)
    }
}

impl NativeMysqlStore {
    pub(crate) fn commit_growth_roster_existing_zero(
        &self,
        mut opaque: crate::game::VerifiedPriorZeroDesignation<'_>,
    ) -> Result<RosterWriteOutcome, StoreError> {
        let owner = opaque.prior().read.view.account.clone();
        let selected = opaque.prior().read.view.row.id;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let locked = current_prior_zero(
            &mut tx,
            &owner,
            selected,
            opaque.prior().adventure_day,
            true,
        )?;
        if &locked != opaque.prior()
            || locked.read.view.own_registration.is_some()
            || locked.read.view.own_cera != Some(0)
        {
            return Err(StoreError::RevisionConflict);
        }
        let plan = opaque.locked_first(&locked)?;
        if plan.prior() != &locked.read.view || !opaque.still_current(&plan)? {
            return Err(StoreError::RevisionConflict);
        }
        let revision = locked.read.view.revision;
        let next = revision
            .checked_add(1)
            .filter(|v| *v > 0)
            .ok_or_else(invalid)?;
        let image = crate::source_state_json::state(plan.image())?;
        if image.len() > LIMIT {
            return Err(invalid());
        }
        if let Err(_error) = tx.exec_drop(
            r#"UPDATE cn100_world SET revision=:next,
              globals_json=JSON_SET(globals_json,
                CONCAT('$.BladeSong.',JSON_QUOTE(:owner)),CAST(:image AS JSON))
              WHERE singleton=1 AND revision=:revision
                AND BINARY LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest
                AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong'))='OBJECT'
                AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong'))=0
                AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.AccountCera'))='OBJECT'
                AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AccountCera'))=1
                AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner)))) IN ('INTEGER','UNSIGNED INTEGER')
                AND JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner))))='0'"#,
            params!{"next"=>next,"owner"=>&owner,"image"=>image,"revision"=>revision,"digest"=>&locked.read.world_digest},
        ) {
            tx.rollback().map_err(|_|StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::Unavailable);
        }
        if tx.affected_rows() != 1 {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // Re-evaluate exact SQL bounded own scope under locks before commit,
        // verify every unrelated canonical world field and role/document
        // metadata retained; no post-image read failure becomes a success.
        let after = match current_read(&mut tx, &owner, selected, true) {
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
        if after.view.revision != next
            || !locked.read.other_unchanged(&after)
            || after.view.own_registration.as_ref() != Some(plan.image())
            || after.view.own_cera != Some(0)
            || !still_current
        {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut known = KnownRosterDesignation {
            saved: after,
            current: false,
        };
        known.current = opaque.finish_known(&known);
        Ok(RosterWriteOutcome::Committed(Box::new(known)))
    }
}
