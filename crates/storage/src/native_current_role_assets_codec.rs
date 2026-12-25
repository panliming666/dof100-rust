//! NCA1 canonical descriptive current ordinary-role assets.
//! Not a role import, acquisition, mutation or transaction authority.
use crate::native_birth_codec::crc32;
use dof100_domain::native_current_role_assets::{
    NativeAssetPosition, NativeAssetScope, NativeCurrentAssetError, NativeCurrentAssetObservation,
    NativeCurrentGearAttributes, NativeCurrentGearInstance, NativeCurrentGearMetadata,
    NativeCurrentRoleAssets, NativeCurrentSealRoll, NativeCurrentSlotLock, NativeCurrentStack,
    NativeCurrentStackMetadata, NativeObservedValue, NativePlainEquipmentCraft,
    NativeRecordPresence, NativeStackTab,
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NCA1";
const VERSION: u16 = 1;
const HEADER: usize = 73;
// Five ordinary stack tabs, maximum expansion56 each, plus six quickslots.
// Gear bag62 incl. quickslots, plus fourteen original ordinary worn slots.
const MAX_STACKS: usize = 286;
const MAX_GEAR: usize = 76;
const MAX_POSITIONS: usize = 356;
pub const MAX_NATIVE_CURRENT_ROLE_ASSETS_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeCurrentRoleAssetsCodecError {
    TooLarge,
    Truncated,
    ChecksumMismatch,
    InvalidMagic,
    UnsupportedVersion,
    RulesMismatch,
    ScopeMismatch,
    InvalidTag,
    InvalidCount,
    InvalidValue,
    TrailingData,
    NonCanonical,
    Domain(NativeCurrentAssetError),
}

type E = NativeCurrentRoleAssetsCodecError;

impl From<NativeCurrentAssetError> for E {
    fn from(value: NativeCurrentAssetError) -> Self {
        Self::Domain(value)
    }
}

pub struct NativeCurrentRoleAssetsCodec {
    generation: NonZeroU64,
}

impl NativeCurrentRoleAssetsCodec {
    pub fn new(generation: NonZeroU64) -> Self {
        Self { generation }
    }

    pub fn encode(&self, assets: &NativeCurrentRoleAssets) -> Result<Vec<u8>, E> {
        let counts = (
            assets.stacks().len(),
            assets.gear().len(),
            assets.locks().len(),
        );
        validate_counts(counts)?;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        let scope = assets.scope();
        for value in scope_fields(scope) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&assets.gold().to_le_bytes());
        bytes.push(assets.bag_expansion());
        bytes.extend_from_slice(&assets.next_instance().get().to_le_bytes());
        for count in [counts.0, counts.1, counts.2] {
            bytes.extend_from_slice(
                &u16::try_from(count)
                    .map_err(|_| E::InvalidCount)?
                    .to_le_bytes(),
            );
        }
        for row in assets.stacks() {
            put_stack(&mut bytes, row);
        }
        for row in assets.gear() {
            put_gear(&mut bytes, row)?;
        }
        for row in assets.locks() {
            put_position(&mut bytes, row.position);
            bytes.push(
                u8::from(row.inventory_lock)
                    | (u8::from(row.sort_lock) << 1)
                    | (u8::from(row.equipment_lock) << 2),
            );
        }
        if bytes.len() > MAX_NATIVE_CURRENT_ROLE_ASSETS_BYTES - 4 {
            return Err(E::TooLarge);
        }
        let checksum = crc32(&bytes);
        bytes.extend_from_slice(&checksum.to_le_bytes());
        Ok(bytes)
    }

    /// The independently current caller must supply exact scope. An
    /// explicit Unknown/PresentUnsupported tag can roundtrip descriptively
    /// but never supplies an asset mutation proof or missing source data.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_scope: NativeAssetScope,
    ) -> Result<NativeCurrentRoleAssets, E> {
        if bytes.len() > MAX_NATIVE_CURRENT_ROLE_ASSETS_BYTES {
            return Err(E::TooLarge);
        }
        if bytes.len() < HEADER + 4 {
            return Err(E::Truncated);
        }
        let (body, checksum) = bytes.split_at(bytes.len() - 4);
        if crc32(body) != u32::from_le_bytes(checksum.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch);
        }
        let mut r = Reader(body);
        if r.take(4)? != MAGIC {
            return Err(E::InvalidMagic);
        }
        if r.u16()? != VERSION {
            return Err(E::UnsupportedVersion);
        }
        if r.u64()? != self.generation.get() {
            return Err(E::RulesMismatch);
        }
        for expected in scope_fields(expected_scope) {
            if r.u64()? != expected {
                return Err(E::ScopeMismatch);
            }
        }
        let gold = r.u32()?;
        let bag_expansion = r.byte()?;
        let next_instance = NonZeroU64::new(r.u64()?).ok_or(E::InvalidValue)?;
        let counts = (
            usize::from(r.u16()?),
            usize::from(r.u16()?),
            usize::from(r.u16()?),
        );
        // Never allocate using unchecked untrusted record counts.
        validate_counts(counts)?;
        let mut stacks = Vec::with_capacity(counts.0);
        let mut gear = Vec::with_capacity(counts.1);
        let mut locks = Vec::with_capacity(counts.2);
        for _ in 0..counts.0 {
            stacks.push(r.stack()?);
        }
        for _ in 0..counts.1 {
            gear.push(r.gear()?);
        }
        for _ in 0..counts.2 {
            let position = r.position()?;
            let flags = r.byte()?;
            if flags == 0 || flags > 7 {
                return Err(E::InvalidTag);
            }
            locks.push(NativeCurrentSlotLock {
                position,
                inventory_lock: flags & 1 != 0,
                sort_lock: flags & 2 != 0,
                equipment_lock: flags & 4 != 0,
            });
        }
        if !r.0.is_empty() {
            return Err(E::TrailingData);
        }
        let value = NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
            scope: expected_scope,
            complete_main_and_worn: true,
            complete_position_locks: true,
            gold: Some(u64::from(gold)),
            bag_expansion,
            next_instance,
            stacks: &stacks,
            gear: &gear,
            locks: &locks,
        })?;
        if self.encode(&value)?.as_slice() != bytes {
            return Err(E::NonCanonical);
        }
        Ok(value)
    }
}

fn scope_fields(scope: NativeAssetScope) -> [u64; 5] {
    [
        scope.realm.get(),
        scope.owner.get(),
        scope.role.get(),
        scope.role_revision,
        scope.asset_revision,
    ]
}

fn validate_counts((stacks, gear, locks): (usize, usize, usize)) -> Result<(), E> {
    if stacks > MAX_STACKS
        || gear > MAX_GEAR
        || stacks + gear > MAX_POSITIONS
        || locks > MAX_POSITIONS
    {
        return Err(E::InvalidCount);
    }
    Ok(())
}

fn put_position(bytes: &mut Vec<u8>, position: NativeAssetPosition) {
    let (tag, slot) = match position {
        NativeAssetPosition::Bag(slot) => (0, slot),
        NativeAssetPosition::Worn(slot) => (1, u16::from(slot)),
    };
    bytes.push(tag);
    bytes.extend_from_slice(&slot.to_le_bytes());
}

fn put_presence(bytes: &mut Vec<u8>, value: NativeRecordPresence) {
    bytes.push(match value {
        NativeRecordPresence::Unknown => 0,
        NativeRecordPresence::KnownAbsent => 1,
        NativeRecordPresence::PresentUnsupported => 2,
    });
}

fn put_observed<T>(
    bytes: &mut Vec<u8>,
    value: &NativeObservedValue<T>,
    record: impl FnOnce(&mut Vec<u8>, &T) -> Result<(), E>,
) -> Result<(), E> {
    match value {
        NativeObservedValue::Unknown => bytes.push(0),
        NativeObservedValue::KnownAbsent => bytes.push(1),
        NativeObservedValue::Recorded(recorded) => {
            bytes.push(2);
            record(bytes, recorded)?;
        }
    }
    Ok(())
}

fn put_stack(bytes: &mut Vec<u8>, row: &NativeCurrentStack) {
    bytes.extend_from_slice(&row.slot.to_le_bytes());
    bytes.extend_from_slice(&row.item.to_le_bytes());
    bytes.extend_from_slice(&row.quantity.to_le_bytes());
    match row.metadata {
        NativeCurrentStackMetadata::Unknown => bytes.push(0),
        NativeCurrentStackMetadata::Known {
            tab,
            maximum,
            separate_copies,
        } => {
            bytes.push(1);
            bytes.push(match tab {
                NativeStackTab::Consumable => 0,
                NativeStackTab::Material => 1,
                NativeStackTab::Quest => 2,
                NativeStackTab::Profession => 3,
                NativeStackTab::Emblem => 4,
            });
            bytes.extend_from_slice(&maximum.to_le_bytes());
            bytes.push(u8::from(separate_copies));
        }
    }
    put_presence(bytes, row.other_records);
}

fn put_gear(bytes: &mut Vec<u8>, row: &NativeCurrentGearInstance) -> Result<(), E> {
    bytes.extend_from_slice(&row.local_id.get().to_le_bytes());
    bytes.extend_from_slice(&row.item.to_le_bytes());
    bytes.push(row.quantity);
    put_position(bytes, row.position);
    match row.metadata {
        NativeCurrentGearMetadata::Unknown => bytes.push(0),
        NativeCurrentGearMetadata::Known {
            minimum_level,
            rarity,
            native_part,
            maximum_durability,
            offhand_allowed,
        } => {
            bytes.extend_from_slice(&[1, minimum_level, rarity, native_part]);
            bytes.extend_from_slice(&maximum_durability.to_le_bytes());
            bytes.push(match offhand_allowed {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            });
        }
    }
    let attr = &row.attributes;
    put_observed(bytes, &attr.durability, |bytes, value| {
        bytes.extend_from_slice(&value.to_le_bytes());
        Ok(())
    })?;
    put_observed(bytes, &attr.unsealed, |bytes, rolls| {
        if !(1..=3).contains(&rolls.len()) {
            return Err(E::InvalidCount);
        }
        bytes.push(u8::try_from(rolls.len()).map_err(|_| E::InvalidCount)?);
        for roll in rolls {
            bytes.extend_from_slice(&[roll.id, roll.w1, roll.w2]);
        }
        Ok(())
    })?;
    put_observed(bytes, &attr.craft, |bytes, record| {
        bytes.extend_from_slice(&record.item.to_le_bytes());
        bytes.extend_from_slice(&[record.upgrade, record.forge]);
        bytes.extend_from_slice(&record.reinforce11.to_le_bytes());
        bytes.extend_from_slice(&record.reinforce12.to_le_bytes());
        Ok(())
    })?;
    put_presence(bytes, attr.change_ability);
    put_presence(bytes, attr.other_records);
    Ok(())
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], E> {
        let (first, rest) = self.0.split_at_checked(length).ok_or(E::Truncated)?;
        self.0 = rest;
        Ok(first)
    }

    fn byte(&mut self) -> Result<u8, E> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, E> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| E::Truncated)?,
        ))
    }

    fn u32(&mut self) -> Result<u32, E> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| E::Truncated)?,
        ))
    }

    fn u64(&mut self) -> Result<u64, E> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| E::Truncated)?,
        ))
    }

    fn boolean(&mut self) -> Result<bool, E> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(E::InvalidTag),
        }
    }

    fn position(&mut self) -> Result<NativeAssetPosition, E> {
        let tag = self.byte()?;
        let slot = self.u16()?;
        match tag {
            0 => Ok(NativeAssetPosition::Bag(slot)),
            1 => Ok(NativeAssetPosition::Worn(
                u8::try_from(slot).map_err(|_| E::InvalidValue)?,
            )),
            _ => Err(E::InvalidTag),
        }
    }

    fn presence(&mut self) -> Result<NativeRecordPresence, E> {
        match self.byte()? {
            0 => Ok(NativeRecordPresence::Unknown),
            1 => Ok(NativeRecordPresence::KnownAbsent),
            2 => Ok(NativeRecordPresence::PresentUnsupported),
            _ => Err(E::InvalidTag),
        }
    }

    fn observed<T>(
        &mut self,
        record: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<NativeObservedValue<T>, E> {
        match self.byte()? {
            0 => Ok(NativeObservedValue::Unknown),
            1 => Ok(NativeObservedValue::KnownAbsent),
            2 => Ok(NativeObservedValue::Recorded(record(self)?)),
            _ => Err(E::InvalidTag),
        }
    }

    fn stack(&mut self) -> Result<NativeCurrentStack, E> {
        let slot = self.u16()?;
        let item = self.u32()?;
        let quantity = self.u32()?;
        let metadata = match self.byte()? {
            0 => NativeCurrentStackMetadata::Unknown,
            1 => NativeCurrentStackMetadata::Known {
                tab: match self.byte()? {
                    0 => NativeStackTab::Consumable,
                    1 => NativeStackTab::Material,
                    2 => NativeStackTab::Quest,
                    3 => NativeStackTab::Profession,
                    4 => NativeStackTab::Emblem,
                    _ => return Err(E::InvalidTag),
                },
                maximum: self.u32()?,
                separate_copies: self.boolean()?,
            },
            _ => return Err(E::InvalidTag),
        };
        Ok(NativeCurrentStack {
            slot,
            item,
            quantity,
            metadata,
            other_records: self.presence()?,
        })
    }

    fn gear(&mut self) -> Result<NativeCurrentGearInstance, E> {
        let local_id = NonZeroU64::new(self.u64()?).ok_or(E::InvalidValue)?;
        let item = self.u32()?;
        let quantity = self.byte()?;
        let position = self.position()?;
        let metadata = match self.byte()? {
            0 => NativeCurrentGearMetadata::Unknown,
            1 => NativeCurrentGearMetadata::Known {
                minimum_level: self.byte()?,
                rarity: self.byte()?,
                native_part: self.byte()?,
                maximum_durability: self.u16()?,
                offhand_allowed: match self.byte()? {
                    0 => None,
                    1 => Some(false),
                    2 => Some(true),
                    _ => return Err(E::InvalidTag),
                },
            },
            _ => return Err(E::InvalidTag),
        };
        let durability = self.observed(Self::u16)?;
        let unsealed = self.observed(|r| {
            let count = usize::from(r.byte()?);
            if !(1..=3).contains(&count) {
                return Err(E::InvalidCount);
            }
            let mut rows = Vec::with_capacity(count);
            for _ in 0..count {
                rows.push(NativeCurrentSealRoll {
                    id: r.byte()?,
                    w1: r.byte()?,
                    w2: r.byte()?,
                });
            }
            Ok(rows)
        })?;
        let craft = self.observed(|r| {
            Ok(NativePlainEquipmentCraft {
                item: r.u32()?,
                upgrade: r.byte()?,
                forge: r.byte()?,
                reinforce11: r.u32()?,
                reinforce12: r.u32()?,
            })
        })?;
        Ok(NativeCurrentGearInstance {
            local_id,
            item,
            quantity,
            position,
            metadata,
            attributes: NativeCurrentGearAttributes {
                durability,
                unsealed,
                craft,
                change_ability: self.presence()?,
                other_records: self.presence()?,
            },
        })
    }
}
