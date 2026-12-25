//! Closed original C# effective ordinary material *row observation* for
//! two warehouse regression templates. No native bag restoration, transfer,
//! cargo eligibility, pickup, resynchronization, or storage operation.

pub const ORIGINAL_MATERIAL_FIRST_SLOT: u16 = 121;
pub const ORIGINAL_MATERIAL_LAST_CATEGORY_SLOT: u16 = 176;
pub const ORIGINAL_NO_MOD_EFFECTIVE_STACK_CAP: u64 = i32::MAX as u64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalMaterialSource {
    OrdinaryWorldMaterial,
    OrdinaryStoryFragment,
}

/// Observed binding text in the original runtime embedded binding table.
/// This value alone is not sufficient to decide any storage operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalRuntimeBindingObservation {
    Free,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPickupCargoMaterialMetadata {
    template: u32,
    source: OriginalMaterialSource,
}

impl OriginalPickupCargoMaterialMetadata {
    pub const fn lookup(template: u32) -> Option<Self> {
        let source = match template {
            3221 => OriginalMaterialSource::OrdinaryWorldMaterial,
            3300 => OriginalMaterialSource::OrdinaryStoryFragment,
            _ => return None,
        };
        Some(Self { template, source })
    }

    pub const fn template(self) -> u32 {
        self.template
    }
    pub const fn source(self) -> OriginalMaterialSource {
        self.source
    }
    pub const fn binding_observation(self) -> OriginalRuntimeBindingObservation {
        OriginalRuntimeBindingObservation::Free
    }
    /// Effective C# StackCapacity fallback in unmodified ordinary rules.
    /// This is not a claim of the unavailable raw PVF STK stack limit.
    pub const fn effective_no_mod_stack_cap(self) -> u64 {
        ORIGINAL_NO_MOD_EFFECTIVE_STACK_CAP
    }
    pub const fn category_bounds(self) -> (u16, u16) {
        (
            ORIGINAL_MATERIAL_FIRST_SLOT,
            ORIGINAL_MATERIAL_LAST_CATEGORY_SLOT,
        )
    }

    pub fn observed_physical_bounds(self, extra_slots: u16) -> Option<(u16, u16)> {
        if !matches!(extra_slots, 0 | 8 | 16 | 24) {
            return None;
        }
        Some((
            ORIGINAL_MATERIAL_FIRST_SLOT,
            ORIGINAL_MATERIAL_LAST_CATEGORY_SLOT.min(152 + extra_slots),
        ))
    }
}

/// Explicit single physical material row under the ordinary no-MOD rules.
/// Unknown metadata/lock/rule scope cannot be repaired or defaulted here.
/// Merely constructing this input does not establish current ownership.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPickupCargoMaterialRowObservation {
    pub template: u32,
    pub slot: u16,
    pub quantity: u64,
    pub expansion_extra_slots: u16,
    pub locked: Option<bool>,
    pub original_no_mod_rules_verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalPickupCargoMaterialObservationError {
    UnknownTemplate,
    UnverifiedSourceRules,
    UnknownLockState,
    InvalidExpansion,
    InvalidPhysicalSlot,
    InvalidQuantity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOriginalPickupCargoMaterialRow {
    metadata: OriginalPickupCargoMaterialMetadata,
    slot: u16,
    quantity: u64,
    locked: bool,
    expansion_extra_slots: u16,
}

impl ObservedOriginalPickupCargoMaterialRow {
    pub fn metadata(self) -> OriginalPickupCargoMaterialMetadata {
        self.metadata
    }
    pub fn slot(self) -> u16 {
        self.slot
    }
    pub fn quantity(self) -> u64 {
        self.quantity
    }
    pub fn locked(self) -> bool {
        self.locked
    }
    pub fn expansion_extra_slots(self) -> u16 {
        self.expansion_extra_slots
    }
}

/// Read-only row validation. A valid locked row is faithfully reported as
/// locked; neither a free binding nor a valid row authorizes transfer.
pub fn observe_original_pickup_cargo_material_row(
    observation: OriginalPickupCargoMaterialRowObservation,
) -> Result<ObservedOriginalPickupCargoMaterialRow, OriginalPickupCargoMaterialObservationError> {
    use OriginalPickupCargoMaterialObservationError as E;
    let metadata = OriginalPickupCargoMaterialMetadata::lookup(observation.template)
        .ok_or(E::UnknownTemplate)?;
    if !observation.original_no_mod_rules_verified {
        return Err(E::UnverifiedSourceRules);
    }
    let locked = observation.locked.ok_or(E::UnknownLockState)?;
    let (first, last) = metadata
        .observed_physical_bounds(observation.expansion_extra_slots)
        .ok_or(E::InvalidExpansion)?;
    if !(first..=last).contains(&observation.slot) {
        return Err(E::InvalidPhysicalSlot);
    }
    if observation.quantity == 0 || observation.quantity > metadata.effective_no_mod_stack_cap() {
        return Err(E::InvalidQuantity);
    }
    Ok(ObservedOriginalPickupCargoMaterialRow {
        metadata,
        slot: observation.slot,
        quantity: observation.quantity,
        locked,
        expansion_extra_slots: observation.expansion_extra_slots,
    })
}
