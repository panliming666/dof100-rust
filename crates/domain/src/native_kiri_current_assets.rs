//! Closed original paid C80 first enhancement on one current role asset
//! value. No write, import, real payment, acquisition, packet or authority.
use crate::{
    native_current_role_assets::{
        NativeAssetPosition, NativeAssetScope, NativeCurrentAssetError,
        NativeCurrentAssetObservation, NativeCurrentGearMetadata, NativeCurrentRoleAssets,
        NativeObservedValue, NativePlainEquipmentCraft,
    },
    native_kiri_first_reinforce::{
        KIRI_FIRST_DURABILITY, KIRI_FIRST_WEAPON, KiriFirstDurability, KiriFirstError,
        KiriFirstGear, KiriFirstObservation, KiriFirstPlan, KiriFirstPosition, KiriFirstRequest,
        KiriFirstScene, plan_kiri_first_reinforce,
    },
    native_shared_materials::SharedMaterialBalances,
};

/// Actual observations of the existing ordinary role and account pool.
/// Scene and source eligibility must be independently established; this
/// candidate cannot create a legitimate high-level role or verify gameplay.
pub struct KiriCurrentAssetObservation<'a> {
    pub assets: &'a NativeCurrentRoleAssets,
    pub shared: &'a SharedMaterialBalances,
    pub level: u8,
    pub scene: KiriFirstScene,
    pub original_upgrade_allowed: bool,
    pub cube_source_canonical: bool,
    pub cube_source_unlocked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KiriCurrentAssetError {
    WrongScope,
    UnknownAssets,
    WrongTarget,
    UnknownMetadata,
    RevisionOverflow,
    Kiri(KiriFirstError),
    Assets(NativeCurrentAssetError),
}

/// A pending whole-role replacement plus the existing canonical shared
/// material candidate. Only the actual future store can validate and
/// commit both under the same original role/account transaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KiriCurrentAssetCandidate {
    assets_after: NativeCurrentRoleAssets,
    plan: KiriFirstPlan,
}

impl KiriCurrentAssetCandidate {
    pub fn assets_after(&self) -> &NativeCurrentRoleAssets {
        &self.assets_after
    }

    pub fn plan(&self) -> &KiriFirstPlan {
        &self.plan
    }
}

/// Derive the original payment/target facts from the same complete current
/// role value, never from an independent caller gear or gold field. Stage
/// only the actual +0 -> +1 plain craft record; preserve every other row.
pub fn plan_kiri_current_asset_reinforce(
    observed: &KiriCurrentAssetObservation<'_>,
    request: KiriFirstRequest,
) -> Result<KiriCurrentAssetCandidate, KiriCurrentAssetError> {
    use KiriCurrentAssetError as E;
    let assets = observed.assets;
    let scope = assets.scope();
    let shared = observed.shared;
    if scope.realm != request.scope.account.realm
        || scope.owner != request.scope.account.owner
        || scope.role != request.scope.role
        || scope.role_revision != request.scope.role_revision
        || scope.asset_revision != request.scope.asset_revision
        || shared.scope() != request.scope.account
    {
        return Err(E::WrongScope);
    }
    if !assets.all_closed_fields_known() {
        return Err(E::UnknownAssets);
    }
    let target = assets
        .gear()
        .iter()
        .find(|row| row.local_id == request.local_id)
        .ok_or(E::WrongTarget)?;
    let position = match target.position {
        NativeAssetPosition::Bag(slot) => KiriFirstPosition::Bag(slot),
        NativeAssetPosition::Worn(11) => KiriFirstPosition::WornActor(12),
        _ => return Err(E::WrongTarget),
    };
    if target.item != KIRI_FIRST_WEAPON
        || target.item != request.item
        || position != request.position
    {
        return Err(E::WrongTarget);
    }
    // Exact original synthetic regression metadata, not arbitrary numbers
    // supplied as a replacement catalog entry. Offhand is not this scope.
    if !matches!(
        target.metadata,
        NativeCurrentGearMetadata::Known {
            minimum_level: 100,
            rarity: 6,
            native_part: 11,
            maximum_durability: KIRI_FIRST_DURABILITY,
            ..
        }
    ) {
        return Err(E::UnknownMetadata);
    }
    let durability = match target.attributes.durability {
        NativeObservedValue::Recorded(current) => KiriFirstDurability::Explicit(current),
        NativeObservedValue::KnownAbsent => KiriFirstDurability::KnownAbsent,
        NativeObservedValue::Unknown => return Err(E::UnknownAssets),
    };
    let plan = plan_kiri_first_reinforce(
        &KiriFirstObservation {
            scope: request.scope,
            level: observed.level,
            scene: observed.scene,
            gold: u64::from(assets.gold()),
            gear: KiriFirstGear {
                local_id: target.local_id,
                item: target.item,
                position,
                quantity: target.quantity,
                durability,
                locked: assets.locked(target.position),
                craft_record_known_absent: matches!(
                    target.attributes.craft,
                    NativeObservedValue::KnownAbsent
                ),
                original_upgrade_allowed: observed.original_upgrade_allowed,
            },
            complete_target_identity: true,
            cube_source_unlocked: observed.cube_source_unlocked,
            cube_source_canonical: observed.cube_source_canonical,
            bag_expansion: assets.bag_expansion(),
            shared,
        },
        request,
    )
    .map_err(E::Kiri)?;
    let role_revision = scope
        .role_revision
        .checked_add(1)
        .ok_or(E::RevisionOverflow)?;
    let asset_revision = scope
        .asset_revision
        .checked_add(1)
        .ok_or(E::RevisionOverflow)?;
    let mut gear = assets.gear().to_vec();
    let next = gear
        .iter_mut()
        .find(|row| row.local_id == target.local_id)
        .ok_or(E::WrongTarget)?;
    // Source default CraftState has no prior record. Add only the exact
    // plain ordinary +1 record; no reinforcement compensation or forging.
    next.attributes.craft = NativeObservedValue::Recorded(NativePlainEquipmentCraft {
        item: target.item,
        upgrade: plan.upgrade_after,
        forge: 0,
        reinforce11: 0,
        reinforce12: 0,
    });
    let assets_after = NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
        scope: NativeAssetScope {
            role_revision,
            asset_revision,
            ..scope
        },
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(plan.gold_after),
        bag_expansion: assets.bag_expansion(),
        next_instance: assets.next_instance(),
        stacks: assets.stacks(),
        gear: &gear,
        locks: assets.locks(),
    })
    .map_err(E::Assets)?;
    Ok(KiriCurrentAssetCandidate { assets_after, plan })
}
