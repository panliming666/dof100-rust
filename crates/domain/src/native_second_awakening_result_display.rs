//! Read-only presentation arithmetic for the original second-awakening
//! ordinary story result (5100). Source: fd72 GameServer.cs normal result,
//! GameServer.StoryEntry.cs and GameServer.AutomaticCards.cs.
//! No task advancement, qualification, result acceptance, card selection,
//! reward, wire encoding or state change is performed.

pub const SECOND_AWAKENING_RESULT_DUNGEON: u32 = 5100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedResultDisplayValues {
    pub dungeon: u32,
    /// Timestamp values already observed by the caller, not clock settings.
    /// Zero/absent source entry timestamp displays zero elapsed time.
    pub entered_at_ticks: Option<i64>,
    pub observed_at_ticks: i64,
    pub rank: u8,
    pub level: u8,
    pub total_experience: u64,
    pub available_skill_points: u16,
    pub fatigue_remaining: u16,
}

/// Visible result sections only, in source ordinary success order. Side
/// effects, optional unrelated event notices, transport and recipients are
/// deliberately not modeled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResultSection {
    Play {
        elapsed_ms: u32,
        rank: u8,
    },
    ExistingExperience {
        level: u8,
        total: u64,
        skill_points: u16,
    },
    EmptyOrdinaryRewardSummary {
        character_clear_experience: u32,
        free_card_item: u32,
        card_gold: u32,
        paid_card_item: u32,
        paid_card_cost: u32,
    },
    RefreshActiveQuestDisplay,
    ExistingFatigue {
        remaining: u16,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResultDisplayError {
    UnsupportedScene,
}

/// Source ordinary play-result time only; absent/zero entry displays zero.
/// Both timestamp inputs are existing observations, not authorization.
pub fn source_ordinary_result_elapsed_ms(entered: Option<i64>, observed: i64) -> u32 {
    entered.filter(|ticks| *ticks != 0).map_or(0, |ticks| {
        observed
            .saturating_sub(ticks)
            .saturating_div(10_000)
            .clamp(0, i64::from(i32::MAX)) as u32
    })
}

/// Expected display of an independently observed successful source result.
/// A matching display does not certify a clear or license entering the scene.
pub fn second_awakening_result_display(
    values: ObservedResultDisplayValues,
) -> Result<[ResultSection; 5], ResultDisplayError> {
    if values.dungeon != SECOND_AWAKENING_RESULT_DUNGEON {
        return Err(ResultDisplayError::UnsupportedScene);
    }
    Ok([
        ResultSection::Play {
            elapsed_ms: source_ordinary_result_elapsed_ms(
                values.entered_at_ticks,
                values.observed_at_ticks,
            ),
            rank: values.rank,
        },
        ResultSection::ExistingExperience {
            level: values.level,
            total: values.total_experience,
            skill_points: values.available_skill_points,
        },
        // Source still emits a clear-result display even when NoCombatExp
        // and NoResultCard suppress the ordinary reward quantities.
        ResultSection::EmptyOrdinaryRewardSummary {
            character_clear_experience: 0,
            free_card_item: 0,
            card_gold: 0,
            paid_card_item: 0,
            paid_card_cost: 0,
        },
        ResultSection::RefreshActiveQuestDisplay,
        ResultSection::ExistingFatigue {
            remaining: values.fatigue_remaining,
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_card_values_do_not_hide_existing_ordinary_result_display() {
        let observed = ObservedResultDisplayValues {
            dungeon: SECOND_AWAKENING_RESULT_DUNGEON,
            entered_at_ticks: Some(30_000),
            observed_at_ticks: 65_999,
            rank: 8,
            level: 75,
            total_experience: 12_345,
            available_skill_points: 321,
            fatigue_remaining: 7,
        };
        assert_eq!(
            second_awakening_result_display(observed).unwrap(),
            [
                ResultSection::Play {
                    elapsed_ms: 3,
                    rank: 8
                },
                ResultSection::ExistingExperience {
                    level: 75,
                    total: 12_345,
                    skill_points: 321
                },
                ResultSection::EmptyOrdinaryRewardSummary {
                    character_clear_experience: 0,
                    free_card_item: 0,
                    card_gold: 0,
                    paid_card_item: 0,
                    paid_card_cost: 0,
                },
                ResultSection::RefreshActiveQuestDisplay,
                ResultSection::ExistingFatigue { remaining: 7 },
            ]
        );
    }

    #[test]
    fn observed_elapsed_preserves_source_clamping_and_truncation() {
        assert_eq!(source_ordinary_result_elapsed_ms(None, 100_000), 0);
        assert_eq!(source_ordinary_result_elapsed_ms(Some(0), 100_000), 0);
        assert_eq!(source_ordinary_result_elapsed_ms(Some(100_000), 99_999), 0);
        assert_eq!(source_ordinary_result_elapsed_ms(Some(10_000), 19_999), 0);
        assert_eq!(source_ordinary_result_elapsed_ms(Some(10_000), 20_000), 1);
        assert_eq!(
            source_ordinary_result_elapsed_ms(Some(1), i64::MAX),
            i32::MAX as u32
        );
        let exact_cap = 1 + 10_000 * i64::from(i32::MAX);
        assert_eq!(
            source_ordinary_result_elapsed_ms(Some(1), exact_cap - 1),
            i32::MAX as u32 - 1
        );
        for observed in [exact_cap, exact_cap + 9_999, exact_cap + 10_000] {
            assert_eq!(
                source_ordinary_result_elapsed_ms(Some(1), observed),
                i32::MAX as u32
            );
        }
        for entered in [i64::MIN, -10_000, -1, 0, 1, 10_000, i64::MAX] {
            for observed in [i64::MIN, -10_000, -1, 0, 1, 10_000, i64::MAX] {
                let previous_host_value = if entered == 0 {
                    0
                } else {
                    observed
                        .saturating_sub(entered)
                        .div_euclid(10_000)
                        .clamp(0, i64::from(i32::MAX)) as u32
                };
                assert_eq!(
                    source_ordinary_result_elapsed_ms(Some(entered), observed),
                    previous_host_value
                );
            }
        }
    }

    #[test]
    fn source_route_scope_never_infers_other_awakening_results() {
        let values = ObservedResultDisplayValues {
            dungeon: 7123,
            entered_at_ticks: None,
            observed_at_ticks: 0,
            rank: 0,
            level: 50,
            total_experience: 0,
            available_skill_points: 0,
            fatigue_remaining: 0,
        };
        assert_eq!(
            second_awakening_result_display(values),
            Err(ResultDisplayError::UnsupportedScene)
        );
    }
}
