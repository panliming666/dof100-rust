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

/// Original non-remodel craft-only fame contribution from
/// GrowthDungeons.WornFame.cs (accepted C# blob
/// f7730e5efe8b6a33bcfb72c6ae9604e9355febc8, lines 10–43).
///
/// All inputs are independent, supplied numeric observations. Only source
/// slots 11–23, rarity 0–7, upgrade rank 0–31 and forge rank 0–8 are
/// supported; no unknown template/rank is inferred. This is not total
/// fame, item selection, equipment mutation, or any admission decision.
/// Other contribution sources and remodel conversion are excluded.
pub fn observed_nonremodel_craft_fame(
    slot: u8,
    rarity: u8,
    upgrade_type: i32,
    rank: u8,
    forge: u8,
) -> Option<u32> {
    if !(11..=23).contains(&slot) || rarity > 7 || rank > 31 || forge > 8 {
        return None;
    }
    if slot == 17 {
        return Some(0);
    }
    const WEIGHTS: [u32; 8] = [100, 100, 130, 156, 190, 100, 180, 200];
    const FORGE_FAME: [[u8; 8]; 8] = [
        [5, 5, 7, 8, 10, 5, 10, 11],
        [11, 11, 14, 17, 20, 11, 19, 21],
        [19, 19, 24, 29, 35, 19, 34, 37],
        [21, 21, 28, 33, 41, 21, 38, 43],
        [27, 27, 35, 42, 51, 27, 48, 53],
        [29, 29, 38, 46, 56, 29, 53, 59],
        [32, 32, 42, 50, 61, 32, 58, 64],
        [35, 35, 45, 54, 66, 35, 62, 69],
    ];
    let part = match slot {
        11 => 8,
        12..=16 => 3,
        18..=20 => 4,
        21..=23 => 5,
        _ => return None,
    };
    let rarity_index = usize::from(rarity);
    let ordinary = if (0..=4).contains(&upgrade_type) && rank > 0 {
        (4 * u32::from(rank) * part * WEIGHTS[rarity_index] + 600) / 1200
    } else {
        0
    };
    let separate_forge = if slot == 11 && forge > 0 {
        u32::from(FORGE_FAME[usize::from(forge - 1)][rarity_index])
    } else {
        0
    };
    // The two corresponding weapon contributions are not cumulative.
    Some(ordinary.max(separate_forge))
}

/// Pure synthetic occupancy and supplied color observation. The marker is
/// used only to distinguish the source's two empty sentinels; no item lookup
/// or equipment identity is performed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSocketColor<'a> {
    pub occupancy_marker: u32,
    /// None means the color metadata is unknown, not an empty socket.
    pub colors: Option<&'a [&'a str]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSocketFameSubtotal {
    pub subtotal: u32,
    pub missing: bool,
}

fn socket_marker_is_occupied(stone: &ObservedSocketColor<'_>) -> bool {
    !matches!(stone.occupancy_marker, 0 | u32::MAX)
}

/// Independent synthetic socket contribution from accepted
/// GrowthDungeons.WornFame.cs blob
/// f7730e5efe8b6a33bcfb72c6ae9604e9355febc8, lines 44–63.
///
/// The optional layout and color lists are pre-observed data. Each occupied
/// exact-color or universal-color match contributes twenty once. Missing or
/// conflicting metadata marks an incomplete contribution without removing
/// other compatible contributions. This is not item eligibility, actual
/// socket operation, total fame or admission. None means numeric overflow.
pub fn observed_socket_fame_subtotal(
    layout: Option<&[&str]>,
    stones: &[ObservedSocketColor<'_>],
    initial_missing: bool,
) -> Option<ObservedSocketFameSubtotal> {
    let mut missing = initial_missing;
    let mut subtotal = 0_i32;
    if let Some(holes) = layout.filter(|holes| holes.len() == stones.len()) {
        for (hole, stone) in holes.iter().copied().zip(stones) {
            if !socket_marker_is_occupied(stone) {
                continue;
            }
            if stone
                .colors
                .is_some_and(|colors| colors.contains(&hole) || colors.contains(&"[M socket]"))
            {
                subtotal = subtotal.checked_add(20)?;
            } else {
                missing = true;
            }
        }
    } else {
        missing |= stones.iter().any(socket_marker_is_occupied);
    }
    Some(ObservedSocketFameSubtotal {
        subtotal: u32::try_from(subtotal).ok()?,
        missing,
    })
}
