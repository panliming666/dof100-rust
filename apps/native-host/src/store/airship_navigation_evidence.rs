//! Exact own first source navigation evidence; private child of the
//! existing A104 typed indexed formation store. No credential digest or
//! arbitrary payload transport; one opaque exact current document UPDATE.
use super::*;

pub(crate) struct KnownNavigation {
    current: FormationEvidence,
    opcode: u16,
    section: Vec<u8>,
    ack: Vec<u8>,
    extra_sections: Vec<(u16, Vec<u8>)>,
}
impl KnownNavigation {
    pub(crate) fn current(&self) -> &FormationEvidence {
        &self.current
    }
    pub(crate) fn extra_sections(&self) -> &[(u16, Vec<u8>)] {
        &self.extra_sections
    }
    pub(crate) fn packets(&self) -> (u16, &[u8], &[u8]) {
        (self.opcode, &self.section, &self.ack)
    }
}

impl NativeMysqlStore {
    pub(crate) fn navigation_evidence(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
        expected: &JourneyDocument,
    ) -> Result<FormationEvidence, StoreError> {
        let [row] = cached.characters.as_slice() else {
            return Err(StoreError::RevisionConflict);
        };
        if owner.is_empty()
            || owner != cached.account.id
            || cached.revision <= 0
            || !cached.globals.is_object()
            || selected == 0
            || row.id != selected
            || row.account_id != owner
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        let expected_world = fingerprint(
            &serde_json::to_string(&cached.globals).map_err(|_| StoreError::InvalidRecord)?,
        )?;
        let expected_role =
            fingerprint(&serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?)?;
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        singleton_owner_scope(&mut tx)?;
        let (revision, world_digest, prior) = current_world(&mut tx, owner, false)?;
        if revision != cached.revision || world_digest != expected_world || prior.is_none() {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed, ordinal): (String, i32) = tx.exec_first(
            "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if indexed != owner || ordinal < 0 {
            return Err(StoreError::RevisionConflict);
        }
        let (id, indexed_owner, slot, name, digest): IndexedRole = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params!{"id"=>selected,"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if id != row.id
            || indexed_owner != owner
            || slot != row.slot
            || name != row.name
            || digest.as_deref() != Some(expected_role.as_str())
        {
            return Err(StoreError::RevisionConflict);
        }
        // The actual current owner cache must already contain this exact
        // canonical source stage. SQL returns only a scalar match; never
        // arbitrary document bytes or an account credential-derived digest.
        let raw = crate::source_state_json::state(
            expected
                .document
                .as_ref()
                .ok_or(StoreError::InvalidRecord)?,
        )?;
        let document_digest = fingerprint(&raw)?;
        if expected.revision <= 0 {
            return Err(StoreError::RevisionConflict);
        }
        let matched: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
            params!{"revision"=>expected.revision,"digest"=>&document_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if matched != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let document = expected.clone();
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(FormationEvidence {
            owner: owner.to_owned(),
            role_id: selected,
            role_name: row.name.clone(),
            world_revision: revision,
            world_digest,
            account_ordinal: ordinal,
            role_digest: expected_role,
            document_digest,
            document,
        })
    }

    pub(crate) fn commit_navigation_current(
        &self,
        mut opaque: crate::game::NavigationWrite<'_>,
    ) -> Result<KnownNavigation, StoreError> {
        let prior = opaque.prior().clone();
        let now = opaque.seconds();
        let (next_document, opcode, section, extra_sections, ack) =
            if let Some(index) = opaque.ship_build_index() {
                let plan = crate::airship_first_fleet::battle::ship_build::expected_ship_build(
                    opaque.row(),
                    prior.document(),
                    now,
                    index,
                    opaque.request(),
                )?
                .ok_or(StoreError::RevisionConflict)?;
                let next = plan.next_document.ok_or(StoreError::RevisionConflict)?;
                let mut sections = plan.sections.into_iter();
                let (opcode, section) = sections.next().ok_or(StoreError::InvalidRecord)?;
                let extra_sections = sections.collect::<Vec<_>>();
                if (opaque.fighting()
                    && !(opcode == 2076 && matches!(extra_sections.as_slice(), [(2074, _)])))
                    || (!opaque.fighting() && !extra_sections.is_empty())
                {
                    return Err(StoreError::InvalidRecord);
                }
                (next, opcode, section, extra_sections, plan.ack_body)
            } else if opaque.fighting() {
                let plan = crate::airship_first_fleet::battle::expected_battle_write(
                    opaque.row(),
                    prior.document(),
                    now,
                    opaque.request(),
                )?
                .ok_or(StoreError::RevisionConflict)?;
                let next = plan.next_document.ok_or(StoreError::RevisionConflict)?;
                let mut sections = plan.sections.into_iter();
                let (opcode, section) = sections.next().ok_or(StoreError::InvalidRecord)?;
                let extra_sections = sections.collect::<Vec<_>>();
                if opcode != 2076 || !matches!(extra_sections.as_slice(), [(2074, _)]) {
                    return Err(StoreError::InvalidRecord);
                }
                (next, opcode, section, extra_sections, plan.ack_body)
            } else {
                let plan = if opaque.arriving() {
                    crate::airship_first_fleet::navigation::expected_natural_arrival(
                        opaque.row(),
                        prior.document(),
                        now,
                    )?
                } else {
                    crate::airship_first_fleet::navigation::expected_navigation(
                        opaque.row(),
                        prior.document(),
                        now,
                        opaque.request(),
                    )?
                }
                .ok_or(StoreError::RevisionConflict)?;
                (
                    plan.next_document,
                    plan.section_opcode,
                    plan.section_body,
                    Vec::new(),
                    plan.ack_body,
                )
            };
        let revision = prior.document.revision;
        let (next, next_document) = next_document;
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
        if opaque.fighting() {
            const SOURCE_RATE: u32 = 1000;
            let draw = match source_first_battle_roll() {
                Ok(draw) => draw,
                Err(error) => {
                    tx.rollback()
                        .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                    return Err(error);
                }
            };
            if draw >= SOURCE_RATE || !opaque.still_current() {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(StoreError::RevisionConflict);
            }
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
        let known = KnownNavigation {
            current,
            opcode,
            section,
            ack,
            extra_sections,
        };
        opaque.adopt_known_cache(&known);
        Ok(known)
    }
}

fn source_first_battle_roll() -> Result<u32, StoreError> {
    let span = 1u64 << 32;
    let limit = span - span % 1000;
    for _ in 0..16 {
        let mut draw = [0u8; 4];
        getrandom::fill(&mut draw).map_err(|_| StoreError::Unavailable)?;
        let n = u64::from(u32::from_le_bytes(draw));
        if n < limit {
            return Ok((n % 1000) as u32);
        }
    }
    Err(StoreError::Unavailable)
}
