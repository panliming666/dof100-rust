//! Held source #834 sequential earned tier transaction.
//! Child of acceleration9503_paid. Only a returned-current opaque witness
//! from the actual normal 9503 path can supply the preimage.
//! No fresh selection, arbitrary mailbox, attachment claim, or other tier.
use super::*;
use serde_json::{Value, json};

pub(crate) struct Verified9503Reward {
    claimed: OwnRead,
    tier: u8,
}
impl Verified9503Reward {
    pub(crate) fn tier(&self) -> u8 {
        self.tier
    }
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.claimed.document
    }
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
}

pub(crate) struct Known9503Reward {
    snapshot: NativeAccountSnapshot,
    witness: Verified9503Reward,
}
impl Known9503Reward {
    pub(crate) fn into_parts(self) -> (NativeAccountSnapshot, Verified9503Reward) {
        (self.snapshot, self.witness)
    }
}

fn next_images(
    prior: &OwnRead,
    already_claimed: Option<&Verified9503Reward>,
    now: i64,
) -> Result<(u8, JourneyDocument, Value), StoreError> {
    let row = &prior.row;
    let state = row.state()?;
    if row.level != 20
        || row.job != 2
        || row.slot != 0
        || state["exp"] != 1_219_958
        || state["fatigue"] != 144
        || prior.pending_roster_read.is_some()
        || now <= 0
        || service_day(now)? != prior.adventure_login_day
        || prior.adventure_login_days != 1
        || prior.own_cera != 0
        || prior.document.revision <= 0
        || prior.document_digest.is_none()
    {
        return Err(StoreError::RevisionConflict);
    }
    let (tier, item, previous, expected_revision) = match already_claimed {
        None => {
            let view = crate::growth_welcome_first::OwnView {
                row,
                owner: &row.account_id,
                world_revision: prior.world_revision,
                own_cera: prior.own_cera,
                registration: &prior.own_registration,
                document: &prior.document,
                current_owner_verified: true,
            };
            if crate::growth_welcome_first::classify(&view, now)?
                != Some(crate::growth_welcome_first::ArchiveKind::Retained)
            {
                return Err(StoreError::RevisionConflict);
            }
            (10u8, 490025811u32, 0u8, 4i64)
        }
        Some(receipt) if receipt.tier == 10 && receipt.claimed == *prior => {
            // This receipt is private and only returned after successful
            // commit of this exact first tier; not reconstructed from level.
            (20, 490025814, 10, 5)
        }
        _ => return Err(StoreError::RevisionConflict),
    };
    if prior.own_registration["Revision"] != expected_revision
        || prior.own_registration["InitialLevel"] != 2
        || prior.own_registration["ClaimedLevelReward"] != previous
        || prior.own_registration["AccelerationConfirmed"] != true
    {
        return Err(StoreError::RevisionConflict);
    }
    // The stored member/row and the actual prior receipt were already
    // verified above. The fixed source label math is only a consistency
    // check on the two explicitly supported result tiers.
    let labels =
        dof100_domain::native_blade_song_level_reward_observation::observe_growth_reward_labels(
            2,
            i32::from(previous),
            i32::from(row.level),
        );
    if labels.reached_next != Some(i32::from(tier))
        || labels.remaining_next != Some(i32::from(tier))
    {
        return Err(StoreError::RevisionConflict);
    }
    let mut document = prior.document.document.clone().ok_or_else(invalid)?;
    let owner = &row.account_id;
    let next_id = u64::from(tier / 10 + 1);
    let deliveries = document["BladeSongDeliveries"]
        .as_object()
        .ok_or_else(invalid)?;
    let mails = document["Mails"].as_array().ok_or_else(invalid)?;
    let delivery_key = format!("{owner}/level/{tier}");
    if document["NextId"] != next_id
        || mails.len() != next_id as usize - 1
        || deliveries.len() != mails.len()
        || deliveries.get(&format!("{owner}/welcome")) != Some(&json!(""))
        || deliveries.contains_key(&delivery_key)
    {
        return Err(StoreError::RevisionConflict);
    }
    let last = mails.last().ok_or_else(invalid)?;
    let last_created = last["CreatedAt"].as_i64().ok_or_else(invalid)?;
    let last_expiry_base = last["ExpiresAt"]
        .as_i64()
        .ok_or_else(invalid)?
        .checked_sub(30 * 86_400)
        .ok_or_else(invalid)?;
    if last_created > now || last_expiry_base > now {
        return Err(StoreError::RevisionConflict);
    }
    let expires = now.checked_add(30 * 86_400).ok_or_else(invalid)?;
    let mail = json!({"Id":next_id,"ToCharId":row.id,"ToAccount":owner,
        "Sender":"成长加速作战！","Title":"成长加速作战！",
        "Body":"[成长加速作战！]活动奖励已送达， 请注意查收。",
        "Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":item,"Count":1,"Claimed":false}],
        "CreatedAt":now,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    document["Mails"]
        .as_array_mut()
        .ok_or_else(invalid)?
        .push(mail);
    document["BladeSongDeliveries"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(delivery_key, json!(""));
    document["NextId"] = json!(next_id + 1);
    let mut member = prior.own_registration.clone();
    member["Revision"] = json!(expected_revision + 1);
    member["ClaimedLevelReward"] = json!(tier);
    Ok((
        tier,
        JourneyDocument {
            revision: prior.document.revision.checked_add(1).ok_or_else(invalid)?,
            document: Some(document),
        },
        member,
    ))
}

impl NativeMysqlStore {
    pub(crate) fn commit_returned9503_reward(
        &self,
        opaque: &crate::game::acceleration9503_delivery::reward::RewardCurrent<'_>,
        request: &[u8],
        now: i64,
    ) -> Result<Known9503Reward, StoreError> {
        if request != [112, 1, 0, 0, 1, 0, 0, 0] || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let paid = opaque.paid();
        let settled = opaque.settled();
        let initial = &settled.settled;
        if paid.entered_ticks != settled.entered_ticks
            || paid.paid.world_revision.checked_add(1) != Some(initial.world_revision)
            || next_role::next_clear_candidate(&paid.paid.row)?.as_ref() != Some(&initial.row)
        {
            return Err(StoreError::RevisionConflict);
        }
        let receipt = opaque.claimed();
        let prior = if let Some(claimed) = receipt {
            if claimed.tier != 10
                || claimed.claimed.row != initial.row
                || initial.world_revision.checked_add(1) != Some(claimed.claimed.world_revision)
                || initial.document.revision.checked_add(1)
                    != Some(claimed.claimed.document.revision)
            {
                return Err(StoreError::RevisionConflict);
            }
            &claimed.claimed
        } else {
            initial
        };
        let (tier, document, member) = next_images(prior, receipt, now)?;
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
            Ok(Known9503Reward {
                snapshot,
                witness: Verified9503Reward {
                    claimed: expected,
                    tier,
                },
            })
        })();
        let known = match result {
            Ok(value) => value,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(known)
    }

    pub(crate) fn verify_returned9503_reward(
        &self,
        receipt: &Verified9503Reward,
    ) -> Result<bool, StoreError> {
        let prior = &receipt.claimed;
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
                &prior.row.account_id,
                prior.world_revision,
                &prior.world_digest,
            )?;
            Ok(exact_known_row(
                &mut tx,
                prior,
                &prior.row,
                prior.world_revision,
                &complement,
            )? == *prior)
        })();
        tx.rollback()
            .map_err(|_| StoreError::CommitOutcomeUnknown)?;
        result
    }
}
