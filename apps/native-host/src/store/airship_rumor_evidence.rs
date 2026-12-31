//! A111 exact current first paid rumor opaque store. No arbitrary raw
//! document or credential transfer, no other asset/route writer.
use super::*;
use crate::town_entry::EntryPacket;

pub(crate) struct KnownRumor {
    current: FormationEvidence,
    packets: Vec<EntryPacket>,
    panel: Vec<u8>,
}
impl KnownRumor {
    pub(crate) fn current(&self) -> &FormationEvidence {
        &self.current
    }
    pub(crate) fn packets(&self) -> &[EntryPacket] {
        &self.packets
    }
    pub(crate) fn panel(&self) -> &[u8] {
        &self.panel
    }
}

impl NativeMysqlStore {
    pub(crate) fn commit_first_rumor_current(
        &self,
        mut opaque: crate::game::RumorWrite<'_>,
    ) -> Result<KnownRumor, StoreError> {
        let prior = opaque.prior().clone();
        let now = opaque.seconds();
        let revision = prior.document.revision;
        if revision <= 0 || revision.checked_add(1).is_none() || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        if crate::airship_first_fleet::rumor::first_paid_image(
            opaque.row(),
            prior.document(),
            now,
            24,
        )?
        .is_none()
        {
            return Err(StoreError::RevisionConflict);
        }
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let world:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)<=33554432 AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"revision"=>prior.world_revision,"digest"=>&prior.world_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if world != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let doc:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"revision"=>revision,"digest"=>&prior.document_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if doc != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        singleton_owner_scope(&mut tx)?;
        let account:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value=:ordinal AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner FOR UPDATE",
            params!{"owner"=>&prior.owner,"ordinal"=>prior.account_ordinal},
        ).map_err(|_|StoreError::Unavailable)?;
        let role:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)<=33554432 AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"id"=>prior.role_id,"owner"=>&prior.owner,"name"=>&prior.role_name,"digest"=>&prior.role_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if account != Some(1) || role != Some(1) || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let prepared = (|| -> Result<_, StoreError> {
            let mut entropy = [0u8; 1];
            getrandom::fill(&mut entropy).map_err(|_| StoreError::Unavailable)?;
            let member = 24 + i64::from(entropy[0] & 3);
            let (image, packets, panel) = crate::airship_first_fleet::rumor::first_paid_image(
                opaque.row(),
                prior.document(),
                now,
                member,
            )?
            .ok_or(StoreError::RevisionConflict)?;
            let next = image.revision;
            if revision.checked_add(1) != Some(next) {
                return Err(StoreError::InvalidRecord);
            }
            let next_document = image.document.ok_or(StoreError::InvalidRecord)?;
            let payload = crate::source_state_json::state(&next_document)?;
            let next_digest = fingerprint(&payload)?;
            if !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            Ok((next, next_document, payload, next_digest, packets, panel))
        })();
        let (next, next_document, payload, next_digest, packets, panel) = match prepared {
            Ok(value) => value,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        if tx.exec_drop(
            "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
            params!{"payload"=>&payload,"revision"=>revision,"digest"=>&prior.document_digest},
        ).is_err() {
            tx.rollback().map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::Unavailable);
        }

        if tx.affected_rows() != 1 || !opaque.still_current() {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // Exact locked next source payload fingerprint before COMMIT.
        let projected: Result<Option<u8>, _> = tx.exec_first(
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
            params!{"revision"=>next,"digest"=>&next_digest},
        );
        if !matches!(projected, Ok(Some(1))) || !opaque.still_current() {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut current = prior;
        current.document = JourneyDocument {
            revision: next,
            document: Some(next_document),
        };
        current.document_digest = next_digest;
        let known = KnownRumor {
            current,
            packets,
            panel,
        };
        opaque.adopt_known_cache(&known);
        Ok(known)
    }
}
