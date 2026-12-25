//! Original shared crystal/soul authority: one scoped quantity for each of
//! the twelve exact fixed materials. Pure validation and C21 candidate only.
//! No account, role, storage, migration, wire or reward mutation is performed.

use crate::{AccountId, CharacterId, NativeRealmKey};
use std::{collections::BTreeSet, num::NonZeroU64};

pub const SHARED_MATERIAL_MAX: u32 = i32::MAX as u32;

/// The exact original FixedCubeSlot mapping. Discriminants are local array
/// indexes, not client values. Nothing outside these twelve IDs is shared.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum SharedMaterialKind {
    Cube3033,
    Cube3034,
    Cube3035,
    Cube3036,
    ColorlessCube,
    GoldCube,
    CommonSoul,
    HighGradeSoul,
    RareSoul,
    UniqueSoul,
    LegendarySoul,
    EpicSoul,
}

impl SharedMaterialKind {
    pub const ALL: [Self; 12] = [
        Self::Cube3033,
        Self::Cube3034,
        Self::Cube3035,
        Self::Cube3036,
        Self::ColorlessCube,
        Self::GoldCube,
        Self::CommonSoul,
        Self::HighGradeSoul,
        Self::RareSoul,
        Self::UniqueSoul,
        Self::LegendarySoul,
        Self::EpicSoul,
    ];

    pub const fn item(self) -> u32 {
        match self {
            Self::Cube3033 => 3033,
            Self::Cube3034 => 3034,
            Self::Cube3035 => 3035,
            Self::Cube3036 => 3036,
            Self::ColorlessCube => 3037,
            Self::GoldCube => 3262,
            Self::CommonSoul => 10100115,
            Self::HighGradeSoul => 10100116,
            Self::RareSoul => 10099773,
            Self::UniqueSoul => 10099774,
            Self::LegendarySoul => 10099775,
            Self::EpicSoul => 10158124,
        }
    }

    pub const fn slot(self) -> u16 {
        363 + self as u16
    }

    pub fn from_item(item: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.item() == item)
    }

    pub fn from_slot(slot: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.slot() == slot)
    }

    const fn index(self) -> usize {
        self as usize
    }

    fn is_seria_color(self) -> bool {
        matches!(
            self,
            Self::Cube3033 | Self::Cube3034 | Self::Cube3035 | Self::Cube3036
        )
    }
}

/// Account identity and this account's independent revision, not the role
/// revision, warehouse header, Cera wallet or realm-global auction document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SharedMaterialScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SharedMaterialRow {
    pub item: u32,
    pub quantity: u64,
}

/// The unique account material value. Only construct from a complete,
/// trusted account observation. Descriptive data alone is not provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedMaterialBalances {
    scope: SharedMaterialScope,
    quantities: [u32; 12],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedMaterialError {
    UnknownMaterial,
    InvalidQuantity,
    IncompleteObservation,
    DuplicateMaterial,
    WrongAccount,
    StaleObservation,
    UnverifiedOperation,
    Locked,
    UnsupportedExchange,
    InsufficientMaterial,
    Overflow,
    RevisionOverflow,
    UnverifiedLegacySources,
    DuplicateRole,
    DuplicateSlot,
    InvalidPhysicalSlot,
    ConflictingLegacyMetadata,
    AlreadyInitialized,
}

impl SharedMaterialBalances {
    /// A missing material row is unknown, NOT zero. Even absent materials
    /// need an explicit zero in this closed account observation.
    pub fn restore_complete(
        scope: SharedMaterialScope,
        rows: &[SharedMaterialRow],
    ) -> Result<Self, SharedMaterialError> {
        use SharedMaterialError as E;
        if rows.len() != SharedMaterialKind::ALL.len() {
            return Err(E::IncompleteObservation);
        }
        let mut quantities = [0; 12];
        let mut seen = [false; 12];
        for &row in rows {
            let kind = SharedMaterialKind::from_item(row.item).ok_or(E::UnknownMaterial)?;
            let at = kind.index();
            if seen[at] {
                return Err(E::DuplicateMaterial);
            }
            quantities[at] = u32::try_from(row.quantity)
                .ok()
                .filter(|&value| value <= SHARED_MATERIAL_MAX)
                .ok_or(E::InvalidQuantity)?;
            seen[at] = true;
        }
        Ok(Self { scope, quantities })
    }

    pub fn scope(&self) -> SharedMaterialScope {
        self.scope
    }

    pub fn quantity(&self, kind: SharedMaterialKind) -> u32 {
        self.quantities[kind.index()]
    }

    /// Complete original-order projection including zeros. The actual wire
    /// publication separately binds to the committed account and selected role.
    pub fn rows(&self) -> [SharedMaterialRow; 12] {
        SharedMaterialKind::ALL.map(|kind| SharedMaterialRow {
            item: kind.item(),
            quantity: u64::from(self.quantity(kind)),
        })
    }
}

/// Identity/version of the independently current selected role, bound to
/// the very same account revision. No client request supplies that authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SharedMaterialActorScope {
    pub account: SharedMaterialScope,
    pub role: CharacterId,
    pub role_revision: u64,
    pub selection_generation: NonZeroU64,
}

/// From the actual server's existing C21 owner/current-player/ordinary-room,
/// source metadata, stage and native lock checks. A client item alone cannot
/// establish this proof. Lock propagation across roles is not assumed here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedSeriaCubeExchange {
    pub scope: SharedMaterialActorScope,
    pub target: SharedMaterialKind,
    pub quantity: u32,
    pub original_shop_validated: bool,
    pub current_owner_role_verified: bool,
    pub source_unlocked: bool,
    pub target_unlocked: bool,
}

/// A pure proposed whole-account replacement; never an actual receipt.
/// A future store must validate the complete expected account AND role,
/// stage, selected scope and original transaction before committing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeriaCubeExchangeCandidate {
    before: SharedMaterialBalances,
    after: SharedMaterialBalances,
    actor: SharedMaterialActorScope,
    target: SharedMaterialKind,
    quantity: u32,
    colorless_spent: u32,
}

impl SeriaCubeExchangeCandidate {
    pub fn before(&self) -> &SharedMaterialBalances {
        &self.before
    }
    pub fn after(&self) -> &SharedMaterialBalances {
        &self.after
    }
    pub fn actor(&self) -> SharedMaterialActorScope {
        self.actor
    }
    pub fn target(&self) -> SharedMaterialKind {
        self.target
    }
    pub fn quantity(&self) -> u32 {
        self.quantity
    }
    pub fn colorless_spent(&self) -> u32 {
        self.colorless_spent
    }
}

/// Only the original exchange 3037 -> 3033..3036 at 5 per unit. No generic
/// credit API, account transfer, or standalone reward grant.
pub fn plan_seria_cube_exchange(
    current: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    proof: VerifiedSeriaCubeExchange,
) -> Result<SeriaCubeExchangeCandidate, SharedMaterialError> {
    use SharedMaterialError as E;
    if current.scope.realm != expected.account.realm
        || current.scope.owner != expected.account.owner
        || proof.scope.account.realm != expected.account.realm
        || proof.scope.account.owner != expected.account.owner
    {
        return Err(E::WrongAccount);
    }
    if current.scope != expected.account || proof.scope != expected {
        return Err(E::StaleObservation);
    }
    if !proof.original_shop_validated || !proof.current_owner_role_verified {
        return Err(E::UnverifiedOperation);
    }
    if !proof.source_unlocked || !proof.target_unlocked {
        return Err(E::Locked);
    }
    if !proof.target.is_seria_color() {
        return Err(E::UnsupportedExchange);
    }
    if !(1..=u32::from(u16::MAX)).contains(&proof.quantity) {
        return Err(E::InvalidQuantity);
    }
    let payment = proof.quantity.checked_mul(5).ok_or(E::Overflow)?;
    let before_source = current.quantity(SharedMaterialKind::ColorlessCube);
    let before_target = current.quantity(proof.target);
    let after_source = before_source
        .checked_sub(payment)
        .ok_or(E::InsufficientMaterial)?;
    let after_target = before_target
        .checked_add(proof.quantity)
        .filter(|&value| value <= SHARED_MATERIAL_MAX)
        .ok_or(E::Overflow)?;
    let revision = current
        .scope
        .revision
        .checked_add(1)
        .ok_or(E::RevisionOverflow)?;
    // Both changes are calculated before either is placed into the new array.
    let mut after = current.clone();
    after.scope.revision = revision;
    after.quantities[SharedMaterialKind::ColorlessCube.index()] = after_source;
    after.quantities[proof.target.index()] = after_target;
    Ok(SeriaCubeExchangeCandidate {
        before: current.clone(),
        after,
        actor: expected,
        target: proof.target,
        quantity: proof.quantity,
        colorless_spent: payment,
    })
}

/// An authoritative legacy role-list identity, independent of visible bags.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyMaterialRoleVersion {
    pub role: CharacterId,
    pub revision: u64,
}

/// Complete raw physical main-bag row. Do not use projected/summed soul or
/// gold-cube aliases. Plain quantity evidence excludes instances, extra
/// properties, expiration and metadata that cannot be moved losslessly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyPhysicalMaterialRow {
    pub slot: u16,
    pub item: u32,
    pub quantity: u64,
    pub plain_quantity_record: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyRoleMaterialObservation<'a> {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub version: LegacyMaterialRoleVersion,
    pub complete_raw_bag: bool,
    pub complete_locks: bool,
    pub verified_independent_physical_rows: bool,
    pub rows: &'a [LegacyPhysicalMaterialRow],
    pub locked_slots: &'a [u16],
}

/// One-time import planning only, if the store proves no previous authority
/// AND the entire account roster of independent physical sources is known.
/// Personal/account warehouse contents are not imported automatically.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyMaterialImportObservation<'a> {
    pub scope: SharedMaterialScope,
    pub roster_revision: u64,
    pub complete_roster: bool,
    pub all_roles_offline: bool,
    pub shared_authority_verified_absent: bool,
    pub expected_roles: &'a [LegacyMaterialRoleVersion],
    pub actual_roles: &'a [LegacyRoleMaterialObservation<'a>],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyMaterialSource {
    pub version: LegacyMaterialRoleVersion,
    pub slot: u16,
    pub kind: SharedMaterialKind,
    pub quantity: u32,
}

/// Exact removal set for a future single atomic migration transaction.
/// Other rows, Cera, account cargo, character equipment and wallets unchanged.
/// Neither this object nor its balances grants permission to remove anything.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyMaterialImportCandidate {
    pub balances: SharedMaterialBalances,
    pub roster_revision: u64,
    pub sources: Vec<LegacyMaterialSource>,
}

pub fn plan_legacy_material_import(
    observation: LegacyMaterialImportObservation<'_>,
) -> Result<LegacyMaterialImportCandidate, SharedMaterialError> {
    use SharedMaterialError as E;
    if !observation.shared_authority_verified_absent || observation.scope.revision != 0 {
        return Err(E::AlreadyInitialized);
    }
    if !observation.complete_roster
        || !observation.all_roles_offline
        || observation.expected_roles.is_empty()
        || observation.expected_roles.len() != observation.actual_roles.len()
    {
        return Err(E::UnverifiedLegacySources);
    }
    let expected: BTreeSet<_> = observation
        .expected_roles
        .iter()
        .map(|row| (row.role, row.revision))
        .collect();
    let expected_ids: BTreeSet<_> = observation
        .expected_roles
        .iter()
        .map(|row| row.role)
        .collect();
    if expected.len() != observation.expected_roles.len()
        || expected_ids.len() != observation.expected_roles.len()
    {
        return Err(E::DuplicateRole);
    }
    let mut seen_roles = BTreeSet::new();
    let mut totals = [0u32; 12];
    let mut sources = Vec::new();
    for role in observation.actual_roles {
        if role.owner != observation.scope.owner || role.realm != observation.scope.realm {
            return Err(E::WrongAccount);
        }
        if !expected.contains(&(role.version.role, role.version.revision)) {
            return Err(E::StaleObservation);
        }
        if !seen_roles.insert(role.version.role) {
            return Err(E::DuplicateRole);
        }
        if !role.complete_raw_bag
            || !role.complete_locks
            || !role.verified_independent_physical_rows
        {
            return Err(E::UnverifiedLegacySources);
        }
        let locks: BTreeSet<_> = role.locked_slots.iter().copied().collect();
        if locks.len() != role.locked_slots.len() {
            return Err(E::DuplicateSlot);
        }
        if locks
            .iter()
            .any(|&slot| SharedMaterialKind::from_slot(slot).is_some())
        {
            return Err(E::Locked);
        }
        let mut seen_slots = BTreeSet::new();
        for row in role.rows {
            if !seen_slots.insert(row.slot) {
                return Err(E::DuplicateSlot);
            }
            let kind = SharedMaterialKind::from_item(row.item);
            let fixed = SharedMaterialKind::from_slot(row.slot);
            if kind != fixed {
                return Err(E::InvalidPhysicalSlot);
            }
            // Nonshared rows are retained. Wrong fixed items and legacy
            // aliases already failed the equality above.
            let Some(kind) = kind else { continue };
            if !row.plain_quantity_record {
                return Err(E::ConflictingLegacyMetadata);
            }
            let quantity = u32::try_from(row.quantity)
                .ok()
                .filter(|&value| (1..=SHARED_MATERIAL_MAX).contains(&value))
                .ok_or(E::InvalidQuantity)?;
            totals[kind.index()] = totals[kind.index()]
                .checked_add(quantity)
                .filter(|&value| value <= SHARED_MATERIAL_MAX)
                .ok_or(E::Overflow)?;
            sources.push(LegacyMaterialSource {
                version: role.version,
                slot: row.slot,
                kind,
                quantity,
            });
        }
    }
    Ok(LegacyMaterialImportCandidate {
        balances: SharedMaterialBalances {
            scope: observation.scope,
            quantities: totals,
        },
        roster_revision: observation.roster_revision,
        sources,
    })
}
