//! Exact source #750 earned first Lv10 reward in actual same returned 9507 owner.
//! Child of the private 9507 persistence module. No generic mail grant or entry.
use super::*;
use serde_json::{Value, json};

pub(crate) struct VerifiedLevel10Claim {
    claimed: OwnRead,
}
impl VerifiedLevel10Claim {
    pub(crate) fn matches_current_row(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
    ) -> bool {
        snapshot.revision == self.claimed.world_revision
            && snapshot.account.id == self.claimed.row.account_id
            && snapshot.characters.as_slice() == std::slice::from_ref(&self.claimed.row)
            && row == &self.claimed.row
            && snapshot.globals["BladeSong"][&self.claimed.row.account_id]
                == self.claimed.own_registration
    }
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.claimed.document
    }
}
pub(crate) struct KnownLevel10Claim {
    snapshot: NativeAccountSnapshot,
    witness: VerifiedLevel10Claim,
}
impl KnownLevel10Claim {
    pub(crate) fn into_parts(self) -> (NativeAccountSnapshot, VerifiedLevel10Claim) {
        (self.snapshot, self.witness)
    }
}
fn exact_first_level10_images(
    prior: &OwnRead,
    now: i64,
) -> Result<(JourneyDocument, Value), StoreError> {
    let row = &prior.row;
    let state = row.state()?;
    if row.level != 10
        || row.job != 2
        || row.slot != 0
        || state["level"] != 10
        || state["exp"] != 55360
        || state["fatigue"] != 150
        || state["grow_type"] != 1
        || prior.pending_roster_read.is_some()
        || prior.own_cera != 0
        || prior.own_registration["InitialLevel"] != 2
        || prior.own_registration["Revision"] != 4
        || prior.own_registration["AccelerationConfirmed"] != true
        || prior.own_registration["ClaimedLevelReward"] != 0
        || prior.own_registration["FirstRewardSent"] != true
        || prior.own_registration["GrowthWelcomePending"] != false
        || prior.own_registration["InfoFirstPending"] != false
        || now <= 0
        || service_day(now)? != prior.adventure_login_day
        || prior.adventure_login_days != 1
    {
        return Err(StoreError::RevisionConflict);
    }
    let source = &prior.document;
    if source.revision <= 0 || prior.document_digest.is_none() {
        return Err(StoreError::RevisionConflict);
    }
    let mut doc = source.document.clone().ok_or_else(invalid)?;
    let owner = &row.account_id;
    let welcome_key = format!("{owner}/welcome");
    let delivery_key = format!("{owner}/level/10");
    let mails = doc["Mails"].as_array().ok_or_else(invalid)?;
    let deliveries = doc["BladeSongDeliveries"].as_object().ok_or_else(invalid)?;
    if doc["NextId"] != 2
        || mails.len() != 1
        || deliveries.len() != 1
        || deliveries.get(&welcome_key) != Some(&json!(""))
        || deliveries.contains_key(&delivery_key)
    {
        return Err(StoreError::RevisionConflict);
    }
    let welcome = &mails[0];
    if welcome["Id"] != 1
        || welcome["ToCharId"] != row.id
        || welcome["ToAccount"] != *owner
        || welcome["Read"] != false
        || welcome["Claimed"] != false
        || welcome["GoldClaimed"] != false
        || welcome["Saved"] != false
        || welcome["Gold"] != 0
        || welcome["Cera"] != 0
        || welcome["Items"]
            != json!([{"RawItem":null,"Transfer":null,"ItemId":490025807,"Count":1,"Claimed":false}])
    {
        return Err(StoreError::RevisionConflict);
    }
    // Prior source welcome image is independently verified by the genuine
    // completed 9507 receipt. Preserve every old field and row.
    let expires = now.checked_add(30 * 86400).ok_or_else(invalid)?;
    let mail = json!({"Id":2,"ToCharId":row.id,"ToAccount":owner,
        "Sender":"成长加速作战！","Title":"成长加速作战！",
        "Body":"[成长加速作战！]活动奖励已送达， 请注意查收。",
        "Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":490025811,"Count":1,"Claimed":false}],
        "CreatedAt":now,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    doc["Mails"].as_array_mut().ok_or_else(invalid)?.push(mail);
    doc["BladeSongDeliveries"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(delivery_key, json!(""));
    doc["NextId"] = json!(3);
    let mut member = prior.own_registration.clone();
    member["Revision"] = json!(5);
    member["ClaimedLevelReward"] = json!(10);
    Ok((
        JourneyDocument {
            revision: source.revision.checked_add(1).ok_or_else(invalid)?,
            document: Some(doc),
        },
        member,
    ))
}

impl NativeMysqlStore {
    /// Original source first level tier only. The successful document receipt
    /// and member update are atomically committed in this bounded native
    /// transaction, so ordinary failure is zero-write and the exact receipt
    /// cannot be emitted twice. Unknown commit fails closed.
    pub(crate) fn commit_level10_growth_reward(
        &self,
        opaque: &crate::game::acceleration9507_delivery::RewardCurrent<'_>,
        request: &[u8],
        now: i64,
    ) -> Result<KnownLevel10Claim, StoreError> {
        if request != [112, 1, 0, 0, 1, 0, 0, 0] || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let paid = opaque.paid();
        let settled = opaque.settled();
        let prior = &settled.settled;
        let expected =
            next_role::next_clear_candidate(&paid.paid.row)?.ok_or(StoreError::RevisionConflict)?;
        if paid.entered_ticks != settled.entered_ticks
            || expected != prior.row
            || paid.paid.world_revision.checked_add(1) != Some(prior.world_revision)
        {
            return Err(StoreError::RevisionConflict);
        }
        let (document, member) = exact_first_level10_images(prior, now)?;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let result = (|| {
            let owner = &prior.row.account_id;
            let complement = lock_world(&mut tx, owner, prior.world_revision, &prior.world_digest)?;
            if exact_known_row(
                &mut tx,
                prior,
                &prior.row,
                prior.world_revision,
                &complement,
            )? != *prior
                || !opaque.still_current()
            {
                return Err(StoreError::RevisionConflict);
            }
            let doc_hash = write_document(
                &mut tx,
                &prior.document,
                prior.document_digest.as_deref(),
                &document,
            )?;
            if !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let (revision, world_hash) = write_registration(
                &mut tx,
                owner,
                prior.world_revision,
                &prior.world_digest,
                &prior.own_registration,
                &member,
            )?;
            if !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let mut expected = prior.clone();
            expected.world_revision = revision;
            expected.world_digest = world_hash;
            expected.own_registration = member.clone();
            expected.document = document.clone();
            expected.document_digest = Some(doc_hash);
            if exact_known_row(&mut tx, &expected, &prior.row, revision, &complement)? != expected
                || !opaque.still_current()
            {
                return Err(StoreError::RevisionConflict);
            }
            let mut snapshot = opaque.snapshot().clone();
            snapshot.revision = revision;
            snapshot.globals["BladeSong"][owner] = member;
            Ok(KnownLevel10Claim {
                snapshot,
                witness: VerifiedLevel10Claim { claimed: expected },
            })
        })();
        let known = match result {
            Ok(v) => v,
            Err(e) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(e);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(known)
    }
    pub(crate) fn verify_level10_growth_reward(
        &self,
        claimed: &VerifiedLevel10Claim,
    ) -> Result<bool, StoreError> {
        let expected = &claimed.claimed;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let result = (|| {
            let complement = lock_world(
                &mut tx,
                &expected.row.account_id,
                expected.world_revision,
                &expected.world_digest,
            )?;
            Ok(exact_known_row(
                &mut tx,
                expected,
                &expected.row,
                expected.world_revision,
                &complement,
            )? == *expected)
        })();
        tx.rollback()
            .map_err(|_| StoreError::CommitOutcomeUnknown)?;
        result
    }
}
