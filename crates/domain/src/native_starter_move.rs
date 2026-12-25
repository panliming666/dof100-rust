//! Pure original Lv1 starter-equipment move subset; no persisted role or wire.
use crate::{
    AccountId, CharacterId, ItemId,
    native_birth_item_ledger::{
        BirthEquipmentInstance, BirthEquipmentPosition as Position, BirthItemLedgerError,
        NativeBirthItemLedger,
    },
    native_dgn3_starter_wear::{
        NativeDgn3WearError, NativeDgn3WearObservation, NativeDgn3WearPlan, NativeDgn3WearRequest,
        plan_native_dgn3_starter_wear,
    },
    native_fresh_role::NativeFreshRoleProfile,
    native_starter_equipment::{StarterWearSlot, starter_equipment_metadata},
};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterMoveScope {
    pub owner: AccountId,
    pub character: CharacterId,
    /// Internal synthetic state revision, not the native wire sequence.
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterMoveTarget {
    AutoBag,
    EmptyBag(u16),
    AutoWear,
    EmptyActor(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterMoveRequest {
    /// Only from a trusted current selected-role observation, not client identity.
    pub scope: StarterMoveScope,
    pub local_id: NonZeroU64,
    pub item: ItemId,
    pub source: Position,
    pub target: StarterMoveTarget,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterMoveError {
    Birth(BirthItemLedgerError),
    WrongRole,
    Stale,
    MissingInstance,
    IdentityChanged,
    UnsupportedRoute,
    IllegalBagSlot,
    WrongActorSlot,
    OccupiedDestination,
    Locked,
    NoFreeSlot,
    InvalidMetadata,
    Ineligible,
    RevisionOverflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterMoveReceipt {
    pub before: StarterMoveScope,
    pub after: StarterMoveScope,
    pub local_id: NonZeroU64,
    pub from: Position,
    pub to: Position,
}

/// This new state machine is derived only from a complete fresh profile and
/// its verified birth ledger. It is not a restoration or migration API.
/// All positions/attributes remain in one role-local instance collection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeStarterMoveState {
    scope: StarterMoveScope,
    profile: NativeFreshRoleProfile,
    instances: [BirthEquipmentInstance; 6],
    next_instance: NonZeroU64,
    empty_locks: Vec<Position>,
}

impl NativeStarterMoveState {
    /// Caller must be the trusted owner of a synthetic, independently selected
    /// role. No identity allocation, authentication or actual role creation.
    pub fn from_birth(
        scope: StarterMoveScope,
        profile: &NativeFreshRoleProfile,
        ledger: &NativeBirthItemLedger,
    ) -> Result<Self, StarterMoveError> {
        ledger
            .validate_fresh_against(profile.starter_equipment())
            .map_err(StarterMoveError::Birth)?;
        Ok(Self {
            scope,
            profile: profile.clone(),
            instances: *ledger.instances(),
            next_instance: ledger.next_instance(),
            empty_locks: ledger.empty_position_locks().to_vec(),
        })
    }

    pub fn scope(&self) -> StarterMoveScope {
        self.scope
    }

    pub fn instances(&self) -> &[BirthEquipmentInstance; 6] {
        &self.instances
    }

    pub fn next_instance(&self) -> NonZeroU64 {
        self.next_instance
    }

    /// Staged, closed-domain wear candidate for the existing six current
    /// starter instances. The caller owns the authoritative role revision,
    /// first-death ledger, actual RNG observation and eventual persistence.
    /// Never apply a caller-supplied durability replacement or old plan.
    pub fn apply_dgn3_first_wear(
        &mut self,
        request: NativeDgn3WearRequest,
    ) -> Result<NativeDgn3WearPlan, NativeDgn3WearError> {
        use NativeDgn3WearError as E;
        if request.scope.assets != self.scope {
            return Err(E::WrongScope);
        }
        let plan = plan_native_dgn3_starter_wear(
            &NativeDgn3WearObservation {
                scope: request.scope,
                profile: &self.profile,
                complete_starter_only: true,
                instances: &self.instances,
            },
            request,
        )?;
        if plan.changes.is_empty() {
            return Ok(plan);
        }
        let revision = self
            .scope
            .revision
            .checked_add(1)
            .ok_or(E::RevisionOverflow)?;
        let mut next = self.instances;
        for change in &plan.changes {
            let row = next
                .iter_mut()
                .find(|row| **row == change.before)
                .ok_or(E::InvalidInstance)?;
            row.current_durability = change.after_durability;
        }
        // One revision per nonempty batch. Preserve position, local ID,
        // item, attributes, locks, quantity, allocation and all other rows.
        self.instances = next;
        self.scope.revision = revision;
        Ok(plan)
    }

    fn occupied(&self, position: Position) -> bool {
        self.instances.iter().any(|row| row.position == position)
    }

    fn locked(&self, position: Position) -> bool {
        self.empty_locks.contains(&position)
            || self
                .instances
                .iter()
                .any(|row| row.position == position && row.locked)
    }

    /// Only one starter instance moving into an empty destination. Explicitly
    /// excludes replacement by arbitrary items, legacy attributes and expansion.
    /// Successful transition changes only position and synthetic revision.
    pub fn apply(
        &mut self,
        request: StarterMoveRequest,
    ) -> Result<StarterMoveReceipt, StarterMoveError> {
        use StarterMoveError as E;
        if request.scope.owner != self.scope.owner
            || request.scope.character != self.scope.character
        {
            return Err(E::WrongRole);
        }
        if request.scope.revision != self.scope.revision {
            return Err(E::Stale);
        }
        let idx = self
            .instances
            .iter()
            .position(|row| row.local_id == request.local_id)
            .ok_or(E::MissingInstance)?;
        let row = self.instances[idx];
        if row.item != request.item || row.position != request.source {
            return Err(E::IdentityChanged);
        }
        if self.locked(row.position) {
            return Err(E::Locked);
        }
        let template = u32::try_from(row.item.get()).map_err(|_| E::InvalidMetadata)?;
        let metadata = starter_equipment_metadata(template).ok_or(E::InvalidMetadata)?;
        if row.quantity != 1 || row.current_durability > metadata.max_durability {
            return Err(E::InvalidMetadata);
        }
        let destination = match (row.position, request.target) {
            (Position::Worn(slot), StarterMoveTarget::AutoBag) if slot == metadata.slot => (9..=40)
                .map(Position::Bag)
                .find(|p| !self.occupied(*p) && !self.locked(*p))
                .ok_or(E::NoFreeSlot)?,
            (Position::Worn(slot), StarterMoveTarget::EmptyBag(bag)) if slot == metadata.slot => {
                if !(3..=40).contains(&bag) {
                    return Err(E::IllegalBagSlot);
                }
                Position::Bag(bag)
            }
            (
                Position::Bag(bag),
                target @ (StarterMoveTarget::AutoWear | StarterMoveTarget::EmptyActor(_)),
            ) => {
                if !(3..=40).contains(&bag) {
                    return Err(E::IllegalBagSlot);
                }
                if let StarterMoveTarget::EmptyActor(actor) = target {
                    if actor != metadata.slot.actor_slot() {
                        return Err(E::WrongActorSlot);
                    }
                }
                let career = self.profile.career();
                if career.level() < metadata.minimum_level {
                    return Err(E::Ineligible);
                }
                if metadata.slot == StarterWearSlot::Weapon {
                    let rule = metadata.weapon_rule.ok_or(E::InvalidMetadata)?;
                    if !rule.allows_job(career.job()) {
                        return Err(E::Ineligible);
                    }
                    if rule.light_skill_required {
                        let required = match career.job() {
                            0 | 9 => 33,
                            11 => 95,
                            _ => return Err(E::Ineligible),
                        };
                        if !career
                            .skills()
                            .iter()
                            .any(|skill| skill.id == required && skill.rank > 0)
                        {
                            return Err(E::Ineligible);
                        }
                    }
                }
                Position::Worn(metadata.slot)
            }
            _ => return Err(E::UnsupportedRoute),
        };
        if self.locked(destination) {
            return Err(E::Locked);
        }
        if self.occupied(destination) {
            return Err(E::OccupiedDestination);
        }
        let next = self
            .scope
            .revision
            .checked_add(1)
            .ok_or(E::RevisionOverflow)?;
        let before = self.scope;
        self.instances[idx].position = destination;
        self.scope.revision = next;
        Ok(StarterMoveReceipt {
            before,
            after: self.scope,
            local_id: row.local_id,
            from: row.position,
            to: destination,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_fresh_role::plan_native_fresh_role;

    fn state(revision: u64) -> NativeStarterMoveState {
        let profile = plan_native_fresh_role(0, 1, 0).unwrap();
        let ledger = NativeBirthItemLedger::from_starter(profile.starter_equipment()).unwrap();
        NativeStarterMoveState::from_birth(
            StarterMoveScope {
                owner: AccountId::new(1).unwrap(),
                character: CharacterId::new(2).unwrap(),
                revision,
            },
            &profile,
            &ledger,
        )
        .unwrap()
    }

    fn request(state: &NativeStarterMoveState, target: StarterMoveTarget) -> StarterMoveRequest {
        let row = state.instances[0];
        StarterMoveRequest {
            scope: state.scope,
            local_id: row.local_id,
            item: row.item,
            source: row.position,
            target,
        }
    }

    #[test]
    fn known_zero_durability_is_retained_and_locks_do_not_mutate_state() {
        let mut s = state(7);
        // Private synthetic current-state fixture; not a public restore API.
        s.instances[0].current_durability = 0;
        s.instances[0].locked = true;
        let r = request(&s, StarterMoveTarget::AutoBag);
        let before = s.clone();
        assert_eq!(s.apply(r), Err(StarterMoveError::Locked));
        assert_eq!(s, before);
        s.instances[0].locked = false;
        s.empty_locks.push(Position::Bag(9));
        assert_eq!(
            s.apply(request(&s, StarterMoveTarget::AutoBag)).unwrap().to,
            Position::Bag(10)
        );
        assert_eq!(s.instances[0].current_durability, 0);
        s.empty_locks.push(Position::Worn(StarterWearSlot::Weapon));
        let r = request(&s, StarterMoveTarget::AutoWear);
        let before = s.clone();
        assert_eq!(s.apply(r), Err(StarterMoveError::Locked));
        assert_eq!(s, before);
        let _ = s.empty_locks.pop();
        s.apply(r).unwrap();
        assert_eq!(s.instances[0].current_durability, 0);
        assert_eq!(s.next_instance.get(), 7);
    }

    #[test]
    fn full_locked_auto_range_and_revision_overflow_are_atomic() {
        let mut s = state(3);
        s.empty_locks.extend((9..=40).map(Position::Bag));
        let before = s.clone();
        assert_eq!(
            s.apply(request(&s, StarterMoveTarget::AutoBag)),
            Err(StarterMoveError::NoFreeSlot)
        );
        assert_eq!(s, before);
        let mut s = state(u64::MAX);
        let before = s.clone();
        assert_eq!(
            s.apply(request(&s, StarterMoveTarget::AutoBag)),
            Err(StarterMoveError::RevisionOverflow)
        );
        assert_eq!(s, before);
    }
}
