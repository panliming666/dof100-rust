//! Exact first-free A012 world-only commit, gated by the actual own C4 witness.
//! Cached snapshot is not session authority; no raw credential or generic world API.
use super::{NativeAccountSnapshot, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const LIMIT: usize = 33_554_432;

fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}

fn good_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FirstPageEvidence {
    owner: String,
    selected: u16,
    world_revision: i64,
    world_digest: String,
    role_digest: String,
    account_created: i64,
    account_ordinal: i32,
    document: Option<(i64, String)>,
}

impl NativeMysqlStore {
    /// Exact first page only: no retained ledger admission or generic read.
    /// All checks use one consistent readonly local database transaction.
    pub(crate) fn first_page_evidence(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
    ) -> Result<FirstPageEvidence, StoreError> {
        if cached.revision <= 0
            || owner.is_empty()
            || owner != cached.account.id
            || cached.account.created <= 0
            || !cached.account.other.is_empty()
            || selected == 0
            || cached.characters.len() != 1
            || cached
                .globals
                .get("BattlePass")
                .and_then(Value::as_object)
                .is_none_or(|book| !book.is_empty())
        {
            return Err(StoreError::RevisionConflict);
        }
        let row = &cached.characters[0];
        if row.id != selected
            || row.account_id != owner
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        let world_raw =
            serde_json::to_string(&cached.globals).map_err(|_| StoreError::InvalidRecord)?;
        let role_raw = serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?;
        if world_raw.len() > LIMIT || role_raw.len() > LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let metadata = json!({"Id":owner,"Created":cached.account.created}).to_string();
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
        let accounts: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let roles: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if (accounts, roles) != (1, 1) {
            return Err(StoreError::RevisionConflict);
        }
        let (revision, world_digest): (i64, Option<String>) = tx.query_first(
            "SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BattlePass'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BattlePass'))=0 THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END FROM cn100_world WHERE singleton=1",
        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        let world_digest = world_digest
            .filter(|v| good_digest(v))
            .ok_or(StoreError::RevisionConflict)?;
        if revision != cached.revision || world_digest != digest(&world_raw) {
            return Err(StoreError::RevisionConflict);
        }
        let account: Option<(String,i32)> = tx.exec_first(
            "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_REMOVE(snapshot_json,'$.PasswordHash')=CAST(:metadata AS JSON)",
            params! {"owner"=>owner,"metadata"=>metadata},
        ).map_err(|_| StoreError::Unavailable)?;
        let Some((account, account_ordinal)) = account else {
            return Err(StoreError::RevisionConflict);
        };
        if account != owner || account_ordinal < 0 {
            return Err(StoreError::RevisionConflict);
        }
        type IndexedRole = (u16, String, u16, String, Option<String>);
        let (id, account, slot, name, role_digest): IndexedRole = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params! {"id"=>selected,"owner"=>owner},
        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let role_digest = role_digest
            .filter(|v| good_digest(v))
            .ok_or(StoreError::RevisionConflict)?;
        if id != selected
            || account != owner
            || slot != row.slot
            || name != row.name
            || role_digest != digest(&role_raw)
        {
            return Err(StoreError::RevisionConflict);
        }

        // Only known untouched default document or actual absence; the SQL
        // comparison returns metadata/digest, never a stored document body.
        let count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_documents")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let document = match count {
            0 => None,
            1 => {
                let expected =
                    crate::source_state_json::state(&crate::mailbox::default_document())?;
                let (rev, hash): (i64, Option<String>) = tx.exec_first(
                    "SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT' AND CAST(payload AS JSON)=CAST(:expected AS JSON) THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'",
                    params! {"expected"=>expected},
                ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
                let hash = hash
                    .filter(|v| good_digest(v))
                    .ok_or(StoreError::RevisionConflict)?;
                if rev <= 0 {
                    return Err(StoreError::RevisionConflict);
                }
                Some((rev, hash))
            }
            _ => return Err(StoreError::RevisionConflict),
        };
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(FirstPageEvidence {
            owner: owner.to_owned(),
            selected,
            world_revision: revision,
            world_digest,
            role_digest,
            account_created: cached.account.created,
            account_ordinal,
            document,
        })
    }
}

impl FirstPageEvidence {
    pub(crate) fn matches_cache(&self, cache: Option<&super::JourneyDocument>) -> bool {
        let Ok(default) = crate::journey::NativeJourneyCatalog::pinned()
            .and_then(|catalog| catalog.document(None))
        else {
            return false;
        };
        match (&self.document, cache) {
            (None, Some(c)) => c.revision == 0 && c.document.as_ref() == Some(&default),
            (Some((r, _)), Some(c)) => {
                c.revision == *r
                    && crate::journey::NativeJourneyCatalog::pinned()
                        .and_then(|catalog| {
                            catalog.document(Some(&crate::mailbox::default_document()))
                        })
                        .is_ok_and(|expected| c.document.as_ref() == Some(&expected))
            }
            _ => false,
        }
    }
    pub(crate) fn postcommit_matches(
        &self,
        store: &NativeMysqlStore,
        cached: &NativeAccountSnapshot,
    ) -> Result<bool, StoreError> {
        if cached.account.id != self.owner
            || cached.characters.len() != 1
            || cached.characters[0].id != self.selected
            || cached.revision
                != self
                    .world_revision
                    .checked_add(1)
                    .ok_or(StoreError::InvalidRecord)?
        {
            return Ok(false);
        }
        let expected = cached.globals.to_string();
        if expected.len() > LIMIT {
            return Ok(false);
        }
        let mut conn = NativeMysqlStore::connection(&store.config)?;
        NativeMysqlStore::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let observed:Option<(i64,Option<String>)>=tx.exec_first("SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND CAST(globals_json AS JSON)=CAST(:expected AS JSON) THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END FROM cn100_world WHERE singleton=1",params!{"expected"=>&expected}).map_err(|_|StoreError::Unavailable)?;
        let accounts: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?;
        let roles: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?;
        let metadata = json!({"Id":self.owner,"Created":self.account_created}).to_string();
        let account:Option<(String,i32)>=tx.exec_first("SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_REMOVE(snapshot_json,'$.PasswordHash')=CAST(:metadata AS JSON)",params!{"owner"=>&self.owner,"metadata"=>metadata}).map_err(|_|StoreError::Unavailable)?;
        let row:Option<(u16,String,u16,String,Option<String>)>=tx.exec_first("SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",params!{"id"=>self.selected,"owner"=>&self.owner}).map_err(|_|StoreError::Unavailable)?;
        let docs: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_documents")
            .map_err(|_| StoreError::Unavailable)?;
        let doc:Option<(i64,Option<String>)>=tx.query_first("SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT' THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'").map_err(|_|StoreError::Unavailable)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        let doc_matches = match &self.document {
            None => docs == Some(0) && doc.is_none(),
            Some((r, hash)) => docs == Some(1) && doc == Some((*r, Some(hash.clone()))),
        };
        Ok(
            matches!(observed,Some((r,Some(ref hash))) if r==cached.revision&&hash==&digest(&expected))
                && (accounts, roles) == (Some(1), Some(1))
                && account == Some((self.owner.clone(), self.account_ordinal))
                && row
                    == Some((
                        self.selected,
                        self.owner.clone(),
                        0,
                        cached.characters[0].name.clone(),
                        Some(self.role_digest.clone()),
                    ))
                && doc_matches,
        )
    }
}
impl NativeMysqlStore {
    pub(crate) fn commit_first_page(
        &self,
        opaque: crate::game::battlepass_first_page_delivery::FirstPageWrite<'_>,
    ) -> Result<NativeAccountSnapshot, StoreError> {
        let p = opaque.into_parts();
        let e = &p.evidence;
        let cached = p.cached;
        if !p.still_current()
            || cached.account.id != e.owner
            || cached.revision != e.world_revision
            || self.first_page_evidence(cached, &e.owner, e.selected)? != *e
        {
            return Err(StoreError::RevisionConflict);
        }
        let image = crate::growth_equip_ticket::pass::first_free_page::first_free_page(
            &e.owner, e.selected, p.seconds, None,
        )?
        .ok_or(StoreError::InvalidRecord)?;
        if image.image() != &p.image {
            return Err(StoreError::InvalidRecord);
        }
        let mut next = cached.clone();
        next.revision = e
            .world_revision
            .checked_add(1)
            .ok_or(StoreError::InvalidRecord)?;
        let book = next
            .globals
            .get_mut("BattlePass")
            .and_then(Value::as_object_mut)
            .ok_or(StoreError::InvalidRecord)?;
        if !book.is_empty() {
            return Err(StoreError::RevisionConflict);
        }
        book.insert(e.owner.clone(), p.image.clone());
        let next_raw = next.globals.to_string();
        if next_raw.len() > LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let next_hash = digest(&next_raw);
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let checked = (|| -> Result<bool, StoreError> {
            let w:Option<(i64,Option<String>)>=tx.query_first("SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BattlePass'))='OBJECT' AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BattlePass'))=0 THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END FROM cn100_world WHERE singleton=1 FOR UPDATE").map_err(|_|StoreError::Unavailable)?;
            if w != Some((e.world_revision, Some(e.world_digest.clone()))) {
                return Ok(false);
            }
            let accounts: Option<u64> = tx
                .query_first("SELECT COUNT(*) FROM cn100_accounts")
                .map_err(|_| StoreError::Unavailable)?;
            let roles: Option<u64> = tx
                .query_first("SELECT COUNT(*) FROM cn100_characters")
                .map_err(|_| StoreError::Unavailable)?;
            if (accounts, roles) != (Some(1), Some(1)) {
                return Ok(false);
            }
            let metadata = json!({"Id":e.owner,"Created":e.account_created}).to_string();
            let account:Option<(String,i32)>=tx.exec_first("SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_REMOVE(snapshot_json,'$.PasswordHash')=CAST(:metadata AS JSON) FOR UPDATE",params!{"owner"=>&e.owner,"metadata"=>metadata}).map_err(|_|StoreError::Unavailable)?;
            if account != Some((e.owner.clone(), e.account_ordinal)) {
                return Ok(false);
            }
            let row:Option<(u16,String,u16,String,Option<String>)>=tx.exec_first("SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 FOR UPDATE",params!{"id"=>e.selected,"owner"=>&e.owner}).map_err(|_|StoreError::Unavailable)?;
            if row
                != Some((
                    e.selected,
                    e.owner.clone(),
                    0,
                    cached.characters[0].name.clone(),
                    Some(e.role_digest.clone()),
                ))
            {
                return Ok(false);
            }
            let docs: Option<u64> = tx
                .query_first("SELECT COUNT(*) FROM cn100_documents")
                .map_err(|_| StoreError::Unavailable)?;
            let doc:Option<(i64,Option<String>)>=tx.query_first("SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT' THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE").map_err(|_|StoreError::Unavailable)?;
            Ok(match &e.document {
                None => docs == Some(0) && doc.is_none(),
                Some((rev, hash)) => docs == Some(1) && doc == Some((*rev, Some(hash.clone()))),
            })
        })();
        if !matches!(&checked, Ok(true)) || !p.still_current() {
            tx.rollback().map_err(|_| StoreError::Unavailable)?;
            return Err(checked.err().unwrap_or(StoreError::RevisionConflict));
        }
        let changed=tx.exec_drop("UPDATE cn100_world SET revision=:nextrev,globals_json=:next WHERE singleton=1 AND revision=:old AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=:oldhash",params!{"nextrev"=>next.revision,"next"=>&next_raw,"old"=>e.world_revision,"oldhash"=>&e.world_digest}).is_ok()&&tx.affected_rows()==1;
        let locked:Result<Option<(i64,String)>,_>=tx.query_first("SELECT revision,LOWER(SHA2(CAST(globals_json AS BINARY),256)) FROM cn100_world WHERE singleton=1 FOR UPDATE");
        if !changed
            || !matches!(locked,Ok(Some((r,ref h))) if r==next.revision&&h==&next_hash)
            || !p.still_current()
        {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(next)
    }
}
