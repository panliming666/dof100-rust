//! Fixed fd72 Aeterna movement-scroll timing descriptor only.
//!
//! GameServer.AeternaSupplies.cs (0061a69f6a57c31cf5319f5b93058a2ac50133c0),
//! Timer, L33. The source distinguishes these four scrolls from medicine
//! and disguise items. No destination, map selection, item use, ownership,
//! permission, runtime cooldown or actual movement is represented.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MovementScrollTimingDescription {
    /// Raw first numeric field, not a qualification or required role level.
    pub source_level_field: u32,
    pub source_delay_ms: u32,
    pub source_group: i32,
}

pub fn observed_movement_scroll_timing(
    observed_template: Option<u32>,
) -> Option<MovementScrollTimingDescription> {
    match observed_template? {
        490019565..=490019568 => Some(MovementScrollTimingDescription {
            source_level_field: 100,
            source_delay_ms: 5000,
            source_group: 0,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_four_movement_scrolls_share_the_exact_timing_description() {
        for template in [490019565, 490019566, 490019567, 490019568] {
            assert_eq!(
                observed_movement_scroll_timing(Some(template)),
                Some(MovementScrollTimingDescription {
                    source_level_field: 100,
                    source_delay_ms: 5000,
                    source_group: 0,
                })
            );
        }
    }

    #[test]
    fn non_scroll_and_missing_observations_do_not_inherit_the_description() {
        assert_eq!(observed_movement_scroll_timing(None), None);
        for template in [
            0,
            490019558,
            490019564,
            490019569,
            490019631,
            490019768,
            490019772,
            u32::MAX,
        ] {
            assert_eq!(observed_movement_scroll_timing(Some(template)), None);
        }
    }
}
