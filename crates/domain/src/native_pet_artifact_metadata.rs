//! Original 100CN pet artifact numeric metadata and static slot observation.
//! No equip/unequip, color replacement, active effects, eligibility check,
//! role state, mail, storage or packet implementation.

/// Raw original group field; never implies an equipment position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PetArtifactRawColor {
    Red,
    Blue,
    Green,
}

/// Exact original numeric descriptors. These raw values do not prove
/// equipment eligibility, effect activation or any particular worn slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPetArtifactMetadata {
    pub template: u32,
    pub raw_color: PetArtifactRawColor,
    pub raw_owner_level: u32,
    pub raw_pet_level: u32,
    pub raw_fame: u32,
    pub raw_experience_rate: u32,
    pub raw_first_species: u32,
    pub raw_second_species: u32,
}

const fn artifact(
    template: u32,
    color: PetArtifactRawColor,
    fields: [u32; 6],
) -> OriginalPetArtifactMetadata {
    OriginalPetArtifactMetadata {
        template,
        raw_color: color,
        raw_owner_level: fields[0],
        raw_pet_level: fields[1],
        raw_fame: fields[2],
        raw_experience_rate: fields[3],
        raw_first_species: fields[4],
        raw_second_species: fields[5],
    }
}

// Numeric source observations from PetArtifacts.Pvf.cs (blob
// 348f90d1763994d766805e5436227a7e38105f1f), sorted by actual template.
const ORIGINAL_ARTIFACTS: [OriginalPetArtifactMetadata; 236] = {
    use PetArtifactRawColor::{Blue, Green, Red};
    [
        artifact(63500, Red, [0, 10, 21, 10, 0, 0]),
        artifact(63501, Red, [0, 5, 21, 0, 0, 0]),
        artifact(63502, Red, [0, 10, 21, 0, 0, 0]),
        artifact(63503, Red, [0, 10, 21, 0, 0, 0]),
        artifact(63504, Red, [0, 15, 21, 0, 0, 0]),
        artifact(63505, Red, [0, 20, 21, 0, 0, 0]),
        artifact(63506, Red, [0, 20, 21, 0, 0, 0]),
        artifact(63507, Red, [0, 25, 21, 0, 0, 0]),
        artifact(63508, Red, [0, 30, 21, 0, 0, 0]),
        artifact(63509, Red, [0, 30, 21, 0, 0, 0]),
        artifact(63510, Red, [0, 35, 21, 0, 0, 0]),
        artifact(63511, Red, [0, 40, 21, 0, 0, 0]),
        artifact(63512, Red, [0, 40, 21, 0, 0, 0]),
        artifact(63513, Red, [0, 45, 21, 0, 0, 0]),
        artifact(63514, Red, [0, 50, 21, 0, 0, 0]),
        artifact(63515, Red, [0, 50, 21, 0, 0, 0]),
        artifact(63516, Red, [0, 55, 21, 0, 0, 0]),
        artifact(63517, Red, [0, 60, 21, 0, 0, 0]),
        artifact(63518, Red, [0, 60, 21, 0, 0, 0]),
        artifact(63519, Red, [0, 3, 21, 0, 0, 0]),
        artifact(63520, Red, [0, 8, 21, 0, 0, 0]),
        artifact(63521, Red, [0, 18, 21, 0, 0, 0]),
        artifact(63522, Red, [0, 10, 21, 0, 0, 0]),
        artifact(63523, Red, [0, 20, 21, 0, 0, 0]),
        artifact(63524, Red, [0, 30, 21, 0, 0, 0]),
        artifact(63525, Red, [0, 40, 21, 0, 0, 0]),
        artifact(63526, Red, [0, 50, 21, 0, 0, 0]),
        artifact(64000, Blue, [0, 10, 21, 10, 0, 0]),
        artifact(64001, Blue, [0, 15, 21, 0, 0, 0]),
        artifact(64002, Blue, [0, 20, 21, 0, 0, 0]),
        artifact(64003, Blue, [0, 20, 21, 0, 0, 0]),
        artifact(64004, Blue, [0, 25, 21, 0, 0, 0]),
        artifact(64005, Blue, [0, 30, 21, 0, 0, 0]),
        artifact(64006, Blue, [0, 30, 21, 0, 0, 0]),
        artifact(64007, Blue, [0, 35, 21, 0, 0, 0]),
        artifact(64008, Blue, [0, 40, 21, 0, 0, 0]),
        artifact(64009, Blue, [0, 40, 21, 0, 0, 0]),
        artifact(64010, Blue, [0, 45, 21, 0, 0, 0]),
        artifact(64011, Blue, [0, 50, 21, 0, 0, 0]),
        artifact(64012, Blue, [0, 50, 21, 0, 0, 0]),
        artifact(64013, Blue, [0, 13, 21, 0, 0, 0]),
        artifact(64014, Blue, [0, 28, 21, 0, 0, 0]),
        artifact(64015, Blue, [0, 10, 21, 0, 0, 0]),
        artifact(64016, Blue, [0, 20, 21, 0, 0, 0]),
        artifact(64017, Blue, [0, 30, 21, 0, 0, 0]),
        artifact(64018, Blue, [0, 40, 21, 0, 0, 0]),
        artifact(64019, Blue, [0, 50, 21, 0, 0, 0]),
        artifact(64500, Green, [0, 10, 21, 10, 0, 0]),
        artifact(64501, Green, [0, 20, 21, 0, 0, 0]),
        artifact(64502, Green, [0, 40, 21, 0, 0, 0]),
        artifact(64503, Green, [0, 30, 21, 0, 0, 0]),
        artifact(64505, Green, [0, 50, 21, 0, 0, 0]),
        artifact(64506, Green, [70, 1, 21, 0, 0, 0]),
        artifact(2680000, Blue, [0, 40, 21, 0, 0, 0]),
        artifact(2747155, Red, [10, 0, 30, 0, 0, 0]),
        artifact(2747156, Red, [10, 0, 30, 0, 0, 0]),
        artifact(2747157, Red, [20, 0, 30, 0, 0, 0]),
        artifact(2747158, Red, [20, 0, 30, 0, 0, 0]),
        artifact(2747159, Red, [30, 0, 30, 0, 0, 0]),
        artifact(2747160, Red, [30, 0, 30, 0, 0, 0]),
        artifact(2747161, Red, [40, 0, 30, 0, 0, 0]),
        artifact(2747162, Red, [40, 0, 30, 0, 0, 0]),
        artifact(2747163, Red, [40, 0, 30, 0, 0, 0]),
        artifact(2747164, Red, [40, 0, 30, 0, 0, 0]),
        artifact(2747165, Red, [40, 0, 41, 0, 0, 0]),
        artifact(2747166, Red, [40, 0, 41, 0, 0, 0]),
        artifact(2747167, Red, [40, 0, 41, 0, 0, 0]),
        artifact(2747168, Red, [40, 0, 54, 0, 0, 0]),
        artifact(2747169, Red, [40, 0, 54, 0, 0, 0]),
        artifact(2747170, Blue, [10, 0, 21, 0, 0, 0]),
        artifact(2747171, Blue, [10, 0, 21, 0, 0, 0]),
        artifact(2747172, Blue, [20, 0, 21, 0, 0, 0]),
        artifact(2747173, Blue, [20, 0, 21, 0, 0, 0]),
        artifact(2747174, Blue, [30, 0, 21, 0, 0, 0]),
        artifact(2747175, Blue, [30, 0, 21, 0, 0, 0]),
        artifact(2747176, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747177, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747178, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747179, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747180, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747181, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747182, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747183, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747184, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(2747185, Green, [10, 0, 30, 0, 0, 0]),
        artifact(2747186, Green, [10, 0, 30, 0, 0, 0]),
        artifact(2747187, Green, [30, 0, 30, 0, 0, 0]),
        artifact(2747188, Green, [30, 0, 30, 0, 0, 0]),
        artifact(2747189, Green, [30, 0, 30, 0, 0, 0]),
        artifact(2747190, Green, [30, 0, 30, 0, 0, 0]),
        artifact(2747191, Green, [40, 0, 30, 0, 0, 0]),
        artifact(2747192, Green, [40, 0, 30, 0, 0, 0]),
        artifact(2747193, Green, [40, 0, 41, 0, 0, 0]),
        artifact(2747194, Green, [40, 0, 21, 0, 0, 0]),
        artifact(2747195, Green, [40, 0, 21, 0, 0, 0]),
        artifact(2747196, Green, [40, 0, 21, 0, 0, 0]),
        artifact(2747197, Green, [40, 0, 41, 0, 0, 0]),
        artifact(2747198, Green, [40, 0, 30, 0, 0, 0]),
        artifact(2747199, Green, [40, 0, 21, 0, 0, 0]),
        artifact(10006750, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006751, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006752, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006753, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006754, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006755, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006756, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006757, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006758, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006759, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006760, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006761, Red, [0, 0, 69, 0, 10027, 10028]),
        artifact(10006762, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006763, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006764, Green, [60, 0, 54, 0, 0, 0]),
        artifact(10006765, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006766, Green, [60, 0, 54, 0, 0, 0]),
        artifact(10006767, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006768, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006769, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006770, Green, [60, 0, 54, 0, 0, 0]),
        artifact(10006771, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006772, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006773, Green, [60, 0, 54, 0, 0, 0]),
        artifact(10006774, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006775, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006776, Green, [60, 0, 54, 0, 0, 0]),
        artifact(10006777, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006778, Blue, [60, 0, 69, 0, 0, 0]),
        artifact(10006779, Green, [60, 0, 30, 0, 0, 0]),
        artifact(10006780, Red, [50, 0, 41, 0, 0, 0]),
        artifact(10006781, Blue, [50, 0, 21, 0, 0, 0]),
        artifact(10006782, Green, [50, 0, 30, 0, 0, 0]),
        artifact(10006783, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006784, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006785, Green, [60, 0, 69, 0, 0, 0]),
        artifact(10006786, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006787, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006788, Green, [60, 0, 54, 0, 0, 0]),
        artifact(10006789, Blue, [0, 0, 21, 0, 10192, 0]),
        artifact(10006790, Red, [60, 0, 54, 0, 0, 0]),
        artifact(10006791, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006792, Green, [60, 0, 69, 0, 0, 0]),
        artifact(10006793, Red, [50, 0, 21, 0, 0, 0]),
        artifact(10006794, Blue, [50, 0, 21, 0, 0, 0]),
        artifact(10006795, Green, [50, 0, 21, 0, 0, 0]),
        artifact(10006796, Red, [60, 0, 69, 0, 0, 0]),
        artifact(10006797, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(10006798, Green, [60, 0, 30, 0, 0, 0]),
        artifact(100330618, Red, [60, 0, 54, 0, 0, 0]),
        artifact(100330619, Red, [60, 0, 54, 0, 0, 0]),
        artifact(100330620, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(100330621, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(100330622, Green, [60, 0, 30, 0, 0, 0]),
        artifact(100331125, Red, [40, 0, 41, 0, 0, 0]),
        artifact(100331126, Red, [40, 0, 30, 0, 0, 0]),
        artifact(100331127, Green, [40, 0, 41, 0, 0, 0]),
        artifact(100331128, Green, [40, 0, 21, 0, 0, 0]),
        artifact(100331129, Blue, [40, 0, 21, 0, 0, 0]),
        artifact(100331130, Blue, [40, 0, 41, 0, 0, 0]),
        artifact(100331158, Red, [60, 0, 69, 0, 0, 0]),
        artifact(100331159, Red, [60, 0, 69, 0, 0, 0]),
        artifact(100331180, Red, [60, 0, 54, 0, 0, 0]),
        artifact(100331181, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(100331182, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(100331183, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(100331184, Green, [60, 0, 21, 0, 0, 0]),
        artifact(100331185, Green, [60, 0, 54, 0, 0, 0]),
        artifact(100331186, Green, [60, 0, 54, 0, 0, 0]),
        artifact(400950000, Red, [50, 0, 54, 0, 0, 0]),
        artifact(400950001, Red, [60, 0, 54, 0, 0, 0]),
        artifact(400950002, Red, [50, 0, 54, 0, 0, 0]),
        artifact(400950003, Red, [50, 0, 41, 0, 0, 0]),
        artifact(400950004, Red, [50, 0, 54, 0, 0, 0]),
        artifact(400950005, Red, [50, 0, 54, 0, 0, 0]),
        artifact(400950006, Red, [60, 0, 69, 0, 0, 0]),
        artifact(400950007, Red, [60, 0, 41, 0, 0, 0]),
        artifact(400950010, Red, [1, 0, 54, 0, 0, 0]),
        artifact(400950011, Red, [1, 0, 54, 0, 0, 0]),
        artifact(400950012, Red, [1, 0, 69, 0, 0, 0]),
        artifact(400950013, Red, [60, 0, 30, 0, 0, 0]),
        artifact(400950014, Red, [60, 0, 30, 0, 0, 0]),
        artifact(400950015, Red, [60, 0, 41, 0, 0, 0]),
        artifact(400950016, Red, [60, 0, 41, 0, 0, 0]),
        artifact(400950017, Red, [60, 0, 41, 0, 0, 0]),
        artifact(400950018, Red, [60, 0, 54, 0, 0, 0]),
        artifact(400950019, Red, [1, 0, 54, 0, 0, 0]),
        artifact(400950020, Red, [60, 0, 69, 0, 0, 0]),
        artifact(400950021, Red, [60, 0, 69, 0, 0, 0]),
        artifact(400960000, Blue, [50, 0, 69, 0, 0, 0]),
        artifact(400960001, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(400960002, Blue, [50, 0, 21, 0, 0, 0]),
        artifact(400960003, Blue, [50, 0, 21, 0, 0, 0]),
        artifact(400960004, Blue, [50, 0, 21, 0, 0, 0]),
        artifact(400960005, Blue, [50, 0, 21, 0, 0, 0]),
        artifact(400960006, Blue, [60, 0, 54, 0, 0, 0]),
        artifact(400960007, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(400960010, Blue, [1, 0, 69, 0, 0, 0]),
        artifact(400960011, Blue, [60, 0, 30, 0, 0, 0]),
        artifact(400960012, Blue, [60, 0, 54, 0, 0, 0]),
        artifact(400960013, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(400960014, Blue, [60, 0, 21, 0, 0, 0]),
        artifact(400960015, Blue, [60, 0, 30, 0, 0, 0]),
        artifact(400960016, Blue, [60, 0, 54, 0, 0, 0]),
        artifact(400960017, Blue, [1, 0, 21, 0, 0, 0]),
        artifact(400960018, Blue, [60, 0, 69, 0, 0, 0]),
        artifact(400960019, Blue, [60, 0, 69, 0, 0, 0]),
        artifact(400970000, Green, [50, 0, 30, 0, 0, 0]),
        artifact(400970001, Green, [60, 0, 54, 0, 0, 0]),
        artifact(400970002, Green, [50, 0, 41, 0, 0, 0]),
        artifact(400970003, Green, [50, 0, 30, 0, 0, 0]),
        artifact(400970004, Green, [50, 0, 30, 0, 0, 0]),
        artifact(400970005, Green, [50, 0, 41, 0, 0, 0]),
        artifact(400970006, Green, [60, 0, 69, 0, 0, 0]),
        artifact(400970007, Green, [60, 0, 41, 0, 0, 0]),
        artifact(400970010, Green, [1, 0, 69, 0, 0, 0]),
        artifact(400970011, Green, [60, 0, 30, 0, 0, 0]),
        artifact(400970012, Green, [60, 0, 30, 0, 0, 0]),
        artifact(400970013, Green, [60, 0, 30, 0, 0, 0]),
        artifact(400970014, Green, [60, 0, 41, 0, 0, 0]),
        artifact(400970015, Green, [60, 0, 41, 0, 0, 0]),
        artifact(400970016, Green, [60, 0, 54, 0, 0, 0]),
        artifact(400970017, Green, [1, 0, 69, 0, 0, 0]),
        artifact(400970018, Green, [60, 0, 69, 0, 0, 0]),
        artifact(400970019, Green, [60, 0, 69, 0, 0, 0]),
        artifact(400990610, Red, [1, 0, 69, 0, 0, 0]),
        artifact(400990611, Red, [1, 0, 69, 0, 0, 0]),
        artifact(400990612, Red, [1, 0, 69, 0, 0, 0]),
        artifact(400990613, Blue, [1, 0, 69, 0, 0, 0]),
        artifact(400990614, Blue, [1, 0, 69, 0, 0, 0]),
        artifact(400990615, Green, [1, 0, 69, 0, 0, 0]),
        artifact(400990659, Red, [1, 0, 69, 0, 0, 0]),
        artifact(400990660, Red, [1, 0, 69, 0, 0, 0]),
        artifact(400990661, Blue, [1, 0, 69, 0, 0, 0]),
        artifact(400990662, Blue, [1, 0, 69, 0, 0, 0]),
        artifact(400990663, Green, [1, 0, 69, 0, 0, 0]),
        artifact(400990664, Green, [1, 0, 69, 0, 0, 0]),
    ]
};

pub fn original_pet_artifact_catalog() -> &'static [OriginalPetArtifactMetadata] {
    &ORIGINAL_ARTIFACTS
}

pub fn original_pet_artifact_metadata(template: u32) -> Option<OriginalPetArtifactMetadata> {
    ORIGINAL_ARTIFACTS
        .binary_search_by_key(&template, |row| row.template)
        .ok()
        .map(|index| ORIGINAL_ARTIFACTS[index])
}

pub const ORIGINAL_PET_ARTIFACT_BAG_BOUNDS: (u16, u16) = (160, 215);
pub const ORIGINAL_PET_ARTIFACT_WIRE_BOUNDS: (u16, u16) = (27, 29);

/// Separate symbolic worn-slot descriptor. Original source uses the
/// actual observed wire position plus1000; no default color order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPetArtifactWornSlot {
    pub wire_slot: u16,
    pub internal_slot: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalPetArtifactStorageSlot {
    Bag { internal_slot: u16 },
    Worn(OriginalPetArtifactWornSlot),
}

/// Classify an expressly observed worn-slot number, not a requested or
/// implied destination. No color, permission or equipment action is inferred.
pub const fn observe_pet_artifact_wire_slot(wire_slot: u16) -> Option<OriginalPetArtifactWornSlot> {
    if wire_slot >= 27 && wire_slot <= 29 {
        Some(OriginalPetArtifactWornSlot {
            wire_slot,
            internal_slot: 1000 + wire_slot,
        })
    } else {
        None
    }
}

/// Classify the internal artifact row slot space only. Neighboring creature
/// and food rows are not artifact rows; a raw wire slot is not an internal row.
pub const fn observe_pet_artifact_storage_slot(
    internal_slot: u16,
) -> Option<OriginalPetArtifactStorageSlot> {
    if internal_slot >= 160 && internal_slot <= 215 {
        Some(OriginalPetArtifactStorageSlot::Bag { internal_slot })
    } else if internal_slot >= 1027 && internal_slot <= 1029 {
        Some(OriginalPetArtifactStorageSlot::Worn(
            OriginalPetArtifactWornSlot {
                wire_slot: internal_slot - 1000,
                internal_slot,
            },
        ))
    } else {
        None
    }
}
