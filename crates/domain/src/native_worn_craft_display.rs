//! Original ordinary worn craft display's three numeric fields.
//! C# Packets.cs 95d9ca89 and CharStore.EquipmentCraft.cs ed29689c.
//! Display-only description, not crafting, equipment, or message output.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WornCraftDisplayFields {
    pub upgrade: u8,
    pub type_marker: u8,
    pub value: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedWornCraftFields {
    KnownAbsent,
    Recorded {
        item_template: i64,
        upgrade: i32,
        raw_type: i32,
        raw_value: i32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornCraftDisplay {
    pub item_template: Option<u32>,
    /// Actual source template display fields; not invented defaults.
    pub template_fields: Option<WornCraftDisplayFields>,
    /// Complete observation of this worn row; None is unknown.
    pub craft: Option<ObservedWornCraftFields>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WornCraftDisplaySource {
    Template,
    MatchingRecord,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WornCraftDisplay {
    pub item_template: u32,
    pub template_fields: WornCraftDisplayFields,
    pub display_fields: WornCraftDisplayFields,
    pub source: WornCraftDisplaySource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WornCraftDisplayError {
    UnknownTemplate,
    InvalidTemplate,
    UnknownTemplateFields,
    UnknownCraftObservation,
    InvalidUpgrade,
    InvalidType,
    InvalidVisibleValue,
}

/// Exact source display projection for matching item metadata: Upgrade
/// is the displayed U8; Type >=128 displays marker128 and value0,
/// otherwise Type and Value are shown directly. Do not interpret these
/// numbers as an equipment effect or a permission. Unknown observation
/// or a visible value outside its display width is rejected, not truncated.
pub fn observe_worn_craft_display(
    observed: ObservedWornCraftDisplay,
) -> Result<WornCraftDisplay, WornCraftDisplayError> {
    use WornCraftDisplayError as E;
    let item_template = observed.item_template.ok_or(E::UnknownTemplate)?;
    if item_template == 0 {
        return Err(E::InvalidTemplate);
    }
    let template_fields = observed.template_fields.ok_or(E::UnknownTemplateFields)?;
    let craft = observed.craft.ok_or(E::UnknownCraftObservation)?;
    let (display_fields, source) = match craft {
        ObservedWornCraftFields::Recorded {
            item_template: recorded,
            upgrade,
            raw_type,
            raw_value,
        } if recorded == i64::from(item_template) => {
            let upgrade = u8::try_from(upgrade).map_err(|_| E::InvalidUpgrade)?;
            if raw_type < 0 {
                return Err(E::InvalidType);
            }
            let (type_marker, value) = if raw_type >= 128 {
                (128, 0)
            } else {
                let value = u16::try_from(raw_value).map_err(|_| E::InvalidVisibleValue)?;
                (raw_type as u8, value)
            };
            (
                WornCraftDisplayFields {
                    upgrade,
                    type_marker,
                    value,
                },
                WornCraftDisplaySource::MatchingRecord,
            )
        }
        _ => (template_fields, WornCraftDisplaySource::Template),
    };
    Ok(WornCraftDisplay {
        item_template,
        template_fields,
        display_fields,
        source,
    })
}

/// Original forge table raw success field from C# WeaponCraftCN.Pvf.cs,
/// blob 3c26516c0414f9798af0b447c42f914eb9efa585 (etc/upgrade_separate.etc).
/// The index is the original current-rank table index. This is a read-only
/// numeric observation, not a percentage conversion, random outcome,
/// eligibility rule or an actual forge operation.
pub fn original_forge_success_raw(rank_index: u8) -> Option<u16> {
    const SUCCESS: [u16; 8] = [10000, 5000, 5000, 3000, 3000, 1500, 1500, 750];
    SUCCESS.get(usize::from(rank_index)).copied()
}
