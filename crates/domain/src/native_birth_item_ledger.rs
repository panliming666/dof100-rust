//! Local, role-wide item identities for a verified fresh Lv1 equipment plan.
//! This is an independent birth ledger, never a legacy migration or a second
//! live counter next to the existing Character/NativeBagState.
use crate::{
    ItemId,
    native_starter_equipment::{
        FreshStarterAttributes, NativeStarterEquipmentPlan, StarterWearSlot,
    },
};
use std::{collections::BTreeSet, num::NonZeroU64};

/// Canonical positions, not raw actor-slot numbers or C19 wire fields.
/// Only Worn(11..16) is valid in a fresh birth ledger. Other variants let
/// future design distinguish a carried slot and the original title position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BirthEquipmentPosition {
    Worn(StarterWearSlot),
    Bag(u16),
    WornTitle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BirthEquipmentInstance {
    /// Role-local Rust identity; not an original client/template identifier.
    pub local_id: NonZeroU64,
    pub item: ItemId,
    pub position: BirthEquipmentPosition,
    pub quantity: u8,
    pub current_durability: u16,
    pub attributes: FreshStarterAttributes,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BirthItemLedgerError {
    CareerMismatch,
    InvalidPosition,
    DuplicatePosition,
    DuplicateInstance,
    NonCanonicalInstance,
    InstanceNotBelowNext,
    NonCanonicalCounter,
    InstanceOverflow,
    TemplateMismatch,
    InvalidQuantity,
    DurabilityMismatch,
    AttributeMismatch,
    UnexpectedLock,
}

/// Only constructible from the actual validated starter plan. Six individual
/// worn instances, no carried equipment/materials, no title and no locks at
/// birth. Nothing here attaches to or modifies an existing character.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeBirthItemLedger {
    job: u8,
    branch: u8,
    instances: [BirthEquipmentInstance; 6],
    next_instance: NonZeroU64,
}

impl NativeBirthItemLedger {
    /// Internal deterministic birth convention: allocate IDs 1..6, in
    /// canonical internal-slot order, and reserve next 7. These IDs do not
    /// occur in the original C# creation tuple and are deliberately local.
    pub fn from_starter(plan: &NativeStarterEquipmentPlan) -> Result<Self, BirthItemLedgerError> {
        use BirthItemLedgerError as E;
        let mut rows = Vec::with_capacity(6);
        let mut next = NonZeroU64::MIN;
        for row in plan.rows() {
            let item =
                ItemId::new(u64::from(row.metadata.template)).map_err(|_| E::TemplateMismatch)?;
            rows.push(BirthEquipmentInstance {
                local_id: next,
                item,
                position: BirthEquipmentPosition::Worn(row.metadata.slot),
                quantity: 1,
                current_durability: row.current_durability,
                attributes: row.attributes,
                locked: false,
            });
            next = next
                .get()
                .checked_add(1)
                .and_then(NonZeroU64::new)
                .ok_or(E::InstanceOverflow)?;
        }
        let ledger = Self {
            job: plan.job(),
            branch: plan.branch(),
            instances: rows.try_into().map_err(|_| E::InvalidPosition)?,
            next_instance: next,
        };
        ledger.validate_fresh_against(plan)?;
        Ok(ledger)
    }

    pub fn job(&self) -> u8 {
        self.job
    }

    pub fn branch(&self) -> u8 {
        self.branch
    }

    pub fn instances(&self) -> &[BirthEquipmentInstance; 6] {
        &self.instances
    }

    pub fn next_instance(&self) -> NonZeroU64 {
        self.next_instance
    }

    /// Explicitly separate the fresh carrying view from worn assets. No worn
    /// equipment contributes to the carried/aggregate-material inventory.
    pub fn carried_equipment(&self) -> impl Iterator<Item = &BirthEquipmentInstance> {
        self.instances
            .iter()
            .filter(|row| matches!(row.position, BirthEquipmentPosition::Bag(_)))
    }

    pub fn material_counts(&self) -> &[(ItemId, u64)] {
        &[]
    }

    /// Fresh verified title position is empty. Never use this to infer a
    /// missing legacy title record or an existing character's worn state.
    pub fn title(&self) -> Option<&BirthEquipmentInstance> {
        self.instances
            .iter()
            .find(|row| row.position == BirthEquipmentPosition::WornTitle)
    }

    /// Fresh known-empty bag/wear location locks (occupied row lock below is
    /// also explicitly false). No unknown legacy lock state is represented.
    pub fn empty_position_locks(&self) -> &[BirthEquipmentPosition] {
        &[]
    }

    /// Verify the full fresh ledger against the sealed native starter plan.
    /// There is no public unchecked constructor or generic restore/movement API.
    pub fn validate_fresh_against(
        &self,
        plan: &NativeStarterEquipmentPlan,
    ) -> Result<(), BirthItemLedgerError> {
        use BirthItemLedgerError as E;
        if self.job != plan.job() || self.branch != plan.branch() {
            return Err(E::CareerMismatch);
        }
        let mut ids = BTreeSet::new();
        let mut positions = BTreeSet::new();
        for (index, (instance, expected)) in self.instances.iter().zip(plan.rows()).enumerate() {
            let BirthEquipmentPosition::Worn(slot) = instance.position else {
                return Err(E::InvalidPosition);
            };
            if !positions.insert(slot.internal_slot()) {
                return Err(E::DuplicatePosition);
            }
            if slot != expected.metadata.slot {
                return Err(E::InvalidPosition);
            }
            if !ids.insert(instance.local_id) {
                return Err(E::DuplicateInstance);
            }
            if instance.local_id >= self.next_instance {
                return Err(E::InstanceNotBelowNext);
            }
            let expected_id = u64::try_from(index)
                .ok()
                .and_then(|n| n.checked_add(1))
                .ok_or(E::InstanceOverflow)?;
            if instance.local_id.get() != expected_id {
                return Err(E::NonCanonicalInstance);
            }
            if instance.item.get() != u64::from(expected.metadata.template) {
                return Err(E::TemplateMismatch);
            }
            if instance.quantity != 1 {
                return Err(E::InvalidQuantity);
            }
            if instance.current_durability != expected.current_durability
                || instance.current_durability != expected.metadata.max_durability
            {
                return Err(E::DurabilityMismatch);
            }
            if instance.attributes != expected.attributes {
                return Err(E::AttributeMismatch);
            }
            if instance.locked {
                return Err(E::UnexpectedLock);
            }
        }
        let expected_next = u64::try_from(self.instances.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or(E::InstanceOverflow)?;
        if self.next_instance.get() != expected_next {
            return Err(E::NonCanonicalCounter);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_starter_equipment::plan_native_starter_equipment;

    #[test]
    fn internal_corruption_checks_do_not_offer_public_restore() {
        use BirthItemLedgerError as E;
        let plan = plan_native_starter_equipment(0, 0, 1, None).unwrap();
        let ledger = NativeBirthItemLedger::from_starter(&plan).unwrap();

        let mut wrong = ledger.clone();
        wrong.instances[1].local_id = wrong.instances[0].local_id;
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::DuplicateInstance)
        );
        let mut wrong = ledger.clone();
        wrong.instances[1].position = wrong.instances[0].position;
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::DuplicatePosition)
        );

        for position in [
            BirthEquipmentPosition::Bag(9),
            BirthEquipmentPosition::WornTitle,
        ] {
            let mut wrong = ledger.clone();
            wrong.instances[0].position = position;
            assert_eq!(wrong.validate_fresh_against(&plan), Err(E::InvalidPosition));
        }
        let mut wrong = ledger.clone();
        wrong.instances[1].item = ItemId::new(400330062).unwrap();
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::TemplateMismatch)
        );
        let mut wrong = ledger.clone();
        wrong.instances[0].quantity = 2;
        assert_eq!(wrong.validate_fresh_against(&plan), Err(E::InvalidQuantity));
        let mut wrong = ledger.clone();
        wrong.instances[0].current_durability -= 1;
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::DurabilityMismatch)
        );
        let mut wrong = ledger.clone();
        wrong.instances[0].locked = true;
        assert_eq!(wrong.validate_fresh_against(&plan), Err(E::UnexpectedLock));
        let mut wrong = ledger.clone();
        wrong.next_instance = NonZeroU64::new(6).unwrap();
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::InstanceNotBelowNext)
        );
        let mut wrong = ledger.clone();
        wrong.next_instance = NonZeroU64::MAX;
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::NonCanonicalCounter)
        );
        let mut wrong = ledger.clone();
        wrong.instances[0].local_id = NonZeroU64::new(6).unwrap();
        assert_eq!(
            wrong.validate_fresh_against(&plan),
            Err(E::NonCanonicalInstance)
        );
        assert_eq!(ledger.validate_fresh_against(&plan), Ok(()));
    }
}
