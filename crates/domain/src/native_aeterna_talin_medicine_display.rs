//! Fixed fd72 Aeterna Talin medicine metadata only.
//! Source GameServer.AeternaSupplies.cs: TalinMedicine and Timer.
//! Original successful use lets the client perform its HP/throw/set effect;
//! the server rule does not establish a numerical HP recovery amount here.
//! This is read-only observed catalog data, never a use, cooldown state,
//! inventory transition, authorization, waypoint or disguise effect.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TalinMedicineDisplay {
    pub item: u32,
    pub source_level_field: u32,
    pub source_delay_ms: u32,
    pub source_group: i32,
}

/// Only the seven explicitly named ordinary medicine templates, not all
/// expedition supplies. The source level field is not use eligibility.
pub fn observed_talin_medicine(item: u32) -> Option<TalinMedicineDisplay> {
    let source_group = match item {
        490019768 => 1,
        490019772 => 0,
        490019763..=490019766 | 490019769 => 10,
        _ => return None,
    };
    Some(TalinMedicineDisplay {
        item,
        source_level_field: 1,
        source_delay_ms: 10000,
        source_group,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_original_seven_talin_medicines() {
        for (item, group) in [
            (490019763, 10),
            (490019764, 10),
            (490019765, 10),
            (490019766, 10),
            (490019768, 1),
            (490019769, 10),
            (490019772, 0),
        ] {
            assert_eq!(
                observed_talin_medicine(item),
                Some(TalinMedicineDisplay {
                    item,
                    source_level_field: 1,
                    source_delay_ms: 10000,
                    source_group: group,
                })
            );
        }
    }

    #[test]
    fn ordinary_medicine_descriptor_does_not_include_other_supply_types() {
        for item in [
            0,
            490019558,
            490019565,
            490019568,
            490019631,
            490019634,
            490019762,
            490019767,
            490019770,
            490019771,
            490019773,
            u32::MAX,
        ] {
            assert!(observed_talin_medicine(item).is_none());
        }
    }
}
