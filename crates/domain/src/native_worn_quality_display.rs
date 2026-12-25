//! Worn equipment quality display projection from observed source fields.
//! C# Packets.cs 95d9ca89 (ordinary worn quality override) and
//! CharStore.EquipmentCraft.cs ed29689c (CraftState.Item/Quality).
//! No equipment mutation, quality rolls, permission or message output.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCraftQuality {
    /// Complete observation confirms no record at the relevant worn row.
    KnownAbsent,
    Recorded {
        /// The source CraftState.Item is signed long.
        item_template: i64,
        quality: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornQuality {
    pub item_template: Option<u32>,
    /// Actual original template display quality; zero is known, not absent.
    pub template_quality: Option<u32>,
    /// Complete observation of that worn row's metadata, not any arbitrary
    /// item's craft state. None is unknown, never inferred as absent.
    pub craft: Option<ObservedCraftQuality>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualityDisplaySource {
    Template,
    MatchingNonzeroRecord,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WornQualityDisplay {
    pub item_template: u32,
    pub template_quality: u32,
    pub displayed_quality: u32,
    pub source: QualityDisplaySource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WornQualityDisplayError {
    UnknownTemplate,
    InvalidTemplate,
    UnknownTemplateQuality,
    UnknownCraftObservation,
}

/// Source quality-only projection: preserve the observed template value
/// unless a complete recorded metadata observation matches the item and
/// has a nonzero Quality. This cannot establish item or role authority.
pub fn observe_worn_quality_display(
    observed: ObservedWornQuality,
) -> Result<WornQualityDisplay, WornQualityDisplayError> {
    let item_template = observed
        .item_template
        .ok_or(WornQualityDisplayError::UnknownTemplate)?;
    if item_template == 0 {
        return Err(WornQualityDisplayError::InvalidTemplate);
    }
    let template_quality = observed
        .template_quality
        .ok_or(WornQualityDisplayError::UnknownTemplateQuality)?;
    let craft = observed
        .craft
        .ok_or(WornQualityDisplayError::UnknownCraftObservation)?;
    let (displayed_quality, source) = match craft {
        ObservedCraftQuality::Recorded {
            item_template: recorded,
            quality,
        } if recorded == i64::from(item_template) && quality > 0 => {
            (quality, QualityDisplaySource::MatchingNonzeroRecord)
        }
        _ => (template_quality, QualityDisplaySource::Template),
    };
    Ok(WornQualityDisplay {
        item_template,
        template_quality,
        displayed_quality,
        source,
    })
}
