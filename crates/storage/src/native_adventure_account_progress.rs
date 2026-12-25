//! Read-only bridge from one validated ordinary account observation and
//! a complete same-owner roster to the original Adventure Team projection.
//! Neither this bridge nor its selected-role scope proves actual selection.
use crate::native_adventure_account_codec::{
    AdventureAccountCodecError, ValidatedAdventureAccount,
};
use dof100_domain::{
    CharacterId,
    native_adventure_gain_gold::AdventureChallengeScope,
    native_adventure_progress::{
        AdventureProgressError, AdventureProgressScope, CompleteAdventureProgressObservation,
        ObservedAdventureMember, ProjectedAdventureProgress, project_adventure_progress,
    },
};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdventureAccountProgressReadScope {
    pub account: AdventureProgressScope,
    pub rules_generation: NonZeroU64,
    pub role: CharacterId,
    pub role_revision: u64,
    pub selection_generation: NonZeroU64,
}

#[derive(Clone, Copy, Debug)]
pub struct CompleteAdventureRosterRead<'a> {
    pub scope: AdventureAccountProgressReadScope,
    pub complete: bool,
    pub members: Option<&'a [ObservedAdventureMember]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdventureAccountProgressReadError {
    WrongScope,
    UnknownRoster,
    SelectedRoleMissing,
    StaleSelectedRole,
    Account(AdventureAccountCodecError),
    Projection(AdventureProgressError),
}

/// Source-scoped projection bytes are not prepared here; current packet
/// preparation remains separate from both domain and storage observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAdventureAccountProgress {
    scope: AdventureAccountProgressReadScope,
    progress: ProjectedAdventureProgress,
}
impl ObservedAdventureAccountProgress {
    pub fn scope(&self) -> AdventureAccountProgressReadScope {
        self.scope
    }
    pub fn progress(&self) -> &ProjectedAdventureProgress {
        &self.progress
    }
}

/// Use the only supplied complete observed account aggregate, and the
/// whole current same-owner roster. No caller-supplied mirror of the nine
/// account input fields can override the validated canonical account.
pub fn project_observed_adventure_account_progress(
    expected: AdventureAccountProgressReadScope,
    account: &ValidatedAdventureAccount,
    roster: CompleteAdventureRosterRead<'_>,
) -> Result<ObservedAdventureAccountProgress, AdventureAccountProgressReadError> {
    use AdventureAccountProgressReadError as E;
    let expected_account = AdventureChallengeScope {
        realm: expected.account.realm,
        owner: expected.account.owner,
        revision: expected.account.account_revision,
    };
    if account.scope() != expected_account || roster.scope != expected {
        return Err(E::WrongScope);
    }
    if !roster.complete {
        return Err(E::UnknownRoster);
    }
    let members = roster.members.ok_or(E::UnknownRoster)?;
    // Validate the selected observation and the whole scoped roster. No
    // membership deduplication, hidden role filtering or fabricated rows.
    let mut selected = false;
    for member in members {
        if member.scope != expected.account {
            return Err(E::WrongScope);
        }
        if member.role == expected.role {
            if member.role_revision != expected.role_revision {
                return Err(E::StaleSelectedRole);
            }
            selected = true;
        }
    }
    if !selected {
        return Err(E::SelectedRoleMissing);
    }
    // The sealed value already verified canonical bytes and nested scope.
    // Compare its rules generation; no second decode or provenance claim.
    if account.rules_generation() != expected.rules_generation {
        return Err(E::Account(AdventureAccountCodecError::WrongGeneration));
    }
    let progress = project_adventure_progress(
        expected.account,
        CompleteAdventureProgressObservation {
            scope: expected.account,
            account_fields_complete: true,
            service_period_normalized: true,
            account_fields: Some(account.progress()),
            roster_complete: true,
            members: Some(members),
        },
    )
    .map_err(E::Projection)?;
    Ok(ObservedAdventureAccountProgress {
        scope: expected,
        progress,
    })
}
