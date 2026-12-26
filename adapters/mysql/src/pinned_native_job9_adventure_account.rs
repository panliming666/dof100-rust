//! Synthetic schema20 same-owner AdventureAccount read only.
//! No account initialization, actual user data, receipt or award.
use super::super::super::LockedRealm;
use super::*;
use dof100_domain::{
    NativeRealmKey,
    native_adventure_gain_gold::AdventureChallengeScope,
    native_adventure_progress::{AdventureProgressScope, ObservedAdventureMember},
};
use dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection;
use dof100_storage::{
    native_adventure_account_codec::{NativeAdventureAccountCodec, ValidatedAdventureAccount},
    native_adventure_account_progress::{
        AdventureAccountProgressReadScope, CompleteAdventureRosterRead,
        ObservedAdventureAccountProgress, project_observed_adventure_account_progress,
    },
};
use mysql::{Transaction, prelude::Queryable};
use std::num::NonZeroU64;

/// Must be invoked inside the existing realm→account+roster read
/// transaction. SQL NULL does not mean a normalized initial account;
/// a truncated/noncanonical payload, missing field or half pair is rejected.
pub(in super::super) fn read_existing_adventure_account(
    tx: &mut Transaction<'_>,
    state: &LockedRealm<CurrentJob9Payload>,
    realm: NativeRealmKey,
    owner: AccountId,
    rules_generation: NonZeroU64,
) -> Result<ValidatedAdventureAccount, E> {
    // Require the same current owner roster already inside the locked state.
    let observed = state.observe(realm, owner)?;
    if observed.realm != realm || observed.owner != owner {
        return Err(E::InvalidRecord);
    }
    let (revision, bytes): (Option<u64>, Option<Vec<u8>>) = tx.exec_first_opt(
        "SELECT adventure_revision, CASE WHEN OCTET_LENGTH(adventure_payload) BETWEEN 1 AND 131072 THEN adventure_payload ELSE NULL END FROM pinned_skill_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
        (realm.get(), owner.get()),
    ).map_err(|_| E::Unavailable)?.ok_or(E::UnknownAccount)?.map_err(|_| E::InvalidRecord)?;
    let (revision, bytes) = match (revision, bytes) {
        (Some(revision), Some(bytes)) => (revision, bytes),
        _ => return Err(E::InvalidRecord),
    };
    NativeAdventureAccountCodec::new(rules_generation)
        .decode(
            &bytes,
            AdventureChallengeScope {
                realm,
                owner,
                revision,
            },
        )
        .map_err(|_| E::InvalidRecord)
}

/// Same locked, complete owner roster; use actual current cumulative XP
/// from each decoded row, not the Lv1/Lv2 public roster display or a
/// role-level approximation. Selection generation here describes the
/// supplied synthetic in-process scope, not a real authenticated selection.
pub(in super::super) fn project_existing_adventure_progress(
    account: &ValidatedAdventureAccount,
    state: &LockedRealm<CurrentJob9Payload>,
    selection: NativePinnedLiveSelection,
    selection_generation: NonZeroU64,
    rules_generation: NonZeroU64,
) -> Result<ObservedAdventureAccountProgress, E> {
    let NativePinnedLiveSelection {
        realm,
        owner,
        character: selected_role,
        expected_role_revision,
    } = selection;
    if account.scope().realm != realm || account.scope().owner != owner {
        return Err(E::InvalidRecord);
    }
    let observed = state.observe(realm, owner)?;
    if observed.realm != realm
        || observed.owner != owner
        || observed.roster.len() != state.caller_roles.len()
    {
        return Err(E::InvalidRecord);
    }
    let scope = AdventureProgressScope {
        realm,
        owner,
        world_revision: observed.world_revision,
        roster_revision: observed.roster_revision,
        account_revision: account.scope().revision,
    };
    let mut rows = Vec::with_capacity(observed.roster.len());
    for identity in &observed.roster {
        let current = state
            .caller_roles
            .get(&identity.id)
            .ok_or(E::InvalidRecord)?;
        if current.identity() != identity || identity.realm != realm || identity.owner != owner {
            return Err(E::InvalidRecord);
        }
        rows.push(ObservedAdventureMember {
            scope,
            role: identity.id,
            role_revision: current.revision(),
            cumulative_experience: current.live_progression().total_exp(),
        });
    }
    let expected = AdventureAccountProgressReadScope {
        account: scope,
        rules_generation,
        role: selected_role,
        role_revision: expected_role_revision,
        selection_generation,
    };
    project_observed_adventure_account_progress(
        expected,
        account,
        CompleteAdventureRosterRead {
            scope: expected,
            complete: true,
            members: Some(&rows),
        },
    )
    .map_err(|_| E::InvalidRecord)
}
