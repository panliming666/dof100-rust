//! Original medal catalog numeric metadata, read-only.
//! C# medal-daphne.json f05a2150 Flags and equipment-meta.json.gz
//! 232d3b00, described by CharStore.MedalDaphne.cs a31087ba.
//! No gem, offer, effect, equipment or role operation.

pub const SOURCE_ROW_COUNT: usize = 48;

const ROWS: &[(u32, bool, u8, u8)] = &[
    (100380017, false, 50, 0),
    (100380018, false, 50, 1),
    (100380019, false, 50, 2),
    (100380020, false, 50, 3),
    (100380021, false, 50, 0),
    (100380022, false, 50, 0),
    (100380023, false, 50, 0),
    (100380024, false, 50, 0),
    (100380025, false, 50, 0),
    (100380026, false, 50, 1),
    (100380027, false, 50, 1),
    (100380028, false, 50, 1),
    (100380029, false, 50, 1),
    (100380030, false, 50, 1),
    (100380031, false, 50, 2),
    (100380032, false, 50, 2),
    (100380033, false, 50, 2),
    (100380034, false, 50, 2),
    (100380035, false, 50, 2),
    (100380036, false, 50, 2),
    (100380037, false, 50, 2),
    (100380038, false, 50, 3),
    (100380039, false, 50, 3),
    (100380040, false, 50, 3),
    (100380041, false, 50, 3),
    (100380042, false, 50, 3),
    (100380043, false, 50, 3),
    (100380044, false, 50, 3),
    (100380045, false, 50, 3),
    (100380046, false, 50, 3),
    (100380047, false, 50, 3),
    (100380048, false, 50, 3),
    (100380049, false, 50, 3),
    (100380050, false, 50, 3),
    (100380051, false, 50, 6),
    (100380052, false, 50, 6),
    (100380053, false, 50, 6),
    (100380054, false, 50, 6),
    (100380055, false, 50, 6),
    (100380056, false, 50, 6),
    (100380057, false, 50, 6),
    (100380058, false, 50, 6),
    (100380059, false, 50, 6),
    (100380060, false, 50, 6),
    (100380061, false, 50, 6),
    (100380062, false, 50, 6),
    (100380063, false, 50, 6),
    (500380000, true, 17, 6),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MedalMetadata {
    pub item_template: u32,
    /// Raw source Flags value; not an interpreted eligibility flag.
    pub raw_flag: bool,
    pub raw_level: u8,
    pub raw_rarity: u8,
}

fn describe(
    (item_template, raw_flag, raw_level, raw_rarity): (u32, bool, u8, u8),
) -> MedalMetadata {
    MedalMetadata {
        item_template,
        raw_flag,
        raw_level,
        raw_rarity,
    }
}

pub fn entries() -> impl ExactSizeIterator<Item = MedalMetadata> {
    ROWS.iter().copied().map(describe)
}

/// Known source template IDs only. Other categories and unknown IDs
/// do not fall back, and no permission or equipment state is inferred.
pub fn metadata(item_template: u32) -> Option<MedalMetadata> {
    let index = ROWS
        .binary_search_by_key(&item_template, |row| row.0)
        .ok()?;
    Some(describe(ROWS[index]))
}

/// Numeric result of an explicitly observed medal fallback branch.
/// `missing` reports only whether this fallback marks missing; it does not
/// clear or authorize any other observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MedalFameFallback {
    pub points: i32,
    pub missing: bool,
}

/// C# GrowthDungeons.WornFame.cs (f7730e5e), lines 76–78.
/// The caller already established that the fallback branch was reached.
/// Only the raw rarity-to-points value is described here.
pub const fn observed_medal_fame_fallback(rarity: i32) -> MedalFameFallback {
    let points = match rarity {
        0 => 20,
        1 => 40,
        2 => 60,
        3 => 80,
        6 => 100,
        4 => 120,
        _ => 0,
    };
    MedalFameFallback {
        points,
        missing: points == 0,
    }
}

/// Explicit resource bounds for this synthetic subtotal tool, not original
/// gameplay socket or item limits.
pub const MEDAL_GEM_OBSERVATION_LIMIT: usize = 64;
pub const MEDAL_GEM_ATTRIBUTE_LIMIT: usize = 64;

/// Caller-supplied classification only. This does not perform, imply or
/// observe an actual item lookup or compatibility decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreclassifiedMedalAttributes<'a> {
    Unknown,
    Incompatible,
    Compatible(&'a [&'a str]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedMedalGem<'a> {
    /// Synthetic marker used only for the original nonpositive empty case.
    pub occupancy_marker: i32,
    pub attributes: PreclassifiedMedalAttributes<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedMedalGemFameSubtotal {
    pub subtotal: u32,
    pub missing: bool,
}

/// Synthetic subtotal from accepted GrowthDungeons.WornFame.cs blob
/// f7730e5efe8b6a33bcfb72c6ae9604e9355febc8, lines 83–94.
///
/// Process only preclassified observations, in order. A rejected or unknown
/// observation does not change the set of already accepted attributes.
/// Compare the supplied strings exactly (ordinal equality for valid text).
/// Duplicates within a single observation do not count twice; only overlap
/// with an earlier accepted observation excludes the new contribution.
/// None means the finite tool input domain or numeric range was exceeded.
/// This neither models nor authorizes any equipment or role operation.
pub fn observed_medal_gem_fame_subtotal(
    observations: &[ObservedMedalGem<'_>],
    initial_missing: bool,
) -> Option<ObservedMedalGemFameSubtotal> {
    if observations.len() > MEDAL_GEM_OBSERVATION_LIMIT {
        return None;
    }
    let mut accepted = std::collections::BTreeSet::<&str>::new();
    let mut missing = initial_missing;
    let mut subtotal = 0_i32;
    for observation in observations {
        if observation.occupancy_marker <= 0 {
            continue;
        }
        let PreclassifiedMedalAttributes::Compatible(attributes) = observation.attributes else {
            missing = true;
            continue;
        };
        if attributes.len() > MEDAL_GEM_ATTRIBUTE_LIMIT {
            return None;
        }
        if attributes
            .iter()
            .any(|attribute| accepted.contains(*attribute))
        {
            missing = true;
            continue;
        }
        subtotal = subtotal.checked_add(20)?;
        accepted.extend(attributes.iter().copied());
    }
    Some(ObservedMedalGemFameSubtotal {
        subtotal: u32::try_from(subtotal).ok()?,
        missing,
    })
}

/// Base medal fame only, for the complete 47 ordinary source descriptors.
/// Fixed fd72 GrowthDungeons.Gear.Pvf.cs 47b90982 (917 explicit ranges)
/// and AradRoster.Gear.Pvf.cs b0b4c689 (29433 GearPower ranges) both
/// have no matching range for any of these 47 ordinary flags. The known
/// rarity fallback is therefore exact when no ModCatalog.Flag override
/// was independently observed. This is not total worn fame, compatibility,
/// ownership, equipment eligibility or a user-supplied admission fact.
pub fn observed_ordinary_medal_base_fame(
    item_template: u32,
    source_mod_override_absent: Option<bool>,
) -> Option<MedalFameFallback> {
    if source_mod_override_absent != Some(true) {
        return None;
    }
    let medal = metadata(item_template)?;
    if medal.raw_flag || !(100380017..=100380063).contains(&item_template) {
        return None;
    }
    Some(observed_medal_fame_fallback(i32::from(medal.raw_rarity)))
}

#[cfg(test)]
mod ordinary_base_fame_tests {
    use super::*;

    #[test]
    fn all_47_public_ordinary_flags_have_fixed_base_fallback() {
        // Literal source row sequence from medal-daphne.json and equipment
        // metadata, independent of the Rust lookup under comparison.
        let expected = [
            20, 40, 60, 80, 20, 20, 20, 20, 20, 40, 40, 40, 40, 40, 60, 60, 60, 60, 60, 60, 60, 80,
            80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 100, 100, 100, 100, 100, 100, 100, 100,
            100, 100, 100, 100, 100,
        ];
        assert_eq!(expected.len(), 47);
        for (id, points) in (100380017..=100380063).zip(expected) {
            assert_eq!(
                observed_ordinary_medal_base_fame(id, Some(true)),
                Some(MedalFameFallback {
                    points,
                    missing: false
                })
            );
        }
    }

    #[test]
    fn absent_override_observation_and_nonordinary_flags_never_infer_base() {
        for id in [0, 100380016, 100380064, 500380000, 260923001, u32::MAX] {
            assert_eq!(observed_ordinary_medal_base_fame(id, Some(true)), None);
        }
        for override_absent in [None, Some(false)] {
            assert_eq!(
                observed_ordinary_medal_base_fame(100380017, override_absent),
                None
            );
            assert_eq!(
                observed_ordinary_medal_base_fame(100380063, override_absent),
                None
            );
        }
    }
}
