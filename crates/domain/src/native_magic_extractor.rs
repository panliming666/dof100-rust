//! Closed original 2600482 magic-extractor preflight for source-proven
//! 400180181 white shoulder, not an actual grant, save or client authority.
use crate::{AccountId, CharacterId, NativeRealmKey, content_stage::ContentStage};
use std::{collections::BTreeSet, num::NonZeroU64};

pub const MAGIC_EXTRACTOR: u32 = 2600482;
pub const SOURCE_SHOULDER: u32 = 400180181;
pub const SOURCE_GEAR_SLOT: u16 = 9;
pub const OBSERVED_PRODUCT: u32 = 3227;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicExtractorScope {
    pub realm: NativeRealmKey,
    pub stage: ContentStage,
    pub owner: AccountId,
    pub role: CharacterId,
    pub role_revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicExtractorBagRow {
    pub slot: u16,
    pub item: u32,
    pub count: u32,
    pub local_instance: Option<NonZeroU64>,
    /// An explicit, complete original per-slot status, not guessed absence.
    pub metadata_complete: bool,
    pub locked: bool,
    pub fused: bool,
    pub no_disassembly: bool,
    pub rental: bool,
}

/// Actual independently trusted profession, not a client request to acquire it.
/// The original CanExtract check requires job1/rank>=1/character level>=1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicExtractorProfession {
    pub character_level: u8,
    pub job: u8,
    pub rank: u8,
    pub verified_current: bool,
}

/// An independent complete observation of one owned role and its actual
/// bag/locks/profession and original Town context. This is not a live lease.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicExtractorObservation<'a> {
    pub scope: MagicExtractorScope,
    pub complete_bag: bool,
    pub complete_locks: bool,
    /// The exact current original template/range rules without relevant overrides.
    pub original_rules_verified: bool,
    pub expansion_stage: Option<u8>,
    pub profession: MagicExtractorProfession,
    pub town: u16,
    pub area: u16,
    pub ready: bool,
    pub no_active_run: bool,
    pub confirmed_area_report: bool,
    pub rows: &'a [MagicExtractorBagRow],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MagicExtractorError {
    WrongScope,
    UnsupportedStage,
    WrongGate,
    UnknownState,
    InvalidExpansion,
    InvalidRequest,
    InvalidBag,
    IllegalToolPosition,
    MissingTool,
    UnsupportedTool,
    WrongProfession,
    MissingGear,
    UnsupportedGear,
    Locked,
    InvalidInstance,
}

/// Description of this one source-confirmed extraction. No inventory/capacity
/// placement, consumed instance, skill progression, Gold/EXP or wire mutation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicExtractorPreflight {
    scope: MagicExtractorScope,
    tool: MagicExtractorBagRow,
    gear: MagicExtractorBagRow,
}

impl MagicExtractorPreflight {
    pub fn scope(&self) -> MagicExtractorScope {
        self.scope
    }

    pub fn tool(&self) -> MagicExtractorBagRow {
        self.tool
    }

    pub fn gear(&self) -> MagicExtractorBagRow {
        self.gear
    }

    pub fn observed_product(&self) -> (u32, u32) {
        // Exact original actual result for this tool + this white shoulder.
        // No extrapolation of the source's local estimate to other gear.
        (OBSERVED_PRODUCT, 1)
    }

    pub fn observed_raw_expert_exp_range(&self) -> (u8, u8) {
        (0, 1)
    }

    pub fn tool_consumed(&self) -> bool {
        false
    }

    pub fn gold_fee(&self) -> u32 {
        0
    }

    pub fn tool_durability_spent(&self) -> u32 {
        0
    }
}

/// Original AllowedBagPosition for this exact tool: category65..120,
/// shortcut3..8 or unlocked tab window 65..96 + 8*stage (stage 0..3).
/// Source slot10 can hold an erroneous legacy copy but cannot use it.
pub fn magic_extractor_tool_position(
    slot: u16,
    expansion_stage: Option<u8>,
) -> Result<bool, MagicExtractorError> {
    use MagicExtractorError as E;
    let stage = expansion_stage.ok_or(E::UnknownState)?;
    if stage > 3 {
        return Err(E::InvalidExpansion);
    }
    Ok((3..=8).contains(&slot) || (65..=96 + u16::from(stage) * 8).contains(&slot))
}

/// Exact C26 10B original ordinary extractor request:
/// list0, nonFFFF tool reference, NPC11, count1, source equipment slot9.
/// The same raw field never supplies a role, profession, instance or authority.
fn tool_reference(request: &[u8]) -> Result<u16, MagicExtractorError> {
    use MagicExtractorError as E;
    if request.len() != 10
        || request[0] != 0
        || request[3..7] != [11, 0, 0, 0]
        || request[7] != 1
        || request[8..10] != SOURCE_GEAR_SLOT.to_le_bytes()
    {
        return Err(E::InvalidRequest);
    }
    let reference = u16::from_le_bytes([request[1], request[2]]);
    if reference == u16::MAX || reference == SOURCE_GEAR_SLOT {
        return Err(E::InvalidRequest);
    }
    Ok(reference)
}

/// Source-exact eligibility only. Future actual transaction must revalidate
/// current owned instances/profession/selection, actual capacity for the
/// product and original EXP and all other effects; there is no grant here.
pub fn preflight_magic_extractor(
    current: MagicExtractorObservation<'_>,
    expected: MagicExtractorScope,
    request: &[u8],
) -> Result<MagicExtractorPreflight, MagicExtractorError> {
    use MagicExtractorError as E;
    if current.scope != expected {
        return Err(E::WrongScope);
    }
    if expected.stage != ContentStage::Level100 {
        return Err(E::UnsupportedStage);
    }
    if current.town != 40
        || current.area != 1
        || !current.ready
        || !current.no_active_run
        || !current.confirmed_area_report
    {
        return Err(E::WrongGate);
    }
    if !current.complete_bag
        || !current.complete_locks
        || !current.original_rules_verified
        || !current.profession.verified_current
    {
        return Err(E::UnknownState);
    }
    let reference = tool_reference(request)?;
    if !magic_extractor_tool_position(reference, current.expansion_stage)? {
        return Err(E::IllegalToolPosition);
    }
    let profession = current.profession;
    if profession.job != 1
        || !(1..=100).contains(&profession.character_level)
        || !(1..=11).contains(&profession.rank)
    {
        return Err(E::WrongProfession);
    }
    // Preserve complete physical rows and verify uniqueness before identifying
    // either input; unrelated ordinary rows are not consumed or relocated.
    let mut slots = BTreeSet::new();
    let mut instances = BTreeSet::new();
    for row in current.rows {
        if row.slot == 0
            || row.item == 0
            || row.count == 0
            || row.count > i32::MAX as u32
            || !slots.insert(row.slot)
            || row.local_instance.is_some_and(|id| !instances.insert(id))
        {
            return Err(E::InvalidBag);
        }
    }
    let tool = current
        .rows
        .iter()
        .find(|row| row.slot == reference)
        .copied()
        .ok_or(E::MissingTool)?;
    let gear = current
        .rows
        .iter()
        .find(|row| row.slot == SOURCE_GEAR_SLOT)
        .copied()
        .ok_or(E::MissingGear)?;
    if tool.item != MAGIC_EXTRACTOR || tool.count != 1 {
        return Err(E::UnsupportedTool);
    }
    if gear.item != SOURCE_SHOULDER
        || gear.count != 1
        || gear.fused
        || gear.no_disassembly
        || gear.rental
    {
        return Err(E::UnsupportedGear);
    }
    if !tool.metadata_complete || !gear.metadata_complete {
        return Err(E::UnknownState);
    }
    if tool.locked || gear.locked {
        return Err(E::Locked);
    }
    if tool.local_instance.is_none()
        || gear.local_instance.is_none()
        || tool.local_instance == gear.local_instance
    {
        return Err(E::InvalidInstance);
    }
    Ok(MagicExtractorPreflight {
        scope: expected,
        tool,
        gear,
    })
}
