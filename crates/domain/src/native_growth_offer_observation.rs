//! Detached display comparison for F-245 (`growth-offer`).
//!
//! Source: C# fd72e699, `GameServer.Shortcuts.cs` (growth-offer),
//! `GameServer.LevelAccelerationEntry.cs` (CanOfferAcceleration).
//! The source reads an existing connection's activity clock; this module
//! neither authenticates nor resolves a player, creates a clock, issues an
//! offer, opens an activity, confirms conversion, or serves shortcuts.
//! The native host currently has no genuine acceleration-offer clock.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedGrowthOfferActor {
    pub character: i32,
    pub level: i32,
    /// Explicit observation of the source phase, not inferred from town ID.
    pub in_town: bool,
    pub party_id: i32,
    pub special_run_kind: i32,
    pub acceleration_run_present: bool,
    pub growth_run_present: bool,
    pub miang_run_present: bool,
    pub channel: u8,
    pub town: i32,
    pub area: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedGrowthOfferClock {
    pub character: i32,
    pub pending: bool,
    pub eligible: bool,
    pub dismissed: bool,
    /// Echo the actual observed ID, including signed values; never generate it.
    pub offer_id: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrowthOfferObservation {
    pub requested_character: i32,
    /// Must come from the source-equivalent single-online, loopback and
    /// current-owner lookup. A detached projection does not establish it.
    pub current_single_loopback_owner: bool,
    pub selected: Option<ObservedGrowthOfferActor>,
    pub clock: Option<ObservedGrowthOfferClock>,
    /// The source's observed BladeSongOpen result; this module has no switch.
    pub blade_song_open: bool,
    pub collection_enabled: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GrowthOfferDisplay {
    pub cid: i32,
    pub offer: i32,
    pub initial: i32,
}

/// Observe the source display of a previously issued hint. This helper is
/// side-effect free, consumes no player request and grants no admission.
/// Incomplete or nonmatching observations return the original empty view.
pub fn observe_growth_offer(input: GrowthOfferObservation) -> GrowthOfferDisplay {
    let (Some(actor), Some(clock)) = (input.selected, input.clock) else {
        return GrowthOfferDisplay::default();
    };
    if !input.current_single_loopback_owner
        || actor.character != input.requested_character
        || clock.character != input.requested_character
        || !clock.pending
        || !clock.eligible
        || clock.dismissed
        || !input.blade_song_open
        || !supports_offer_display(actor, input.collection_enabled)
    {
        return GrowthOfferDisplay::default();
    }
    GrowthOfferDisplay {
        cid: actor.character,
        offer: clock.offer_id,
        initial: i32::from(actor.level == 1),
    }
}

/// Mirrors the non-mutating checks in CanOfferAcceleration; the result is
/// only used for stale-hint display, never for creating or confirming an offer.
fn supports_offer_display(actor: ObservedGrowthOfferActor, collection_enabled: bool) -> bool {
    (1..100).contains(&actor.level)
        && (actor.level > 1 || collection_enabled)
        && actor.in_town
        && actor.party_id == 0
        && actor.special_run_kind == 0
        && !actor.acceleration_run_present
        && !actor.growth_run_present
        && !actor.miang_run_present
        && matches!(actor.channel, 21 | 22 | 3 | 28 | 70 | 62 | 43)
        && !matches!(actor.town, 18 | 10 | 55 | 71 | 72 | 73 | 74 | 75 | 107)
        && !(actor.town == 17 && matches!(actor.area, 2 | 4))
        && !(actor.town == 35 && actor.area == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed() -> GrowthOfferObservation {
        GrowthOfferObservation {
            requested_character: 17,
            current_single_loopback_owner: true,
            selected: Some(ObservedGrowthOfferActor {
                character: 17,
                level: 42,
                in_town: true,
                party_id: 0,
                special_run_kind: 0,
                acceleration_run_present: false,
                growth_run_present: false,
                miang_run_present: false,
                channel: 22,
                town: 1,
                area: 1,
            }),
            clock: Some(ObservedGrowthOfferClock {
                character: 17,
                pending: true,
                eligible: true,
                dismissed: false,
                offer_id: 73,
            }),
            blade_song_open: true,
            collection_enabled: false,
        }
    }

    fn expect_empty(input: GrowthOfferObservation) {
        assert_eq!(observe_growth_offer(input), GrowthOfferDisplay::default());
    }

    #[test]
    fn echoes_observed_offer_without_creating_or_changing_state() {
        let mut input = observed();
        let before = input;
        assert_eq!(
            observe_growth_offer(input),
            GrowthOfferDisplay {
                cid: 17,
                offer: 73,
                initial: 0
            }
        );
        assert_eq!(observe_growth_offer(input), observe_growth_offer(before));
        assert_eq!(before, input);
        for offer in [0, -1, i32::MIN, i32::MAX] {
            input.clock.as_mut().unwrap().offer_id = offer;
            assert_eq!(observe_growth_offer(input).offer, offer);
        }
    }

    #[test]
    fn initial_flag_and_level_ranges_follow_source() {
        let mut input = observed();
        for level in [-1, 0, 100, 101, i32::MAX] {
            input.selected.as_mut().unwrap().level = level;
            expect_empty(input);
        }
        input.selected.as_mut().unwrap().level = 1;
        expect_empty(input);
        input.collection_enabled = true;
        assert_eq!(
            observe_growth_offer(input),
            GrowthOfferDisplay {
                cid: 17,
                offer: 73,
                initial: 1
            }
        );
        input.selected.as_mut().unwrap().level = 2;
        assert_eq!(observe_growth_offer(input).initial, 0);
        input.selected.as_mut().unwrap().level = 99;
        assert_eq!(observe_growth_offer(input).offer, 73);
    }

    #[test]
    fn missing_or_changed_owner_clock_never_shows_hint() {
        let mut input = observed();
        input.current_single_loopback_owner = false;
        expect_empty(input);
        input = observed();
        input.requested_character = 99;
        expect_empty(input);
        input = observed();
        input.selected = None;
        expect_empty(input);
        input = observed();
        input.clock = None;
        expect_empty(input);
        input = observed();
        input.clock.as_mut().unwrap().character = 99;
        expect_empty(input);
        input = observed();
        input.selected.as_mut().unwrap().character = 99;
        expect_empty(input);
    }

    #[test]
    fn closed_dismissed_unready_or_non_town_observations_are_empty() {
        let mut input = observed();
        input.blade_song_open = false;
        expect_empty(input);
        input = observed();
        input.clock.as_mut().unwrap().pending = false;
        expect_empty(input);
        input = observed();
        input.clock.as_mut().unwrap().eligible = false;
        expect_empty(input);
        input = observed();
        input.clock.as_mut().unwrap().dismissed = true;
        expect_empty(input);
        input = observed();
        input.selected.as_mut().unwrap().in_town = false;
        expect_empty(input);
    }

    #[test]
    fn source_party_and_run_conditions_are_rechecked() {
        let mut input = observed();
        input.selected.as_mut().unwrap().party_id = 1;
        expect_empty(input);
        input = observed();
        input.selected.as_mut().unwrap().special_run_kind = 1;
        expect_empty(input);
        input = observed();
        input.selected.as_mut().unwrap().acceleration_run_present = true;
        expect_empty(input);
        input = observed();
        input.selected.as_mut().unwrap().growth_run_present = true;
        expect_empty(input);
        input = observed();
        input.selected.as_mut().unwrap().miang_run_present = true;
        expect_empty(input);
    }

    #[test]
    fn only_source_channels_and_towns_display_existing_offer() {
        let mut input = observed();
        for channel in 0..=255 {
            input.selected.as_mut().unwrap().channel = channel;
            let expected = matches!(channel, 21 | 22 | 3 | 28 | 70 | 62 | 43);
            assert_eq!(
                observe_growth_offer(input).offer == 73,
                expected,
                "channel={channel}"
            );
        }
        input = observed();
        for town in 0..=108 {
            input.selected.as_mut().unwrap().town = town;
            let expected = !matches!(town, 18 | 10 | 55 | 71 | 72 | 73 | 74 | 75 | 107 | 35);
            assert_eq!(
                observe_growth_offer(input).offer == 73,
                expected,
                "town={town}"
            );
        }
        input.selected.as_mut().unwrap().town = 17;
        for area in 0..=5 {
            input.selected.as_mut().unwrap().area = area;
            assert_eq!(
                observe_growth_offer(input).offer == 73,
                !matches!(area, 2 | 4)
            );
        }
        input.selected.as_mut().unwrap().town = 35;
        for area in 0..=5 {
            input.selected.as_mut().unwrap().area = area;
            assert_eq!(observe_growth_offer(input).offer == 73, area != 1);
        }
    }
}
