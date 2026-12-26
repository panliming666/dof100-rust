//! Original 100CN pet form, food metadata and read-only XP display.
//! No egg hatching, pet growth, feeding, XP credit, consumption,
//! equipment, quest, state mutation or network implementation.

/// Raw eight-field source row plus its original source-array ordinal. Zero
/// maximum is explicitly unknown in the source, not an inferred level cap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPetFormRawMetadata {
    pub source_ordinal: u16,
    pub template: u32,
    pub raw_species: u32,
    pub egg: bool,
    pub raw_start_level: u8,
    pub raw_maximum_level: u8,
    pub raw_output: u32,
    pub raw_evolution_level: u8,
    pub raw_quest_flag: bool,
}

const fn row(source_ordinal: u16, fields: [u32; 8]) -> OriginalPetFormRawMetadata {
    OriginalPetFormRawMetadata {
        source_ordinal,
        template: fields[0],
        raw_species: fields[1],
        egg: fields[2] != 0,
        raw_start_level: fields[3] as u8,
        raw_maximum_level: fields[4] as u8,
        raw_output: fields[5],
        raw_evolution_level: fields[6] as u8,
        raw_quest_flag: fields[7] != 0,
    }
}

#[path = "native_pet_form_catalog_data.rs"]
mod data;

/// Original source observations, sorted by unique template for lookup,
/// with original ordinal retained (not a model of source runtime order).
pub fn original_pet_form_raw_catalog() -> &'static [OriginalPetFormRawMetadata] {
    &data::RAW_FORMS
}

pub fn original_pet_form_raw_metadata(template: u32) -> Option<OriginalPetFormRawMetadata> {
    data::RAW_FORMS
        .binary_search_by_key(&template, |row| row.template)
        .ok()
        .map(|index| data::RAW_FORMS[index])
}

/// Original source resolves precisely these four static egg row metadata
/// conflicts. The before/after numbers are evidence only, not a hatch plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPetFormSourceCorrection {
    pub egg_template: u32,
    pub original_species: u32,
    pub original_output: u32,
    pub source_resolved_species: u32,
    pub source_resolved_output: u32,
}

pub const ORIGINAL_PET_FORM_SOURCE_CORRECTIONS: [OriginalPetFormSourceCorrection; 4] = [
    OriginalPetFormSourceCorrection {
        egg_template: 2681358,
        original_species: 87,
        original_output: 0,
        source_resolved_species: 88,
        source_resolved_output: 2681359,
    },
    OriginalPetFormSourceCorrection {
        egg_template: 2747354,
        original_species: 218,
        original_output: 0,
        source_resolved_species: 219,
        source_resolved_output: 63291,
    },
    OriginalPetFormSourceCorrection {
        egg_template: 100330807,
        original_species: 20001,
        original_output: 0,
        source_resolved_species: 20000,
        source_resolved_output: 100330806,
    },
    OriginalPetFormSourceCorrection {
        egg_template: 100980071,
        original_species: 565,
        original_output: 0,
        source_resolved_species: 565,
        source_resolved_output: 100990088,
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPetFormSourceMetadata {
    pub raw: OriginalPetFormRawMetadata,
    pub source_resolved_species: u32,
    pub source_resolved_output: u32,
    pub source_correction: Option<OriginalPetFormSourceCorrection>,
}

/// Static no-MOD C# source data with the exact independently confirmed
/// four load-time corrected pairs. No state or actual pet is read.
pub fn original_pet_form_source_metadata(template: u32) -> Option<OriginalPetFormSourceMetadata> {
    let raw = original_pet_form_raw_metadata(template)?;
    let correction = ORIGINAL_PET_FORM_SOURCE_CORRECTIONS
        .iter()
        .copied()
        .find(|entry| entry.egg_template == template);
    Some(OriginalPetFormSourceMetadata {
        raw,
        source_resolved_species: correction
            .map_or(raw.raw_species, |row| row.source_resolved_species),
        source_resolved_output: correction.map_or(raw.raw_output, |row| row.source_resolved_output),
        source_correction: correction,
    })
}

impl OriginalPetFormRawMetadata {
    pub const fn observed_maximum_level(self) -> Option<u8> {
        if self.raw_maximum_level == 0 {
            None
        } else {
            Some(self.raw_maximum_level)
        }
    }
}

/// Entire original raw threshold table, including its six trailing rows
/// beyond the highest current observed ordinary form max of 50. Nothing
/// here extends that cap, awards XP, or interprets out-of-range levels.
pub const ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS: [u32; 55] = [
    2, 5, 9, 15, 23, 33, 44, 57, 71, 88, 106, 126, 148, 171, 196, 223, 252, 283, 315, 350, 388,
    429, 472, 517, 565, 615, 668, 725, 785, 849, 918, 993, 1073, 1158, 1245, 1335, 1430, 1532,
    1642, 1759, 1879, 2011, 2151, 2301, 2464, 2639, 2829, 3049, 3294, 3564, 3879, 4229, 4629, 5079,
    5579,
];

/// Read-only display derived from a given cumulative XP and the current
/// original form. This is not a saved level, growth transaction or evolution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalPetExperienceDisplay {
    pub level: u8,
    pub level_floor: u32,
    pub next_level_threshold: Option<u32>,
}

/// Derive the displayed level and cumulative thresholds for a known non-egg
/// form with an explicit start and maximum. Values below its starting floor
/// are outside this display contract; unknown metadata is not repaired.
/// XP beyond the maximum never opens additional levels or changes the XP.
pub fn original_pet_experience_display(
    template: u32,
    cumulative_exp: u32,
) -> Option<OriginalPetExperienceDisplay> {
    let form = original_pet_form_raw_metadata(template)?;
    let start = form.raw_start_level;
    let maximum = form.observed_maximum_level()?;
    if form.egg || start == 0 || start > maximum {
        return None;
    }
    let thresholds =
        ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS.get(..usize::from(maximum - 1))?;
    let floor = |level: u8| {
        if level == 1 {
            Some(0)
        } else {
            thresholds.get(usize::from(level - 2)).copied()
        }
    };
    if cumulative_exp < floor(start)? {
        return None;
    }
    let reached = thresholds.partition_point(|&threshold| threshold <= cumulative_exp);
    let level = u8::try_from(reached + 1).ok()?;
    Some(OriginalPetExperienceDisplay {
        level,
        level_floor: floor(level)?,
        next_level_threshold: thresholds.get(reached).copied(),
    })
}

/// Original GiftCatalog static pet consumable IDs only. No quantity
/// consumption, nutritional value or actual food effect inferred.
pub const ORIGINAL_PET_FOOD_TEMPLATES: [u32; 3] = [24, 25, 26];

pub const fn is_original_pet_food_template(template: u32) -> bool {
    matches!(template, 24..=26)
}
