//! Read-only Destiny II finished-stage result display.
//! Fixed fd72 GameServer.DestinyRun.cs 72bea5e3a40943ba27c4923b4eca2fa9afa4a650
//! Finished and result display; DestinyBoard.Pvf.cs
//! 50f79644f2a58eba23d9f1e224252f2433a9bbf7 (Stages=5, Boss=3).
//! This describes existing observations, never advances or completes a run.

/// Return the finished-stage number shown by the original for an already
/// observed stage/kind pair. Initial (-1, 0) describes an empty observation.
/// A value of five is only a display value, not a settlement or entry proof.
pub fn observed_destiny_finished_stages(stage: i32, kind: u8) -> Option<u8> {
    if (stage, kind) == (-1, 0) {
        return Some(0);
    }
    if !(0..5).contains(&stage) || !(1..=7).contains(&kind) {
        return None;
    }
    Some((stage + i32::from(kind == 3)) as u8)
}

#[cfg(test)]
mod tests {
    use super::observed_destiny_finished_stages as observe;

    #[test]
    fn observed_source_stage_kind_display_covers_all_catalog_values() {
        assert_eq!(observe(-1, 0), Some(0));
        for stage in 0..5 {
            for kind in 1..=7 {
                let count = if kind == 3 { stage + 1 } else { stage };
                assert_eq!(observe(stage, kind), Some(count as u8));
            }
        }
        assert_eq!(observe(4, 2), Some(4));
        assert_eq!(observe(4, 3), Some(5));
    }

    #[test]
    fn invalid_observed_stage_and_kind_have_no_display() {
        for stage in [i32::MIN, -2, 5, i32::MAX] {
            for kind in 0..=7 {
                assert_eq!(observe(stage, kind), None);
            }
        }
        for kind in 1..=u8::MAX {
            assert_eq!(observe(-1, kind), None);
        }
        for stage in 0..5 {
            assert_eq!(observe(stage, 0), None);
            for kind in 8..=u8::MAX {
                assert_eq!(observe(stage, kind), None);
            }
        }
    }
}
