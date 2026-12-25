//! Closed synthetic layout comparison only. Not an equipment operation.
//! No player, pet identity, eligibility, storage or packet authority.

use crate::native_pet_artifact_metadata::{
    original_pet_artifact_metadata, PetArtifactRawColor,
};

/// Complete synthetic artifact-only layout; every position is explicitly present.
/// None describes an empty synthetic position, never a missing observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntheticArtifactLayout {
    pub bag: [Option<u32>; 56],
    pub worn: [Option<u32>; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactLayoutSlot {
    Bag(u16),
    Worn(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WornTarget {
    Explicit {
        slot: u16,
        expected: Option<u32>,
    },
    ExistingSameColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyBagTarget {
    Explicit(u16),
    FirstEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntheticLayoutQuery {
    BagToWorn {
        bag_slot: u16,
        template: u32,
        target: WornTarget,
    },
    WornToEmptyBag {
        worn_slot: u16,
        template: u32,
        target: EmptyBagTarget,
    },
}

/// Two-position comparison, not permission, an applied change or a receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtifactLayoutDifference {
    pub source: ArtifactLayoutSlot,
    pub destination: ArtifactLayoutSlot,
    pub source_before: Option<u32>,
    pub destination_before: Option<u32>,
    pub source_after: Option<u32>,
    pub destination_after: Option<u32>,
}

fn color(template: u32) -> Option<PetArtifactRawColor> {
    Some(original_pet_artifact_metadata(template)?.raw_color)
}

fn bag_index(slot: u16) -> Option<usize> {
    (160..=215).contains(&slot).then(|| usize::from(slot - 160))
}

fn worn_index(slot: u16) -> Option<usize> {
    (27..=29).contains(&slot).then(|| usize::from(slot - 27))
}

fn closed_layout(layout: &SyntheticArtifactLayout) -> Option<()> {
    let mut worn_colors = Vec::new();
    for &template in layout.bag.iter().flatten() {
        color(template)?;
    }
    for &template in layout.worn.iter().flatten() {
        let group = color(template)?;
        if worn_colors.contains(&group) {
            return None;
        }
        worn_colors.push(group);
    }
    Some(())
}

fn difference(
    source: ArtifactLayoutSlot,
    destination: ArtifactLayoutSlot,
    incoming: u32,
    previous: Option<u32>,
) -> ArtifactLayoutDifference {
    ArtifactLayoutDifference {
        source,
        destination,
        source_before: Some(incoming),
        destination_before: previous,
        source_after: previous,
        destination_after: Some(incoming),
    }
}

/// Compare complete hypothetical layouts within the independently observed
/// original same-color/empty-position subset. The input remains unchanged.
/// The original pet and role eligibility checks are deliberately not modeled.
pub fn describe_artifact_layout_difference(
    layout: &SyntheticArtifactLayout,
    query: SyntheticLayoutQuery,
) -> Option<ArtifactLayoutDifference> {
    closed_layout(layout)?;
    match query {
        SyntheticLayoutQuery::BagToWorn {
            bag_slot,
            template,
            target,
        } => {
            if layout.bag[bag_index(bag_slot)?] != Some(template) {
                return None;
            }
            let group = color(template)?;
            let existing = layout
                .worn
                .iter()
                .position(|item| item.and_then(color) == Some(group));
            let index = match target {
                WornTarget::Explicit { slot, expected } => {
                    let index = worn_index(slot)?;
                    if layout.worn[index] != expected {
                        return None;
                    }
                    index
                }
                WornTarget::ExistingSameColor => existing?,
            };
            if existing.is_some_and(|position| position != index)
                || layout.worn[index].is_some_and(|item| color(item) != Some(group))
                || layout.worn[index] == Some(template)
            {
                return None;
            }
            Some(difference(
                ArtifactLayoutSlot::Bag(bag_slot),
                ArtifactLayoutSlot::Worn(27 + index as u16),
                template,
                layout.worn[index],
            ))
        }
        SyntheticLayoutQuery::WornToEmptyBag {
            worn_slot,
            template,
            target,
        } => {
            if layout.worn[worn_index(worn_slot)?] != Some(template) {
                return None;
            }
            let index = match target {
                EmptyBagTarget::Explicit(slot) => bag_index(slot)?,
                EmptyBagTarget::FirstEmpty => layout.bag.iter().position(Option::is_none)?,
            };
            if layout.bag[index].is_some() {
                return None;
            }
            Some(difference(
                ArtifactLayoutSlot::Worn(worn_slot),
                ArtifactLayoutSlot::Bag(160 + index as u16),
                template,
                None,
            ))
        }
    }
}
