//! Original expert C238 single-recipe material-cost contract.
//! A narrow read-only fixture preview, not production, a material debit,
//! role/experience mutation, transaction receipt or response publication.
use crate::native_shared_materials::{
    SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind,
};

pub const EXPERT_RECIPE_2600141: u32 = 2600141;
pub const EXPERT_2600141_INPUT: u32 = 2610030;
pub const EXPERT_2600141_PRODUCT: u32 = 2610034;

/// Current observed ordinary role row, not a copied account balance.
/// The original fixture had exactly these two ordinary bag rows. Other
/// slot/property layouts require their own complete native planner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpertPlainObservedRow {
    pub slot: u16,
    pub item: u32,
    pub quantity: u32,
    pub locked: bool,
    pub plain_metadata_verified: bool,
}

/// Independently observed current original role, not a client claim or a
/// constructible current role save. No training/profession grant here.
#[derive(Clone, Copy, Debug)]
pub struct Expert2600141Observation<'a> {
    pub actor: SharedMaterialActorScope,
    pub current_owner_verified: bool,
    pub town_phase: bool,
    pub character_level: u8,
    pub expert_job: u8,
    pub expert_rank: u8,
    pub expert_exp: u32,
    pub machine_rank: u8,
    pub durability: u32,
    pub learned_recipes: &'a [u32],
    pub ordinary_bag_complete: bool,
    pub ordinary_rows: &'a [ExpertPlainObservedRow],
    pub fixed_plain_rows_verified: bool,
    pub fixed_lock_evidence_complete: bool,
    pub dark_cube_unlocked: bool,
    pub gold: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Expert2600141Error {
    UnsupportedRequest,
    WrongScope,
    UnsupportedRole,
    UnknownObservation,
    Locked,
    UnsupportedOrdinaryLayout,
    InsufficientDarkCube,
}

/// Expected observable facts for ONE source-proven operation. This is
/// not a new account ledger, current role value, or authority to write.
/// The caller must not use expected post-counts as a grant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Expert2600141Preview {
    actor: SharedMaterialActorScope,
    dark_before: u32,
    gold: u32,
}

impl Expert2600141Preview {
    pub fn actor(self) -> SharedMaterialActorScope {
        self.actor
    }

    /// Original fixed 3033 slot363 and one-unit cost10.
    pub fn dark_cube_cost(self) -> (SharedMaterialKind, u16, u32) {
        (SharedMaterialKind::Cube3033, 363, 10)
    }

    pub fn dark_cube_before(self) -> u32 {
        self.dark_before
    }

    pub fn dark_cube_expected_after(self) -> u32 {
        self.dark_before - 10
    }

    /// Exact ordinary source row in the original actual regression.
    pub fn ordinary_input_change(self) -> (u16, u32, u32, u32) {
        (233, EXPERT_2600141_INPUT, 3, 2)
    }

    /// Product gain1, existing ordinary stack7 -> 8; no new-slot guess.
    pub fn ordinary_product_change(self) -> (u16, u32, u32, u32) {
        (234, EXPERT_2600141_PRODUCT, 7, 8)
    }

    /// Existing native rank1 enchanter at this exact Lv63/exp0 fixture.
    /// Source Random.Next(2) permits 0 or 1; we never choose the draw.
    pub fn allowed_expert_gain(self) -> (u8, u8) {
        (0, 1)
    }

    pub fn unchanged_gold(self) -> u32 {
        self.gold
    }

    pub fn unchanged_rank_and_durability(self) -> (u8, u32) {
        (1, 300)
    }
}

/// Explicit single-quantity contract from original native formula and
/// actual inspected C238 fixture. The broader original recipe count1..999,
/// higher ranks, other materials or a new destination are not inferred.
pub fn preview_expert_2600141(
    balances: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    observed: Expert2600141Observation<'_>,
    body: &[u8],
) -> Result<Expert2600141Preview, Expert2600141Error> {
    use Expert2600141Error as E;
    if body.len() != 8
        || body[..4] != EXPERT_RECIPE_2600141.to_le_bytes()
        || body[4..6] != 1u16.to_le_bytes()
        || body[6..8] != u16::MAX.to_le_bytes()
    {
        return Err(E::UnsupportedRequest);
    }
    if balances.scope() != expected.account || observed.actor != expected {
        return Err(E::WrongScope);
    }
    if !observed.current_owner_verified
        || !observed.town_phase
        || observed.character_level != 63
        || observed.expert_job != 1
        || observed.expert_rank != 1
        || observed.expert_exp != 0
        || observed.machine_rank != 1
        || observed.durability != 300
        || !observed.learned_recipes.contains(&EXPERT_RECIPE_2600141)
        || observed.gold > i32::MAX as u32
    {
        return Err(E::UnsupportedRole);
    }
    if !observed.ordinary_bag_complete
        || !observed.fixed_plain_rows_verified
        || !observed.fixed_lock_evidence_complete
        || observed
            .ordinary_rows
            .iter()
            .any(|row| !row.plain_metadata_verified)
    {
        return Err(E::UnknownObservation);
    }
    if !observed.dark_cube_unlocked || observed.ordinary_rows.iter().any(|row| row.locked) {
        return Err(E::Locked);
    }
    // Closed actual values and ordinary positions. No bulk, misplaced fixed
    // row, duplicated row, alternative stack order or empty destination.
    // These two rows are separate from the actual account material pool.
    if observed.ordinary_rows.len() != 2
        || !observed
            .ordinary_rows
            .iter()
            .any(|row| row.slot == 233 && row.item == EXPERT_2600141_INPUT && row.quantity == 3)
        || !observed
            .ordinary_rows
            .iter()
            .any(|row| row.slot == 234 && row.item == EXPERT_2600141_PRODUCT && row.quantity == 7)
    {
        return Err(E::UnsupportedOrdinaryLayout);
    }
    let dark_before = balances.quantity(SharedMaterialKind::Cube3033);
    if dark_before < 10 {
        return Err(E::InsufficientDarkCube);
    }
    Ok(Expert2600141Preview {
        actor: expected,
        dark_before,
        gold: observed.gold,
    })
}
