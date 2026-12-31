//! A109/A110 exact current first trade opaque store. No arbitrary raw
//! document or credential transfer, no other asset/route writer.
use super::*;
use crate::town_entry::EntryPacket;

pub(crate) struct KnownTrade {
    current: FormationEvidence,
    packets: Vec<EntryPacket>,
}
impl KnownTrade {
    pub(crate) fn current(&self) -> &FormationEvidence {
        &self.current
    }
    pub(crate) fn packets(&self) -> &[EntryPacket] {
        &self.packets
    }
}

impl NativeMysqlStore {
    pub(crate) fn commit_first_trade_current(
        &self,
        mut opaque: crate::game::TradeWrite<'_>,
    ) -> Result<KnownTrade, StoreError> {
        let prior = opaque.prior().clone();
        let now = opaque.seconds();
        let Some(plan) = crate::airship_first_fleet::trade::expected_trade(
            opaque.row(),
            prior.document(),
            now,
            opaque.request(),
        )?
        else {
            return Err(StoreError::RevisionConflict);
        };
        let revision = prior.document.revision;
        let Some((next, next_document)) = plan.next_document else {
            return Err(StoreError::RevisionConflict);
        };
        if plan.additional_source_feedback_count != 0 || !opaque.matches_plan(&plan.exact_packets) {
            return Err(StoreError::RevisionConflict);
        }
        if revision.checked_add(1) != Some(next) || revision <= 0 {
            return Err(StoreError::InvalidRecord);
        }
        let payload = crate::source_state_json::state(&next_document)?;
        let next_digest = fingerprint(&payload)?;
        if !opaque.still_current() {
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
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest FOR UPDATE",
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
        if tx.exec_drop(
            "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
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
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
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
        let known = KnownTrade {
            current,
            packets: plan.exact_packets,
        };
        opaque.adopt_known_cache(&known);
        Ok(known)
    }
}
