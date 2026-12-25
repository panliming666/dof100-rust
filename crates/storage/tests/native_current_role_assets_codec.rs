use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_current_role_assets::{
        NativeAssetPosition as Position, NativeAssetScope, NativeCurrentAssetError as D,
        NativeCurrentAssetObservation, NativeCurrentGearAttributes, NativeCurrentGearInstance,
        NativeCurrentGearMetadata, NativeCurrentRoleAssets, NativeCurrentSealRoll,
        NativeCurrentSlotLock, NativeCurrentStack, NativeCurrentStackMetadata,
        NativeObservedValue as Value, NativePlainEquipmentCraft, NativeRecordPresence as Presence,
        NativeStackTab,
    },
    native_shared_materials::SharedMaterialKind,
};
use dof100_storage::native_current_role_assets_codec::{
    MAX_NATIVE_CURRENT_ROLE_ASSETS_BYTES, NativeCurrentRoleAssetsCodec as Codec,
    NativeCurrentRoleAssetsCodecError as E,
};
use std::num::NonZeroU64;

const HEADER: usize = 73;
const STACK_BYTES: usize = 18;

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn scope() -> NativeAssetScope {
    NativeAssetScope {
        realm: NativeRealmKey::new(nz(1)),
        owner: AccountId::new(2).unwrap(),
        role: CharacterId::new(3).unwrap(),
        role_revision: 80,
        asset_revision: 7,
    }
}

fn codec() -> Codec {
    Codec::new(nz(2))
}

fn gear() -> NativeCurrentGearInstance {
    NativeCurrentGearInstance {
        local_id: nz(7),
        item: 101040585,
        quantity: 1,
        position: Position::Bag(9),
        metadata: NativeCurrentGearMetadata::Known {
            minimum_level: 100,
            rarity: 6,
            native_part: 11,
            maximum_durability: 48,
            offhand_allowed: Some(false),
        },
        attributes: NativeCurrentGearAttributes {
            durability: Value::Recorded(0),
            unsealed: Value::Recorded(vec![
                NativeCurrentSealRoll {
                    id: 1,
                    w1: 2,
                    w2: 3,
                },
                NativeCurrentSealRoll {
                    id: 4,
                    w1: 5,
                    w2: 6,
                },
            ]),
            craft: Value::Recorded(NativePlainEquipmentCraft {
                item: 101040585,
                upgrade: 1,
                forge: 0,
                reinforce11: 0,
                reinforce12: 0,
            }),
            change_ability: Presence::KnownAbsent,
            other_records: Presence::KnownAbsent,
        },
    }
}

fn stack(slot: u16) -> NativeCurrentStack {
    NativeCurrentStack {
        slot,
        item: 3019,
        quantity: 2,
        metadata: NativeCurrentStackMetadata::Known {
            tab: NativeStackTab::Material,
            maximum: i32::MAX as u32,
            separate_copies: false,
        },
        other_records: Presence::KnownAbsent,
    }
}

fn lock(position: Position) -> NativeCurrentSlotLock {
    NativeCurrentSlotLock {
        position,
        inventory_lock: true,
        sort_lock: false,
        equipment_lock: true,
    }
}

fn assets(
    stacks: &[NativeCurrentStack],
    gear: &[NativeCurrentGearInstance],
    locks: &[NativeCurrentSlotLock],
) -> NativeCurrentRoleAssets {
    NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
        scope: scope(),
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(645400),
        next_instance: nz(9),
        bag_expansion: 0,
        stacks,
        gear,
        locks,
    })
    .unwrap()
}

// Independent checksum calculation for adversarial format tests, so a
// structurally invalid payload can have a valid CRC.
fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn recalc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = checksum(&bytes[..end]);
    bytes[end..].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn canonical_known_complete_assets_roundtrip_exact_gold_scope_and_records() {
    let mut worn = gear();
    worn.local_id = nz(8);
    worn.position = Position::Worn(11);
    worn.attributes.durability = Value::KnownAbsent;
    let value = assets(
        &[stack(122), stack(121)],
        &[worn, gear()],
        &[lock(Position::Worn(11)), lock(Position::Bag(10))],
    );
    assert!(value.all_closed_fields_known());
    let c = codec();
    let bytes = c.encode(&value).unwrap();
    assert_eq!(&bytes[..4], b"NCA1");
    assert_eq!(&bytes[54..58], &645400_u32.to_le_bytes());
    assert_eq!(&bytes[67..73], &[2, 0, 2, 0, 2, 0]);
    let actual = c.decode(&bytes, scope()).unwrap();
    assert_eq!(actual, value);
    assert_eq!(actual.gear()[0].attributes.durability, Value::Recorded(0));
    assert_eq!(actual.gear()[1].attributes.durability, Value::KnownAbsent);
    assert_eq!(c.encode(&actual).unwrap(), bytes);
    assert!(actual.locked(Position::Bag(10)));
}

#[test]
fn unknown_presence_and_explicit_absence_roundtrip_without_becoming_closed() {
    let mut unknown = gear();
    unknown.metadata = NativeCurrentGearMetadata::Unknown;
    unknown.attributes.durability = Value::Unknown;
    unknown.attributes.unsealed = Value::KnownAbsent;
    unknown.attributes.craft = Value::Unknown;
    unknown.attributes.change_ability = Presence::PresentUnsupported;
    unknown.attributes.other_records = Presence::Unknown;
    let mut row = stack(121);
    row.metadata = NativeCurrentStackMetadata::Unknown;
    row.other_records = Presence::PresentUnsupported;
    let value = assets(&[row], &[unknown], &[]);
    let c = codec();
    assert!(!value.all_closed_fields_known());
    let bytes = c.encode(&value).unwrap();
    let actual = c.decode(&bytes, scope()).unwrap();
    assert_eq!(actual, value);
    assert!(!actual.all_closed_fields_known());
    assert_eq!(actual.gear()[0].attributes.durability, Value::Unknown);
    assert_eq!(actual.gear()[0].attributes.unsealed, Value::KnownAbsent);
}

#[test]
fn scopes_generation_version_crc_and_trailing_data_fail_closed() {
    let c = codec();
    let value = assets(&[], &[], &[]);
    let bytes = c.encode(&value).unwrap();
    let mut wrong = scope();
    wrong.asset_revision += 1;
    assert_eq!(c.decode(&bytes, wrong), Err(E::ScopeMismatch));
    wrong = scope();
    wrong.role_revision += 1;
    assert_eq!(c.decode(&bytes, wrong), Err(E::ScopeMismatch));
    wrong = scope();
    wrong.owner = AccountId::new(9).unwrap();
    assert_eq!(c.decode(&bytes, wrong), Err(E::ScopeMismatch));
    assert_eq!(
        Codec::new(nz(3)).decode(&bytes, scope()),
        Err(E::RulesMismatch)
    );
    assert_eq!(c.decode(&bytes[..HEADER], scope()), Err(E::Truncated));
    let mut changed = bytes.clone();
    changed[54] ^= 1;
    assert_eq!(c.decode(&changed, scope()), Err(E::ChecksumMismatch));
    let mut changed = bytes.clone();
    changed[4] = 2;
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::UnsupportedVersion));
    let mut changed = bytes.clone();
    changed[0] = 0;
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::InvalidMagic));
    let mut changed = bytes.clone();
    changed.insert(changed.len() - 4, 0);
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::TrailingData));
}

#[test]
fn bad_counts_are_rejected_before_allocating_and_tags_have_exact_forms() {
    let c = codec();
    let bytes = c.encode(&assets(&[], &[], &[])).unwrap();
    for offset in [67, 69, 71] {
        let mut changed = bytes.clone();
        changed[offset..offset + 2].copy_from_slice(&u16::MAX.to_le_bytes());
        recalc(&mut changed);
        assert_eq!(c.decode(&changed, scope()), Err(E::InvalidCount));
    }
    let mut changed = bytes.clone();
    changed[59..67].fill(0);
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::InvalidValue));
    assert_eq!(
        c.decode(&vec![0; MAX_NATIVE_CURRENT_ROLE_ASSETS_BYTES + 1], scope()),
        Err(E::TooLarge)
    );
    let stack_bytes = c.encode(&assets(&[stack(121)], &[], &[])).unwrap();
    for offset in [HEADER + 10, HEADER + 11, HEADER + 16, HEADER + 17] {
        let mut changed = stack_bytes.clone();
        changed[offset] = 255;
        recalc(&mut changed);
        assert_eq!(c.decode(&changed, scope()), Err(E::InvalidTag));
    }
    let lock_bytes = c
        .encode(&assets(&[], &[], &[lock(Position::Bag(9))]))
        .unwrap();
    let mut changed = lock_bytes;
    changed[HEADER + 3] = 8;
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::InvalidTag));
}

#[test]
fn recomputed_crc_cannot_hide_shared_rows_duplicates_or_noncanonical_order() {
    let c = codec();
    let bytes = c
        .encode(&assets(&[stack(121), stack(122)], &[], &[]))
        .unwrap();
    let mut changed = bytes.clone();
    changed[HEADER + STACK_BYTES..HEADER + STACK_BYTES + 2].copy_from_slice(&121_u16.to_le_bytes());
    recalc(&mut changed);
    assert_eq!(
        c.decode(&changed, scope()),
        Err(E::Domain(D::DuplicatePosition))
    );
    let mut changed = bytes.clone();
    let first = changed[HEADER..HEADER + STACK_BYTES].to_vec();
    changed.copy_within(HEADER + STACK_BYTES..HEADER + 2 * STACK_BYTES, HEADER);
    changed[HEADER + STACK_BYTES..HEADER + 2 * STACK_BYTES].copy_from_slice(&first);
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::NonCanonical));
    for kind in SharedMaterialKind::ALL {
        let mut changed = bytes.clone();
        changed[HEADER + 2..HEADER + 6].copy_from_slice(&kind.item().to_le_bytes());
        recalc(&mut changed);
        assert_eq!(
            c.decode(&changed, scope()),
            Err(E::Domain(D::SharedMaterialForbidden))
        );
        let mut changed = bytes.clone();
        changed[HEADER..HEADER + 2].copy_from_slice(&kind.slot().to_le_bytes());
        recalc(&mut changed);
        assert_eq!(
            c.decode(&changed, scope()),
            Err(E::Domain(D::SharedMaterialForbidden))
        );
    }
}

#[test]
fn gear_row_mutations_with_valid_crc_still_obey_identity_and_attribute_invariants() {
    let c = codec();
    let bytes = c.encode(&assets(&[], &[gear()], &[])).unwrap();
    let mut changed = bytes.clone();
    changed[HEADER..HEADER + 8].copy_from_slice(&9_u64.to_le_bytes());
    recalc(&mut changed);
    assert_eq!(
        c.decode(&changed, scope()),
        Err(E::Domain(D::InvalidNextIdentity))
    );
    let mut changed = bytes.clone();
    changed[HEADER + 12] = 2;
    recalc(&mut changed);
    assert_eq!(
        c.decode(&changed, scope()),
        Err(E::Domain(D::InvalidQuantity))
    );
    // Base16, known metadata7, durability tag2 then raw u16.
    let durability = HEADER + 16 + 7 + 1;
    let mut changed = bytes.clone();
    changed[durability..durability + 2].copy_from_slice(&49_u16.to_le_bytes());
    recalc(&mut changed);
    assert_eq!(
        c.decode(&changed, scope()),
        Err(E::Domain(D::InvalidDurability))
    );
    let unsealed_count = durability + 3;
    let mut changed = bytes.clone();
    changed[unsealed_count] = 255;
    recalc(&mut changed);
    assert_eq!(c.decode(&changed, scope()), Err(E::InvalidCount));
    let craft_item = unsealed_count + 8; // count + six seal bytes + craft tag
    let mut changed = bytes.clone();
    changed[craft_item..craft_item + 4].copy_from_slice(&400330062_u32.to_le_bytes());
    recalc(&mut changed);
    assert_eq!(
        c.decode(&changed, scope()),
        Err(E::Domain(D::InvalidAttribute))
    );
}
