//! Source Pixel boss-marker display, fixed CN100 fd72.
//! Activities03/GameServer.PixelView03.cs (dfa0854365e2c78e86d8c7f703b321ddc0b8c78c),
//! GameServer.SideMissions.cs (f1fa8bfdab0b64f266f11002966a8f4d2b5c941f),
//! FestivalPlay.Pvf.cs (ad345f84b5baab707a6558e4b6f4abfe665889a5).
//! Display fields only, not a win, reward, claim, day reset or eligibility.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedPixelBossMarker {
    pub mission: u8,
    pub stored_day: i32,
    pub observed_day: i32,
    /// Complete observed optional mask. None means that the field is
    /// known absent, not that the whole source record was unavailable.
    pub stored_mask: Option<i32>,
    /// When legacy mask is absent, independently observed old membership.
    pub legacy_win_present: Option<bool>,
    /// Already observed stored count, zero for a known absent entry.
    pub observed_waiting_count: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelBossMarkerDisplay {
    pub primary: u8,
    pub secondary: u8,
}

/// The original renderer uses an effective day view of the previously
/// stored marker. A newer day does not erase an observed waiting count.
/// Neither marker is a claim decision, receipt or persisted mask.
pub fn describe_observed_pixel_boss_marker(
    observed: Option<ObservedPixelBossMarker>,
) -> Option<PixelBossMarkerDisplay> {
    let observed = observed?;
    if observed.mission >= 8 {
        return None;
    }
    let today = if observed.stored_day < observed.observed_day {
        false
    } else if let Some(mask) = observed.stored_mask {
        (mask & (1i32 << observed.mission)) != 0
    } else {
        observed.legacy_win_present?
    };
    let waiting = observed.observed_waiting_count > 0;
    Some(PixelBossMarkerDisplay {
        primary: u8::from(waiting || today),
        secondary: u8::from(today && !waiting),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed() -> ObservedPixelBossMarker {
        ObservedPixelBossMarker {
            mission: 0,
            stored_day: 100,
            observed_day: 100,
            stored_mask: Some(1),
            legacy_win_present: None,
            observed_waiting_count: 0,
        }
    }

    #[test]
    fn effective_newer_day_preserves_already_observed_waiting_marker() {
        for (count, expected) in [
            (
                0,
                PixelBossMarkerDisplay {
                    primary: 0,
                    secondary: 0,
                },
            ),
            (
                1,
                PixelBossMarkerDisplay {
                    primary: 1,
                    secondary: 0,
                },
            ),
            (
                -1,
                PixelBossMarkerDisplay {
                    primary: 0,
                    secondary: 0,
                },
            ),
        ] {
            assert_eq!(
                describe_observed_pixel_boss_marker(Some(ObservedPixelBossMarker {
                    observed_day: 101,
                    observed_waiting_count: count,
                    ..observed()
                })),
                Some(expected)
            );
        }
    }

    #[test]
    fn explicit_same_or_older_day_masks_and_waiting_precedence() {
        for mission in 0..8 {
            for day in [99, 100] {
                for (mask, primary, secondary) in [(0, 0, 0), (1 << mission, 1, 1), (-1, 1, 1)] {
                    assert_eq!(
                        describe_observed_pixel_boss_marker(Some(ObservedPixelBossMarker {
                            mission,
                            observed_day: day,
                            stored_mask: Some(mask),
                            ..observed()
                        })),
                        Some(PixelBossMarkerDisplay { primary, secondary })
                    );
                }
                assert_eq!(
                    describe_observed_pixel_boss_marker(Some(ObservedPixelBossMarker {
                        mission,
                        observed_day: day,
                        stored_mask: Some(1 << mission),
                        observed_waiting_count: 2,
                        ..observed()
                    })),
                    Some(PixelBossMarkerDisplay {
                        primary: 1,
                        secondary: 0
                    })
                );
            }
        }
    }

    #[test]
    fn legacy_known_absent_mask_uses_only_observed_membership() {
        let legacy = ObservedPixelBossMarker {
            stored_mask: None,
            ..observed()
        };
        assert_eq!(describe_observed_pixel_boss_marker(Some(legacy)), None);
        assert_eq!(
            describe_observed_pixel_boss_marker(Some(ObservedPixelBossMarker {
                legacy_win_present: Some(true),
                ..legacy
            })),
            Some(PixelBossMarkerDisplay {
                primary: 1,
                secondary: 1
            })
        );
        assert_eq!(
            describe_observed_pixel_boss_marker(Some(ObservedPixelBossMarker {
                legacy_win_present: Some(false),
                ..legacy
            })),
            Some(PixelBossMarkerDisplay {
                primary: 0,
                secondary: 0
            })
        );
        assert_eq!(describe_observed_pixel_boss_marker(None), None);
        assert_eq!(
            describe_observed_pixel_boss_marker(Some(ObservedPixelBossMarker {
                mission: 8,
                ..observed()
            })),
            None
        );
    }
}
