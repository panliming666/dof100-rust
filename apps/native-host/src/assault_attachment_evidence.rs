//! Detached comparison of an independently observed current owner's exact
//! A027-earned first gift mail -> visible C96 -> C95 attachment transition.
//! The original comparison remains evidence only. The detached planner below
//! requires a separate opaque actual native A027 commit proof and the live
//! current owner/endpoint; it adds no new store writer, route or generic
//! authority. A source oracle image, guessed document, or passing static test
//! does not establish native eligibility.
use crate::{
    mailbox, mailbox_commands,
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    tutorial_flags,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const BOX: i64 = 490024725;
const POTION: i64 = 490024726;
const CLAIM: u64 = 1001;
const EXPIRE: i64 = 30 * 86_400;

fn same_account(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) -> bool {
    a.globals == b.globals
        && a.account.id == b.account.id
        && a.account.created == b.account.created
        && a.account.password_hash == b.account.password_hash
        && a.account.other == b.account.other
}
fn ordinary(row: &CharacterRecord, owner: &str, slot: u16) -> Result<bool, StoreError> {
    Ok(row.id != 0
        && row.account_id == owner
        && row.slot == slot
        && row.level == 1
        && row.job == 2
        && row.state()?.get("grow_type").and_then(Value::as_u64) == Some(1))
}
fn expected_mail(row: &CharacterRecord, created: i64) -> Result<Value, StoreError> {
    let expires = created
        .checked_add(EXPIRE)
        .ok_or(StoreError::InvalidRecord)?;
    Ok(json!({
        "Id":1,"ToCharId":row.id,"ToAccount":row.account_id,
        "Sender":"AT-SO步行者","Title":"合金战士初上阵",
        "Body":"合金战士初上阵活动奖励已送达， 请注意查收。",
        "Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,
        "ItemId":BOX,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,
        "GoldClaimed":false,"Saved":false
    }))
}
fn request_and_ack_match(request: &[u8], ack: &[u8]) -> bool {
    let mut expected_request = 1u32.to_le_bytes().to_vec();
    expected_request.extend(CLAIM.to_le_bytes());
    let mut expected_ack = vec![1];
    expected_ack.extend(1u32.to_le_bytes());
    expected_ack.extend(1u64.to_le_bytes());
    expected_ack.extend(CLAIM.to_le_bytes());
    expected_ack.extend(0u32.to_le_bytes());
    request == expected_request && ack == expected_ack
}

fn expected_attachment_slot(state: &Value, now: i64) -> Option<i32> {
    let bag = tutorial_flags::inventory(state, now);
    let used = bag.iter().map(|r| r.0).collect::<BTreeSet<_>>();
    if used.len() != bag.len() || bag.iter().any(|i| matches!(i.1, BOX | POTION)) {
        return None;
    }
    // fd72 CharStore.CategoryRange -> ordinary 65..120 fallback.
    // Source C95 uses quickFirst=true. The existing bag expansion and locks
    // are respected; no slot is supplied by the client or fabricated.
    (3..=8)
        .chain(65..=96 + tutorial_flags::expansion(state))
        .find(|slot| !used.contains(slot) && !tutorial_flags::locked(state, *slot))
}

/// Private, non-serializable observation. This is solely a comparison
/// reference, not a write permit; its construction does NOT prove that A027
/// actually ran. The independent real native fixture must assert that actual
/// predecessor before it can use this comparison.
pub(crate) struct ObservedAttachment {
    before: NativeAccountSnapshot,
    doc: JourneyDocument,
    selected: CharacterRecord,
    created: i64,
    visible_at: i64,
    slot: i32,
}

/// Require the real original-shaped first A027 own earned mail, exact complete
/// current two-role physical scope and exact actually observed C96/N97 bytes.
/// This does not call the source, read third-party state or create the mail.
pub(crate) struct ObservedVisibility<'a> {
    pub(crate) before_open: &'a NativeAccountSnapshot,
    pub(crate) after_open: &'a NativeAccountSnapshot,
    pub(crate) before_doc: &'a JourneyDocument,
    pub(crate) after_doc: &'a JourneyDocument,
    pub(crate) selected: &'a CharacterRecord,
    pub(crate) all_roles: &'a [CharacterRecord],
    pub(crate) now: i64,
    pub(crate) c96_ack: &'a [u8],
    pub(crate) n97_body: &'a [u8],
}
pub(crate) fn observe_visible(
    observed: ObservedVisibility<'_>,
) -> Result<Option<ObservedAttachment>, StoreError> {
    let ObservedVisibility {
        before_open,
        after_open: snapshot,
        before_doc,
        after_doc: doc,
        selected: row,
        all_roles,
        now,
        c96_ack,
        n97_body,
    } = observed;
    if !same_account(before_open, snapshot)
        || before_open.revision != snapshot.revision
        || before_open.characters != snapshot.characters
        || before_doc != doc
        || snapshot.account.id.is_empty()
        || snapshot.revision < 0
        || snapshot.characters.len() != 2
        || all_roles != snapshot.characters.as_slice()
        || snapshot.characters[0] != *row
        || snapshot.characters[0].id == snapshot.characters[1].id
        || !ordinary(row, &snapshot.account.id, 0)?
        || !ordinary(&snapshot.characters[1], &snapshot.account.id, 1)?
        || doc.revision <= 0
        || !(1..=253_402_300_799).contains(&now)
        || c96_ack != [1, 0, 0]
    {
        return Ok(None);
    }
    let Some(saved) = doc.document.as_ref() else {
        return Ok(None);
    };
    let Some(created) = saved["Mails"][0]["CreatedAt"].as_i64() else {
        return Ok(None);
    };
    let day = crate::journey::service_day(now)?;
    if day <= 0 || created <= 0 || created > now || crate::journey::service_day(created)? != day {
        return Ok(None);
    }
    let mut exact = mailbox::default_document();
    exact["AssaultGiftDays"][&row.account_id] = json!(day);
    exact["NextId"] = json!(2);
    exact["Mails"] = json!([expected_mail(row, created)?]);
    if *saved != exact {
        return Ok(None);
    }
    let page = mailbox_commands::inbox_page(saved, row, now)?;
    if page.outside != 0
        || page.unread != 1
        || page.body != n97_body
        || page.body.get(..2) != Some(&[1, 0])
        || page.body.get(2..10) != Some(&CLAIM.to_le_bytes())
    {
        return Ok(None);
    }
    let state = row.state()?;
    if !state["mail_receipts"].is_null()
        && !state["mail_receipts"]
            .as_object()
            .is_some_and(|r| r.is_empty())
    {
        return Ok(None);
    }
    let Some(slot) = expected_attachment_slot(&state, now) else {
        return Ok(None);
    };
    Ok(Some(ObservedAttachment {
        before: snapshot.clone(),
        doc: doc.clone(),
        selected: row.clone(),
        created,
        visible_at: now,
        slot,
    }))
}

impl ObservedAttachment {
    /// Compare already committed/observed source-exact C95 transition.
    /// No new item is created, no candidate is passed to a store and no
    /// successful result can be converted into a grant or authorization.
    #[cfg(test)]
    pub(crate) fn matches_committed(
        self,
        after: &NativeAccountSnapshot,
        all_roles: &[CharacterRecord],
        after_doc: &JourneyDocument,
        request: &[u8],
        reply: &[u8],
        now: i64,
    ) -> Result<bool, StoreError> {
        if !request_and_ack_match(request, reply)
            || !same_account(&self.before, after)
            || self.before.revision.checked_add(1) != Some(after.revision)
            || self.doc.revision.checked_add(1) != Some(after_doc.revision)
            || after.characters.len() != 2
            || all_roles != after.characters.as_slice()
            || self.before.characters[1] != after.characters[1]
            || !(self.visible_at..=253_402_300_799).contains(&now)
            || crate::journey::service_day(now)? != crate::journey::service_day(self.created)?
        {
            return Ok(false);
        }
        let row = &after.characters[0];
        let mut metadata = self.selected.clone();
        metadata.state_json = row.state_json.clone();
        if *row != metadata {
            return Ok(false);
        }
        let old = self.selected.state()?;
        let actual = row.state()?;
        // Compare actual bag listing to the exact one new first available
        // source slot. Also compare complete persistent source raw state:
        // only canonical inventory and first own mail receipt may differ.
        let mut expected_bag = tutorial_flags::inventory(&old, self.visible_at);
        expected_bag.push((self.slot, BOX, 1));
        expected_bag.sort_unstable();
        let mut actual_bag = tutorial_flags::inventory(&actual, now);
        actual_bag.sort_unstable();
        if expected_bag != actual_bag
            || actual["inventory"] != json!(actual_bag)
            || tutorial_flags::locked(&old, self.slot)
        {
            return Ok(false);
        }
        let expiry = self
            .created
            .checked_add(EXPIRE)
            .ok_or(StoreError::InvalidRecord)?;
        let mut expected_state = old;
        expected_state["inventory"] = actual["inventory"].clone();
        expected_state["mail_receipts"] = json!({(format!("1/{}/0",self.created)):expiry});
        if expected_state != actual {
            return Ok(false);
        }
        let Some(mut expected_doc) = self.doc.document else {
            return Ok(false);
        };
        expected_doc["Mails"][0]["Read"] = json!(true);
        expected_doc["Mails"][0]["Claimed"] = json!(true);
        expected_doc["Mails"][0]["Items"][0]["Claimed"] = json!(true);
        Ok(after_doc.document.as_ref() == Some(&expected_doc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_exact_request_echo_not_whole_mail_or_mixed_claim() {
        let mut body = 1u32.to_le_bytes().to_vec();
        body.extend(CLAIM.to_le_bytes());
        let mut ack = vec![1];
        ack.extend(1u32.to_le_bytes());
        ack.extend(1u64.to_le_bytes());
        ack.extend(CLAIM.to_le_bytes());
        ack.extend(0u32.to_le_bytes());
        assert!(request_and_ack_match(&body, &ack));
        body[4..].copy_from_slice(&1u64.to_le_bytes());
        assert!(!request_and_ack_match(&body, &ack));
        body[4..].copy_from_slice(&CLAIM.to_le_bytes());
        ack[13] ^= 1;
        assert!(!request_and_ack_match(&body, &ack));
    }

    #[test]
    fn source_layout_rejects_held_box_and_preserves_first_legal_slot() {
        let mut state = json!({"grow_type":1,"inventory":[[3,8474,1]],
            "inventory_locks":{"4":true}});
        assert_eq!(expected_attachment_slot(&state, 1_800_000_000), Some(5));
        state["inventory"] = json!([[3, BOX, 1]]);
        assert_eq!(expected_attachment_slot(&state, 1_800_000_000), None);
    }
}

// The following detached planning layer is intentionally not registered in
// lib/game/store and cannot reach the wire. It does not turn the comparison
// above into authorization: a same-session proof must come from an actual
// successful native A027 write, then an observed no-write C96/N97. Future
// integration must bind these opaque values to the live endpoint/selection,
// clear them on role change/disconnect/config or service-day change, and
// revalidate under existing auction/pending-header locks before SQL and reply.

/// Only a successful existing opaque native A027 commit can create this
/// token in production. Neither the source receipt nor a caller's canonical
/// document can supply it. Non-cloneable: one current-session lineage.
pub(crate) struct EarnedGiftCommit {
    owner: NativeAccountSnapshot,
    committed: JourneyDocument,
}

fn same_snapshot(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) -> bool {
    same_account(a, b) && a.revision == b.revision && a.characters == b.characters
}

// Bind the returned actual committed mail/receipt to the supplied own
// physical prior *before* any additional owned snapshot query. An unrelated
// prior cannot direct a read even though the existing opaque write itself
// already committed successfully.
fn committed_matches_prior(
    prior: &NativeAccountSnapshot,
    committed: &JourneyDocument,
) -> Result<bool, StoreError> {
    if prior.revision < 0
        || prior.account.id.is_empty()
        || prior.characters.len() != 2
        || prior.characters[0].id == prior.characters[1].id
        || !ordinary(&prior.characters[0], &prior.account.id, 0)?
        || !ordinary(&prior.characters[1], &prior.account.id, 1)?
        || committed.revision <= 0
    {
        return Ok(false);
    }
    let Some(document) = committed.document.as_ref() else {
        return Ok(false);
    };
    let Some(created) = document["Mails"][0]["CreatedAt"].as_i64() else {
        return Ok(false);
    };
    if !(1..=253_402_300_799).contains(&created) {
        return Ok(false);
    }
    let day = crate::journey::service_day(created)?;
    if day <= 0 {
        return Ok(false);
    }
    let mut exact = mailbox::default_document();
    exact["AssaultGiftDays"][&prior.account.id] = json!(day);
    exact["NextId"] = json!(2);
    exact["Mails"] = json!([expected_mail(&prior.characters[0], created)?]);
    Ok(*document == exact)
}

/// Future existing A027 success-site adapter only: invokes the existing
/// specialized writer exactly once. A successful gift commit is always
/// returned even if the subsequent owned read cannot support the optional
/// attachment capability (never retry a committed gift). No new grant API,
/// JSON constructor, or external request; input is the existing opaque A027
/// write. The actual wrapper's current owner and profile gates still apply.
pub(crate) fn commit_existing_gift(
    store: &crate::store::NativeMysqlStore,
    write: crate::assault_gift_claim::AssaultGiftWrite,
    prior: &NativeAccountSnapshot,
) -> Result<(JourneyDocument, Option<EarnedGiftCommit>), StoreError> {
    let committed = store.commit_assault_gift_current(write)?;
    let proof = if committed_matches_prior(prior, &committed).unwrap_or(false) {
        store
            .assault_gift_owner_snapshot(&prior.account.id)
            .ok()
            .filter(|current| same_snapshot(current, prior))
            .map(|owner| EarnedGiftCommit {
                owner,
                committed: committed.clone(),
            })
    } else {
        None
    };
    Ok((committed, proof))
}

/// A live C96 wrapper may consume the committed proof after sending the
/// exact current owner's actual source-shaped visible attachment. This token
/// contains no externally supplied bag slot or claim amount.
pub(crate) struct VisibleEarnedAttachment(ObservedAttachment);
impl EarnedGiftCommit {
    pub(crate) fn observe(
        self,
        visibility: ObservedVisibility<'_>,
    ) -> Result<Option<VisibleEarnedAttachment>, StoreError> {
        if !same_snapshot(&self.owner, visibility.before_open)
            || &self.committed != visibility.before_doc
        {
            return Ok(None);
        }
        Ok(observe_visible(visibility)?.map(VisibleEarnedAttachment))
    }
}

/// Opaque exact source transition; no generic wallet/item/owner or Value
/// setter. A future specialized SQL transaction is required to lock world,
/// full own roster and exact raw document, compare these priors, and commit
/// exactly the normal successful role+document transition. Original source
/// character-first/header-second failure prefixes are not proven by this
/// plan; no broad header failure/repair parity or automatic retry is claimed.
/// No store writer is added here.
pub(crate) struct AssaultAttachmentWrite {
    before: NativeAccountSnapshot,
    before_doc: JourneyDocument,
    next_role: CharacterRecord,
    next_doc: JourneyDocument,
    ack: Vec<u8>,
}
pub(crate) struct AssaultAttachmentParts {
    pub(crate) before: NativeAccountSnapshot,
    pub(crate) before_doc: JourneyDocument,
    pub(crate) next_role: CharacterRecord,
    pub(crate) next_doc: JourneyDocument,
    /// Positive ACK only after verified durable commit and still-current
    /// actual endpoint. fd72 AuctionHouse.HandleMailboxExtractAsync then
    /// publishes N97/N99 inbox, main N13/Jade/Compass/Medal inventories,
    /// N53 unchanged wallet and source N488 receipt feedback. The exact
    /// fresh success has no stale/deferred or repair notice; source stale
    /// requests return zero-count ACK plus inbox and stale feedback without
    /// inventory/wallet publication. Only later C160 publishes changed N14
    /// slots. These output and role-first/header-second failure-prefix
    /// comparisons remain separate from this detached positive-only plan.
    pub(crate) ack: Vec<u8>,
}
/// Read-only planned positive projection used to validate every packet
/// before SQL. It carries no second write permit.
pub(crate) struct AttachmentPreview<'a> {
    pub(crate) prior: &'a CharacterRecord,
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) document: &'a JourneyDocument,
    pub(crate) ack: &'a [u8],
}
impl AssaultAttachmentWrite {
    pub(crate) fn preview(&self) -> Result<AttachmentPreview<'_>, StoreError> {
        let mut snapshot = self.before.clone();
        snapshot.revision = snapshot
            .revision
            .checked_add(1)
            .ok_or(StoreError::InvalidRecord)?;
        let first = snapshot
            .characters
            .first_mut()
            .ok_or(StoreError::InvalidRecord)?;
        *first = self.next_role.clone();
        Ok(AttachmentPreview {
            prior: &self.before.characters[0],
            snapshot,
            document: &self.next_doc,
            ack: &self.ack,
        })
    }
    pub(crate) fn into_parts(self) -> AssaultAttachmentParts {
        AssaultAttachmentParts {
            before: self.before,
            before_doc: self.before_doc,
            next_role: self.next_role,
            next_doc: self.next_doc,
            ack: self.ack,
        }
    }
}
impl VisibleEarnedAttachment {
    /// Only exact singleton visible attachment request; no whole letter,
    /// batch, other attachment, wallet, caller supplied item/count, or
    /// unknown receipt. Borrow the witness so an original stale/invalid
    /// request or definite SQL rollback does not consume the legitimate
    /// current proof. A future live wrapper clears it after known commit,
    /// invalidation or uncertain outcome. Exact prior CAS rejects replay.
    /// The existing current authenticated endpoint and
    /// source profile must be checked by the future caller, not by data.
    pub(crate) fn plan(
        &self,
        fresh: &NativeAccountSnapshot,
        fresh_doc: &JourneyDocument,
        request: &[u8],
        now: i64,
    ) -> Result<Option<AssaultAttachmentWrite>, StoreError> {
        let observed = &self.0;
        let mut ack = vec![1];
        ack.extend(1u32.to_le_bytes());
        ack.extend(1u64.to_le_bytes());
        ack.extend(CLAIM.to_le_bytes());
        ack.extend(0u32.to_le_bytes());
        if !request_and_ack_match(request, &ack)
            || !same_snapshot(&observed.before, fresh)
            || &observed.doc != fresh_doc
            || !(observed.visible_at..=253_402_300_799).contains(&now)
            || crate::journey::service_day(now)? != crate::journey::service_day(observed.created)?
        {
            return Ok(None);
        }
        let row = &observed.selected;
        let old = row.state()?;
        let old_bag = tutorial_flags::inventory(&old, now);
        // The already validated actual ordinary fresh role is canonical.
        // Legacy aliases, malformed inventory, other item-family bags and
        // a slot that has changed after visibility cannot be normalized or
        // repaired into an admitted positive transition here.
        if old["inventory"] != json!(old_bag)
            // The source positive send replays existing equipment/sort
            // locks. Only the tested actual fresh no-lock scope is admitted
            // until those separate protection packets have source evidence.
            || ["equipment_lock", "sort_lock", "inventory_locks"].iter().any(|key| {
                !old[*key].is_null() && !old[*key].as_object().is_some_and(|map| map.is_empty())
            })
            || ["jade_inventory", "miang_compasses"]
                .iter()
                .any(|key| !old[*key].is_null() && !old[*key].as_array().is_some_and(Vec::is_empty))
            || expected_attachment_slot(&old, now) != Some(observed.slot)
        {
            return Ok(None);
        }
        let mut bag = old_bag;
        bag.push((observed.slot, BOX, 1));
        bag.sort_unstable();
        let Some(mut candidate) =
            tutorial_flags::write_received_untimed(row, old.clone(), &bag, now, |item| {
                (item == BOX).then_some(0)
            })?
        else {
            return Ok(None);
        };
        let expiry = observed
            .created
            .checked_add(EXPIRE)
            .ok_or(StoreError::InvalidRecord)?;
        let mut next_state = candidate.state()?;
        next_state["mail_receipts"] = json!({(format!("1/{}/0", observed.created)):expiry});
        let mut expected = old;
        expected["inventory"] = json!(bag);
        expected["mail_receipts"] = next_state["mail_receipts"].clone();
        if next_state != expected {
            return Ok(None);
        }
        candidate.state_json = crate::source_state_json::state(&next_state)?;
        let Some(mut document) = fresh_doc.document.clone() else {
            return Ok(None);
        };
        document["Mails"][0]["Read"] = json!(true);
        document["Mails"][0]["Claimed"] = json!(true);
        document["Mails"][0]["Items"][0]["Claimed"] = json!(true);
        let next_doc = JourneyDocument {
            revision: fresh_doc
                .revision
                .checked_add(1)
                .ok_or(StoreError::InvalidRecord)?,
            document: Some(document),
        };
        Ok(Some(AssaultAttachmentWrite {
            before: fresh.clone(),
            before_doc: fresh_doc.clone(),
            next_role: candidate,
            next_doc,
            ack,
        }))
    }
}

#[cfg(test)]
mod detached_plan_tests {
    use super::*;
    use crate::store::AccountRecord;
    use std::collections::BTreeMap;

    const NOW: i64 = 1_798_598_400;

    // Synthetic pure algebra only. The private field construction below is
    // test-only; it creates neither a store row nor actual earned authority.
    fn fixture() -> (NativeAccountSnapshot, JourneyDocument) {
        let row = |id, slot| CharacterRecord {
            id,
            account_id: "local-pure-fixture".into(),
            slot,
            name: format!("fixture{slot}"),
            level: 1,
            job: 2,
            favorite_slot: 0,
            other: BTreeMap::new(),
            state_json: json!({"grow_type":1,"inventory":[[3,8474,1]]}).to_string(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 4,
            globals: json!({}),
            account: AccountRecord {
                id: "local-pure-fixture".into(),
                created: NOW,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row(1, 0), row(2, 1)],
        };
        let mut doc = mailbox::default_document();
        let day = crate::journey::service_day(NOW).unwrap();
        doc["AssaultGiftDays"][&snapshot.account.id] = json!(day);
        doc["NextId"] = json!(2);
        doc["Mails"] = json!([expected_mail(&snapshot.characters[0], NOW).unwrap()]);
        (
            snapshot,
            JourneyDocument {
                revision: 1,
                document: Some(doc),
            },
        )
    }
    fn visibility(
        snapshot: &NativeAccountSnapshot,
        doc: &JourneyDocument,
    ) -> Option<VisibleEarnedAttachment> {
        let page = mailbox_commands::inbox_page(
            doc.document.as_ref().unwrap(),
            &snapshot.characters[0],
            NOW,
        )
        .unwrap();
        EarnedGiftCommit {
            owner: snapshot.clone(),
            committed: doc.clone(),
        }
        .observe(ObservedVisibility {
            before_open: snapshot,
            after_open: snapshot,
            before_doc: doc,
            after_doc: doc,
            selected: &snapshot.characters[0],
            all_roles: &snapshot.characters,
            now: NOW,
            c96_ack: &[1, 0, 0],
            n97_body: &page.body,
        })
        .unwrap()
    }
    fn request(id: u64) -> Vec<u8> {
        let mut body = 1u32.to_le_bytes().to_vec();
        body.extend(id.to_le_bytes());
        body
    }

    #[test]
    fn synthetic_committed_owner_binding_rejects_unrelated_prior_before_read() {
        let (snapshot, doc) = fixture();
        assert!(committed_matches_prior(&snapshot, &doc).unwrap());
        let mut unrelated = snapshot.clone();
        unrelated.account.id = "unrelated-pure".into();
        for role in &mut unrelated.characters {
            role.account_id = unrelated.account.id.clone();
        }
        assert!(!committed_matches_prior(&unrelated, &doc).unwrap());
        let mut wrong_role = snapshot.clone();
        wrong_role.characters[0].id = 55;
        assert!(!committed_matches_prior(&wrong_role, &doc).unwrap());
    }

    #[test]
    fn exact_visible_synthetic_plan_is_one_box_and_existing_receipt_only() {
        let (snapshot, doc) = fixture();
        let write = visibility(&snapshot, &doc)
            .unwrap()
            .plan(&snapshot, &doc, &request(CLAIM), NOW)
            .unwrap()
            .unwrap();
        {
            let preview = write.preview().unwrap();
            assert_eq!(preview.snapshot.revision, snapshot.revision + 1);
            assert_eq!(preview.prior, &snapshot.characters[0]);
            assert_eq!(preview.snapshot.characters[1], snapshot.characters[1]);
            assert_eq!(preview.document.revision, doc.revision + 1);
            assert_eq!(preview.ack.len(), 25);
        }
        let parts = write.into_parts();
        assert!(same_snapshot(&parts.before, &snapshot));
        assert_eq!(parts.before_doc, doc);
        assert_eq!(
            parts.next_role.state().unwrap()["inventory"],
            json!([[3, 8474, 1], [4, BOX, 1]])
        );
        assert_eq!(
            parts.next_role.state().unwrap()["mail_receipts"],
            json!({(format!("1/{NOW}/0")):NOW+EXPIRE})
        );
        let mut after = snapshot.clone();
        after.revision += 1;
        after.characters[0] = parts.next_role;
        let comparison = visibility(&snapshot, &doc).unwrap().0;
        assert!(
            comparison
                .matches_committed(
                    &after,
                    &after.characters,
                    &parts.next_doc,
                    &request(CLAIM),
                    &parts.ack,
                    NOW,
                )
                .unwrap()
        );
    }

    #[test]
    fn synthetic_unsupported_protection_replay_never_admits_attachment() {
        let (mut snapshot, doc) = fixture();
        let mut state = snapshot.characters[0].state().unwrap();
        // Even an unrelated existing protection would require a separate
        // original source restoration packet; don't admit that scope.
        state["sort_lock"] = json!({"8":true});
        snapshot.characters[0].state_json = state.to_string();
        assert!(
            visibility(&snapshot, &doc)
                .unwrap()
                .plan(&snapshot, &doc, &request(CLAIM), NOW)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn synthetic_wrong_mixed_stale_and_replayed_views_never_prepare() {
        let (snapshot, doc) = fixture();
        let visible = visibility(&snapshot, &doc).unwrap();
        for id in [0, 1, CLAIM + 1] {
            assert!(
                visible
                    .plan(&snapshot, &doc, &request(id), NOW)
                    .unwrap()
                    .is_none()
            );
        }
        assert!(
            visible
                .plan(&snapshot, &doc, &request(CLAIM), NOW)
                .unwrap()
                .is_some()
        );
        let mut mixed = request(CLAIM);
        mixed[..4].copy_from_slice(&2u32.to_le_bytes());
        mixed.extend(1002u64.to_le_bytes());
        assert!(
            visibility(&snapshot, &doc)
                .unwrap()
                .plan(&snapshot, &doc, &mixed, NOW)
                .unwrap()
                .is_none()
        );
        let mut changed = snapshot.clone();
        changed.revision += 1;
        assert!(
            visibility(&snapshot, &doc)
                .unwrap()
                .plan(&changed, &doc, &request(CLAIM), NOW)
                .unwrap()
                .is_none()
        );
        let mut changed = doc.clone();
        changed.revision += 1;
        assert!(
            visibility(&snapshot, &doc)
                .unwrap()
                .plan(&snapshot, &changed, &request(CLAIM), NOW)
                .unwrap()
                .is_none()
        );
        assert!(
            visibility(&snapshot, &doc)
                .unwrap()
                .plan(&snapshot, &doc, &request(CLAIM), NOW + 86400)
                .unwrap()
                .is_none()
        );
        let parts = visibility(&snapshot, &doc)
            .unwrap()
            .plan(&snapshot, &doc, &request(CLAIM), NOW)
            .unwrap()
            .unwrap()
            .into_parts();
        let mut after = snapshot.clone();
        after.revision += 1;
        after.characters[0] = parts.next_role;
        assert!(visibility(&after, &parts.next_doc).is_none());
    }
}
