//! Shared descriptive projection of a complete closed native roster.
//! Public rows are data, not authority; only sealed repository receipts attest to actual publication.
use dof100_domain::{
    AccountId, NATIVE_ROSTER_CAPACITY, NativeRealmKey, NativeRosterError,
    native_encoded_name::VerifiedNativeNameProfile, native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::starter_equipment_metadata,
};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeLiveRosterRow {
    pub identity: NativePinnedRosterMember,
    pub role_revision: u64,
    pub level: u8,
    pub grow: u8,
    /// Actual currently worn actor slots in strictly increasing actor order, not birth equipment.
    pub worn: Vec<(u8, u32)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeLiveRosterSnapshot {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub profile: VerifiedNativeNameProfile,
    pub world_revision: u64,
    pub roster_revision: u64,
    pub configured_slots: u8,
    pub rows: Vec<NativeLiveRosterRow>,
}

impl NativeLiveRosterSnapshot {
    /// Closed native starter-only, ordinary Lv1/Lv2 scope, not a general legacy roster validator.
    /// Structural validation cannot attest that these descriptive rows came from a database.
    pub fn validate(&self) -> Result<(), NativeRosterError> {
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        if self.configured_slots > NATIVE_ROSTER_CAPACITY
            || self.rows.len() > usize::from(NATIVE_ROSTER_CAPACITY)
            || self
                .rows
                .windows(2)
                .any(|w| w[0].identity.slot >= w[1].identity.slot)
        {
            return Err(NativeRosterError::InvalidRoster);
        }
        for row in &self.rows {
            let identity = &row.identity;
            if identity.realm != self.realm
                || identity.owner != self.owner
                || identity.name.profile() != self.profile
                || !(1..=12).contains(&identity.name.raw().len())
                || identity.slot >= NATIVE_ROSTER_CAPACITY
                || identity.id.get() > u64::from(u16::MAX)
                || !ids.insert(identity.id)
                || !names.insert(identity.name.comparison_key())
                || row.grow != identity.birth_career.branch()
                || !matches!(row.level, 1 | 2)
                || row.worn.len() > 6
                || row.worn.windows(2).any(|w| w[0].0 >= w[1].0)
            {
                return Err(NativeRosterError::InvalidRoster);
            }
            for &(actor, template) in &row.worn {
                if starter_equipment_metadata(template)
                    .is_none_or(|metadata| metadata.slot.actor_slot() != actor)
                {
                    return Err(NativeRosterError::InvalidRoster);
                }
            }
        }
        Ok(())
    }
}
