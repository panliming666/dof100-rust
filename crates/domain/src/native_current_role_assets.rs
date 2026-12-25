//! Descriptive ordinary current-role asset values and structural invariants.
//! Not a persistence authority, migration, asset acquisition or mutation API.
use crate::{AccountId, CharacterId, NativeRealmKey, native_shared_materials::SharedMaterialKind};
use std::{collections::BTreeSet, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeAssetScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub role: CharacterId,
    pub role_revision: u64,
    /// Independently versions gear/bag changes, not every role/gold update.
    pub asset_revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum NativeAssetPosition {
    Bag(u16),
    /// Native internal slot, not actor/wire slot.
    Worn(u8),
}

impl NativeAssetPosition {
    pub fn canonical_key(self) -> u32 {
        match self {
            Self::Bag(slot) => u32::from(slot),
            Self::Worn(slot) => 65536 + u32::from(slot),
        }
    }
}

/// Raw source absence differs from an unread, unsupported or ambiguous
/// record. In particular, absence is not a fabricated numeric durability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NativeObservedValue<T> {
    Unknown,
    KnownAbsent,
    Recorded(T),
}

impl<T> NativeObservedValue<T> {
    fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown)
    }
}

/// Unsupported records are not normalized or dropped by this pure value.
/// No raw legacy import/restore is offered; a caller still retains its
/// original complete source document and cannot write this back instead.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeRecordPresence {
    Unknown,
    KnownAbsent,
    PresentUnsupported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeStackTab {
    Consumable,
    Material,
    Quest,
    Profession,
    Emblem,
}

impl NativeStackTab {
    fn allows(self, slot: u16, expansion: u8) -> bool {
        if self == Self::Consumable && (3..=8).contains(&slot) {
            return true;
        }
        let start = match self {
            Self::Consumable => 65,
            Self::Material => 121,
            Self::Quest => 177,
            Self::Profession => 233,
            Self::Emblem => return (289..=344).contains(&slot),
        };
        (start..=start + 31 + u16::from(expansion)).contains(&slot)
    }

    fn allows_any(slot: u16, expansion: u8) -> bool {
        [
            Self::Consumable,
            Self::Material,
            Self::Quest,
            Self::Profession,
            Self::Emblem,
        ]
        .into_iter()
        .any(|tab| tab.allows(slot, expansion))
    }
}

/// Observed source catalog classification/cap, not a catalog lookup or a
/// caller-provided assertion of legal gameplay. Unknown remains unknown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeCurrentStackMetadata {
    Unknown,
    Known {
        tab: NativeStackTab,
        maximum: u32,
        separate_copies: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCurrentStack {
    pub slot: u16,
    pub item: u32,
    pub quantity: u32,
    pub metadata: NativeCurrentStackMetadata,
    /// Exact current plain quantity observation, no expiry/other record.
    pub other_records: NativeRecordPresence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeCurrentGearMetadata {
    Unknown,
    Known {
        minimum_level: u8,
        rarity: u8,
        native_part: u8,
        maximum_durability: u16,
        /// Only an explicit current source observation; never infer
        /// offhand eligibility from a template's ordinary weapon part.
        offhand_allowed: Option<bool>,
    },
}

/// Original unsealed per-slot arrays have 1..=3 entries of bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeCurrentSealRoll {
    pub id: u8,
    pub w1: u8,
    pub w2: u8,
}

/// Known complete *plain* ordinary craft record (Type0, Value0 and every
/// other source field explicitly proven default). Non-plain/unknown craft
/// cannot be represented as this record; retain its original source instead.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativePlainEquipmentCraft {
    pub item: u32,
    pub upgrade: u8,
    pub forge: u8,
    pub reinforce11: u32,
    pub reinforce12: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCurrentGearAttributes {
    pub durability: NativeObservedValue<u16>,
    pub unsealed: NativeObservedValue<Vec<NativeCurrentSealRoll>>,
    pub craft: NativeObservedValue<NativePlainEquipmentCraft>,
    pub change_ability: NativeRecordPresence,
    /// All remaining original slot records (e.g. expiry/fusion data) must
    /// be known absent for a complete plain closed representation.
    pub other_records: NativeRecordPresence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCurrentGearInstance {
    pub local_id: NonZeroU64,
    pub item: u32,
    /// Original ordinary equipment copies are independent one-item rows.
    pub quantity: u8,
    pub position: NativeAssetPosition,
    pub metadata: NativeCurrentGearMetadata,
    pub attributes: NativeCurrentGearAttributes,
}

/// Distinct original lock maps observed at a canonical position. This
/// describes present locks, not legacy raw lock-record normalization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeCurrentSlotLock {
    pub position: NativeAssetPosition,
    pub inventory_lock: bool,
    pub sort_lock: bool,
    pub equipment_lock: bool,
}

/// Complete physical current native ordinary role observation. Unsupported
/// bags (pet/avatar/cargo/etc.) are outside this shape, never synthesized.
/// The existing shared account pool is not a member or a mirrored row.
pub struct NativeCurrentAssetObservation<'a> {
    pub scope: NativeAssetScope,
    pub complete_main_and_worn: bool,
    pub complete_position_locks: bool,
    pub gold: Option<u64>,
    pub bag_expansion: u8,
    pub next_instance: NonZeroU64,
    pub stacks: &'a [NativeCurrentStack],
    pub gear: &'a [NativeCurrentGearInstance],
    pub locks: &'a [NativeCurrentSlotLock],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeCurrentAssetError {
    IncompleteObservation,
    InvalidGold,
    InvalidExpansion,
    InvalidItem,
    InvalidQuantity,
    SharedMaterialForbidden,
    InvalidPosition,
    DuplicatePosition,
    DuplicateIdentity,
    InvalidNextIdentity,
    InvalidMetadata,
    InvalidDurability,
    InvalidAttribute,
    DuplicateLock,
    InvalidLock,
}

/// One immutable validated descriptive role value. No split role-gold
/// record, separate live worn collection, or independent shared pool is
/// created. Future actual event codecs must still prove source provenance,
/// monotonic allocation, revisions and the whole authoritative replacement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCurrentRoleAssets {
    scope: NativeAssetScope,
    gold: u32,
    bag_expansion: u8,
    next_instance: NonZeroU64,
    stacks: Vec<NativeCurrentStack>,
    gear: Vec<NativeCurrentGearInstance>,
    locks: Vec<NativeCurrentSlotLock>,
}

fn gear_bag(slot: u16, expansion: u8) -> bool {
    (3..=40 + u16::from(expansion)).contains(&slot)
}

fn ordinary_worn(slot: u8) -> bool {
    (11..=23).contains(&slot) || slot == 25
}

fn ordinary_position(position: NativeAssetPosition, expansion: u8) -> bool {
    match position {
        NativeAssetPosition::Bag(slot) => {
            gear_bag(slot, expansion) || NativeStackTab::allows_any(slot, expansion)
        }
        NativeAssetPosition::Worn(slot) => ordinary_worn(slot),
    }
}

fn validate_nonshared(
    item: u32,
    position: NativeAssetPosition,
) -> Result<(), NativeCurrentAssetError> {
    use NativeCurrentAssetError as E;
    if item == 0 || item == u32::MAX || item == 1 {
        return Err(E::InvalidItem);
    }
    if SharedMaterialKind::from_item(item).is_some()
        || matches!(position, NativeAssetPosition::Bag(slot) if SharedMaterialKind::from_slot(slot).is_some())
    {
        return Err(E::SharedMaterialForbidden);
    }
    Ok(())
}

fn validate_gear(
    row: &NativeCurrentGearInstance,
    expansion: u8,
) -> Result<(), NativeCurrentAssetError> {
    use NativeCurrentAssetError as E;
    validate_nonshared(row.item, row.position)?;
    if row.quantity != 1 {
        return Err(E::InvalidQuantity);
    }
    match row.position {
        NativeAssetPosition::Bag(slot) if gear_bag(slot, expansion) => {}
        NativeAssetPosition::Worn(slot) if ordinary_worn(slot) => {}
        _ => return Err(E::InvalidPosition),
    }
    if let NativeCurrentGearMetadata::Known {
        minimum_level,
        rarity,
        native_part,
        maximum_durability,
        offhand_allowed,
    } = row.metadata
    {
        if !(1..=100).contains(&minimum_level)
            || rarity > 7
            || !(11..=23).contains(&native_part)
            || (native_part != 11 && offhand_allowed == Some(true))
        {
            return Err(E::InvalidMetadata);
        }
        if let NativeAssetPosition::Worn(slot) = row.position {
            if (slot == 25 && !(native_part == 11 && offhand_allowed == Some(true)))
                || (slot != 25 && slot != native_part)
            {
                return Err(E::InvalidPosition);
            }
        }
        if let NativeObservedValue::Recorded(value) = row.attributes.durability {
            if value > maximum_durability {
                return Err(E::InvalidDurability);
            }
        }
    }
    if let NativeObservedValue::Recorded(ref rolls) = row.attributes.unsealed {
        if !(1..=3).contains(&rolls.len()) {
            return Err(E::InvalidAttribute);
        }
    }
    if let NativeObservedValue::Recorded(craft) = row.attributes.craft {
        if craft.item != row.item
            || craft.upgrade > 31
            || craft.forge > 8
            || craft.reinforce11 > 100000
            || craft.reinforce12 > 100000
        {
            return Err(E::InvalidAttribute);
        }
    }
    Ok(())
}

impl NativeCurrentRoleAssets {
    /// Structural validation only, not an import, grant, permission,
    /// proof of equipment eligibility or authority to publish this value.
    pub fn from_observation(
        observed: &NativeCurrentAssetObservation<'_>,
    ) -> Result<Self, NativeCurrentAssetError> {
        use NativeCurrentAssetError as E;
        if !observed.complete_main_and_worn || !observed.complete_position_locks {
            return Err(E::IncompleteObservation);
        }
        let gold = observed
            .gold
            .and_then(|raw| u32::try_from(raw).ok())
            .filter(|&value| value <= i32::MAX as u32)
            .ok_or(E::InvalidGold)?;
        let expansion = observed.bag_expansion;
        if !matches!(expansion, 0 | 8 | 16 | 24) {
            return Err(E::InvalidExpansion);
        }
        let mut positions = BTreeSet::new();
        for row in observed.stacks {
            let position = NativeAssetPosition::Bag(row.slot);
            validate_nonshared(row.item, position)?;
            if !(1..=i32::MAX as u32).contains(&row.quantity) {
                return Err(E::InvalidQuantity);
            }
            if !NativeStackTab::allows_any(row.slot, expansion) {
                return Err(E::InvalidPosition);
            }
            if let NativeCurrentStackMetadata::Known {
                tab,
                maximum,
                separate_copies,
            } = row.metadata
            {
                if !tab.allows(row.slot, expansion) {
                    return Err(E::InvalidPosition);
                }
                if !(1..=i32::MAX as u32).contains(&maximum)
                    || row.quantity > maximum
                    || (separate_copies && row.quantity != 1)
                {
                    return Err(E::InvalidQuantity);
                }
            }
            if !positions.insert(position) {
                return Err(E::DuplicatePosition);
            }
        }
        let mut identities = BTreeSet::new();
        for row in observed.gear {
            validate_gear(row, expansion)?;
            if !positions.insert(row.position) {
                return Err(E::DuplicatePosition);
            }
            if !identities.insert(row.local_id) {
                return Err(E::DuplicateIdentity);
            }
            if row.local_id >= observed.next_instance {
                return Err(E::InvalidNextIdentity);
            }
        }
        let mut lock_positions = BTreeSet::new();
        for lock in observed.locks {
            if matches!(lock.position, NativeAssetPosition::Bag(slot) if SharedMaterialKind::from_slot(slot).is_some())
            {
                return Err(E::SharedMaterialForbidden);
            }
            if !ordinary_position(lock.position, expansion)
                || !(lock.inventory_lock || lock.sort_lock || lock.equipment_lock)
            {
                return Err(E::InvalidLock);
            }
            if !lock_positions.insert(lock.position) {
                return Err(E::DuplicateLock);
            }
        }
        let mut stacks = observed.stacks.to_vec();
        stacks.sort_unstable_by_key(|row| row.slot);
        let mut gear = observed.gear.to_vec();
        gear.sort_unstable_by_key(|row| row.local_id);
        let mut locks = observed.locks.to_vec();
        locks.sort_unstable_by_key(|row| row.position);
        Ok(Self {
            scope: observed.scope,
            gold,
            bag_expansion: expansion,
            next_instance: observed.next_instance,
            stacks,
            gear,
            locks,
        })
    }

    pub fn scope(&self) -> NativeAssetScope {
        self.scope
    }

    pub fn gold(&self) -> u32 {
        self.gold
    }

    pub fn bag_expansion(&self) -> u8 {
        self.bag_expansion
    }

    pub fn next_instance(&self) -> NonZeroU64 {
        self.next_instance
    }

    pub fn stacks(&self) -> &[NativeCurrentStack] {
        &self.stacks
    }

    pub fn gear(&self) -> &[NativeCurrentGearInstance] {
        &self.gear
    }

    pub fn locks(&self) -> &[NativeCurrentSlotLock] {
        &self.locks
    }

    pub fn locked(&self, position: NativeAssetPosition) -> bool {
        self.locks.iter().any(|row| row.position == position)
    }

    /// Descriptive completeness of this narrow plain ordinary shape.
    /// False never licenses guessing/ignoring unknown data. True is not a
    /// proof of actual ownership, original eligibility or a valid mutation.
    pub fn all_closed_fields_known(&self) -> bool {
        self.stacks.iter().all(|row| {
            matches!(row.metadata, NativeCurrentStackMetadata::Known { .. })
                && row.other_records == NativeRecordPresence::KnownAbsent
        }) && self.gear.iter().all(|row| {
            matches!(row.metadata, NativeCurrentGearMetadata::Known { .. })
                && row.attributes.durability.is_known()
                && row.attributes.unsealed.is_known()
                && row.attributes.craft.is_known()
                && row.attributes.change_ability == NativeRecordPresence::KnownAbsent
                && row.attributes.other_records == NativeRecordPresence::KnownAbsent
        })
    }
}
