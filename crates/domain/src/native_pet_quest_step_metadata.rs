//! Current CN100 original pet quest Step declarations from PetProgress.cs.
//! Raw metadata only, no selection, progress, evolution, costs or permissions.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PetQuestSourceStep {
    pub quest: u32,
    pub current_species: u32,
    pub minimum_pet_level: u32,
    pub next_species: u32,
    pub dungeon: u32,
    pub material: u32,
    pub material_count: u32,
}

const fn step(
    quest: u32,
    current_species: u32,
    minimum_pet_level: u32,
    next_species: u32,
    dungeon: u32,
    material: u32,
    material_count: u32,
) -> PetQuestSourceStep {
    PetQuestSourceStep {
        quest,
        current_species,
        minimum_pet_level,
        next_species,
        dungeon,
        material,
        material_count,
    }
}

// Zero fields are exact original empty declarations, not default eligibility.
static STEPS: [PetQuestSourceStep; 13] = [
    step(2102, 2, 32, 3, 153, 0, 0),
    step(2104, 5, 36, 6, 42, 0, 0),
    step(2105, 7, 15, 8, 7, 0, 0),
    step(2108, 10, 35, 11, 153, 0, 0),
    step(2109, 13, 35, 0, 0, 0, 0),
    step(2110, 13, 35, 0, 0, 0, 0),
    step(2111, 13, 35, 14, 21, 0, 0),
    step(2112, 23, 30, 24, 0, 1065, 5),
    step(20624, 151, 10, 152, 0, 2749454, 100),
    step(20625, 152, 15, 154, 0, 2749454, 70),
    step(20626, 152, 15, 156, 0, 2749454, 70),
    step(20627, 152, 15, 153, 0, 2749454, 40),
    step(20628, 152, 15, 155, 0, 2749454, 40),
];

pub fn pet_quest_source_steps() -> &'static [PetQuestSourceStep] {
    &STEPS
}

pub fn pet_quest_source_step(quest: u32) -> Option<&'static PetQuestSourceStep> {
    let index = STEPS.binary_search_by_key(&quest, |step| step.quest).ok()?;
    STEPS.get(index)
}
