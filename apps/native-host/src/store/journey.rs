//! The original auction document has its own CAS. Journey changes never bump
//! world revision or compare/save the already committed pickup character.
use super::{CharacterRecord, NativeMysqlStore, StoreError};
use crate::journey::{
    JourneyChange, JourneyContext, JourneyFact, JourneyProjection, JourneyView,
    NativeJourneyCatalog,
};
use crate::town_entry::EntryPacket;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct JourneyDocument {
    /// Zero denotes the source ReadNativeDocument's absent-document version.
    pub revision: i64,
    pub document: Option<Value>,
}
pub struct PreparedJourney {
    pub document: JourneyDocument,
    pub shown: Option<JourneyView>,
}
pub struct PreparedJourneyProjection {
    pub document: JourneyDocument,
    pub packets: Vec<EntryPacket>,
    pub shown: Option<JourneyView>,
    pub wrote: bool,
}
impl PreparedJourneyProjection {
    /// The committed auction image is visible before either UI notification;
    /// the displayed receipt is valid only after both notifications succeed.
    /// Production TCP and the precise source failure-boundary test use this
    /// same publisher. The caller clears the old view before projecting.
    pub fn publish(
        self,
        cache: &mut Option<JourneyDocument>,
        shown: &mut Option<JourneyView>,
        mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        *cache = Some(self.document);
        *shown = None;
        for packet in self.packets {
            send(&packet)?;
        }
        *shown = self.shown;
        Ok(())
    }
}
impl NativeMysqlStore {
    /// Load once under the caller's auction-cache gate. Preserve this version
    /// for CAS; silently loading a newer document at save changes source stale
    /// failure/replay behavior. The store itself was schema-validated at open.
    pub fn load_journey_document(&self) -> Result<JourneyDocument, StoreError> {
        let mut sql = Self::connection(&self.config)?;
        let saved: Option<(i64, String)> = sql
            .query_first(
                "SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",
            )
            .map_err(|_| StoreError::Unavailable)?;
        match saved {
            None => Ok(JourneyDocument {
                revision: 0,
                document: None,
            }),
            Some((revision, payload)) => Ok(JourneyDocument {
                revision,
                document: Some(
                    serde_json::from_str(&payload).map_err(|_| StoreError::InvalidRecord)?,
                ),
            }),
        }
    }
    /// Exactly one source SaveNativeDocument boundary. A write failure is an
    /// ancillary Journey failure: C43's role/drop were committed earlier and
    /// the caller keeps its original Shown and continues its source ACK batch.
    pub fn commit_journey(
        &self,
        expected: &JourneyDocument,
        change: JourneyChange,
    ) -> Result<PreparedJourney, StoreError> {
        let document = self.commit_auction_document(expected, change.document)?;
        Ok(PreparedJourney {
            document,
            shown: change.shown,
        })
    }
    /// A publisher must clear Shown before this boundary. On Err, suppress
    /// its pending UI batch; an earlier rollover-login commit stays durable.
    pub fn commit_journey_projection(
        &self,
        expected: &JourneyDocument,
        projection: JourneyProjection,
    ) -> Result<PreparedJourneyProjection, StoreError> {
        let wrote = projection.change.is_some();
        let document = match projection.change {
            Some(document) => self.commit_auction_document(expected, document)?,
            None => expected.clone(),
        };
        Ok(PreparedJourneyProjection {
            document,
            packets: projection.packets,
            shown: projection.shown,
            wrote,
        })
    }
    /// Shared auction cache CAS for independent mail and Journey saves. The
    /// expected payload may be the newer in-memory view at the same revision.
    pub(crate) fn commit_auction_document(
        &self,
        expected: &JourneyDocument,
        document: Value,
    ) -> Result<JourneyDocument, StoreError> {
        self.commit_journey_payload(expected, document)
    }

    fn commit_journey_payload(
        &self,
        expected: &JourneyDocument,
        document: Value,
    ) -> Result<JourneyDocument, StoreError> {
        if !document.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        // Source signed-BIGINT addition fails its SQL update at this boundary.
        let next = expected
            .revision
            .checked_add(1)
            .ok_or(StoreError::Unavailable)?;
        let mut sql = Self::connection(&self.config)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        // The original auction/mail SaveNativeDocument uses the framework's
        // default string encoder; retain the shared cache Value and CAS token.
        let payload = crate::source_state_json::state(&document)?;
        if expected.revision == 0 {
            tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",params!{"payload"=>&payload}).map_err(|error|match error{mysql::Error::MySqlError(error)if error.code==1062=>StoreError::RevisionConflict,_=>StoreError::Unavailable})?;
        } else {
            tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:expected",params!{"payload"=>&payload,"expected"=>expected.revision}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(JourneyDocument {
            revision: next,
            document: Some(document),
        })
    }
    /// Convenience for a caller whose typed document was already loaded. For
    /// precise load/plan errors versus logged write failures, call plan_fact
    /// then commit_journey as separate steps instead.
    pub fn prepare_journey_fact(
        &self,
        expected: &JourneyDocument,
        row: &CharacterRecord,
        context: &JourneyContext<'_>,
        fact: JourneyFact,
        now: i64,
    ) -> Result<Option<PreparedJourney>, StoreError> {
        let Some(change) = NativeJourneyCatalog::pinned()?.plan_fact(
            expected.document.as_ref(),
            row,
            context,
            fact,
            now,
        )?
        else {
            return Ok(None);
        };
        self.commit_journey(expected, change).map(Some)
    }
}
