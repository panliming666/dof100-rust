//! Read-only fixed CN100 normal Anton phase observation checks.
//! Reference fd72e69992bcdf9cf46257469944832420df8a28:
//! AntonRaid.cs 3f76e49a1ce5d9f8472ec8a21aff4a51a46cca8e
//! AntonRaidCatalog.cs 06fa8b4118534e0394a17bfa171dcaf14dd39c5a.
//! Inputs must come from independently observed original raid facts. These
//! comparisons never enter a raid, drive a clock, grant loot, or authorize a
//! participant. They do not establish historical 86 admission or full proof
//! of every source symbol, timer, battle, or settlement field.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Recruiting,
    Preparing,
    Fighting,
    Reward,
    Finished,
    Intermission,
    Failed,
}

/// Observed visit identity, not a client token or authority. Labels are
/// supplied by the trusted independent observation of the original instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Visit {
    pub instance: u64,
    pub token: u64,
    pub phase: Phase,
    pub dungeon: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhaseObservation {
    pub instance: u64,
    pub phase: Phase,
    pub state: State,
    pub version: u32,
    pub phase_started: i64,
    pub deadline: i64,
    pub phase_clears: u32,
    pub clear_seconds: u32,
    pub current_visit: Option<Visit>,
    pub completed_visits: BTreeSet<u64>,
    pub clears: BTreeMap<u16, u32>,
    pub opened_maps: BTreeSet<u16>,
    pub barrier_open: bool,
    pub movie_acknowledged: bool,
    /// Already observed selected card types/indices only, never loot contents.
    pub observed_cards: BTreeMap<u8, u8>,
    /// Actual observed granted type identities, separate from selected indexes.
    pub observed_reward_types: BTreeSet<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClearObservation {
    DuplicateNoChange,
    Counted,
    PhaseThresholdObserved,
}

fn in_phase(phase: Phase, dungeon: u16) -> bool {
    match phase {
        Phase::First => (210..=216).contains(&dungeon),
        Phase::Second => (218..=224).contains(&dungeon),
    }
}

fn same_instance(before: &PhaseObservation, after: &PhaseObservation) -> bool {
    before.instance != 0 && before.instance == after.instance
}

fn same_phase(before: &PhaseObservation, after: &PhaseObservation) -> bool {
    same_instance(before, after) && before.phase == after.phase
}

/// Compare already-observed source Enter. All actual admission, eligibility
/// and ownership remain in the source; this does not provide an entry plan.
pub fn compare_enter(before: &PhaseObservation, after: &PhaseObservation) -> bool {
    let Some(visit) = after.current_visit else {
        return false;
    };
    same_phase(before, after)
        && before.instance == visit.instance
        && visit.token != 0
        && visit.phase == before.phase
        && before.state == State::Fighting
        && before.current_visit.is_none()
        && !before.completed_visits.contains(&visit.token)
        && in_phase(before.phase, visit.dungeon)
        && before.opened_maps.contains(&visit.dungeon)
        && before.version.checked_add(1) == Some(after.version)
        && {
            let mut comparable = after.clone();
            comparable.version = before.version;
            comparable.current_visit = before.current_visit;
            comparable == *before
        }
}

/// Compare the source's post-Clear observation, not a mutable raid model.
/// The source checks completed token before stale state/deadline; phase
/// start/reset observations remain separate rather than inferred from tokens.
pub fn compare_clear(
    before: &PhaseObservation,
    reported: Visit,
    after: &PhaseObservation,
    observed_now: i64,
) -> Option<ClearObservation> {
    if !same_phase(before, after)
        || reported.instance != before.instance
        || reported.phase != before.phase
        || reported.token == 0
    {
        return None;
    }
    if before.completed_visits.contains(&reported.token) {
        return (before == after).then_some(ClearObservation::DuplicateNoChange);
    }
    if before.state != State::Fighting
        || before.current_visit != Some(reported)
        || !in_phase(before.phase, reported.dungeon)
        || observed_now < before.phase_started
        || observed_now >= before.deadline
        || (reported.dungeon == 219 && !before.barrier_open)
        || after.current_visit.is_some()
        || before.phase_clears.checked_add(1) != Some(after.phase_clears)
        || after.phase_started != before.phase_started
        || after.deadline != before.deadline
        || after.movie_acknowledged != before.movie_acknowledged
        || after.observed_cards != before.observed_cards
        || after.observed_reward_types != before.observed_reward_types
        || after.barrier_open != before.barrier_open
    {
        return None;
    }
    let mut completed = before.completed_visits.clone();
    completed.insert(reported.token);
    if completed != after.completed_visits {
        return None;
    }
    let mut clears = before.clears.clone();
    let count = clears.entry(reported.dungeon).or_default();
    let next = count.checked_add(1)?;
    *count = if reported.dungeon == 218 { 0 } else { next };
    if clears != after.clears {
        return None;
    }
    let count = |id| clears.get(&id).copied().unwrap_or(0);
    let terminal = match before.phase {
        Phase::First => matches!(reported.dungeon, 213 | 215) && count(213) >= 2 && count(215) >= 2,
        Phase::Second => reported.dungeon == 220 && count(220) >= 5,
    };
    let mut open = before.opened_maps.clone();
    if terminal {
        open.clear();
    } else {
        match before.phase {
            Phase::First => match reported.dungeon {
                210 if count(210) >= 4 => {
                    open.remove(&210);
                    open.remove(&211);
                    open.extend([212, 213, 214, 215]);
                }
                210 => {}
                213 | 215 if count(reported.dungeon) >= 2 => {
                    open.remove(&reported.dungeon);
                }
                213 | 215 => {}
                _ => {
                    open.remove(&reported.dungeon);
                }
            },
            Phase::Second => match reported.dungeon {
                218 | 220 => {}
                219 => {
                    open.clear();
                    open.insert(220);
                }
                _ => {
                    open.remove(&reported.dungeon);
                }
            },
        }
    }
    if open != after.opened_maps {
        return None;
    }
    if terminal {
        let elapsed = u32::try_from(observed_now.checked_sub(before.phase_started)?).ok()?;
        if after.state != State::Reward
            || after.clear_seconds != elapsed
            || !after.opened_maps.is_empty()
            || before.version.checked_add(2) != Some(after.version)
        {
            return None;
        }
        Some(ClearObservation::PhaseThresholdObserved)
    } else if after.state == State::Fighting
        && after.clear_seconds == before.clear_seconds
        && before.version.checked_add(1) == Some(after.version)
    {
        Some(ClearObservation::Counted)
    } else {
        None
    }
}

/// Check explicit observed source Prepare and Start boundaries. Never advance
/// time or synthesize the next state. Tick's other timers are not modeled.
pub fn compare_prepare(
    before: &PhaseObservation,
    after: &PhaseObservation,
    observed_now: i64,
) -> bool {
    let phase = match (before.phase, before.state) {
        (Phase::First, State::Recruiting) => Phase::First,
        (Phase::First, State::Intermission) => Phase::Second,
        _ => return false,
    };
    same_instance(before, after)
        && after.phase == phase
        && after.state == State::Preparing
        && observed_now.checked_add(3) == Some(after.deadline)
        && after.current_visit.is_none()
        && before.version.checked_add(1) == Some(after.version)
        && {
            let mut comparable = after.clone();
            comparable.phase = before.phase;
            comparable.state = before.state;
            comparable.deadline = before.deadline;
            comparable.version = before.version;
            comparable.current_visit = before.current_visit;
            comparable == *before
        }
}

pub fn compare_start(
    before: &PhaseObservation,
    after: &PhaseObservation,
    observed_now: i64,
) -> bool {
    let open = match before.phase {
        Phase::First => BTreeSet::from([210]),
        Phase::Second => BTreeSet::from([218, 219]),
    };
    same_phase(before, after)
        && before.state == State::Preparing
        && observed_now >= before.deadline
        && after.state == State::Fighting
        && after.phase_started == observed_now
        && observed_now.checked_add(2400) == Some(after.deadline)
        && before.version.checked_add(1) == Some(after.version)
        && after.phase_clears == 0
        && after.clear_seconds == 0
        && after.current_visit.is_none()
        && after.completed_visits.is_empty()
        && after.clears.is_empty()
        && after.observed_cards.is_empty()
        && !after.movie_acknowledged
        && after.opened_maps == open
        && after.observed_reward_types.is_empty()
        && !after.barrier_open
}

/// Reward completion comparison only. Source type set is 0,1,3 and selected
/// indexes 0..=3. Do not calculate cards, reward plan, items, or a receipt.
pub fn compare_finish_rewards(
    before: &PhaseObservation,
    after: &PhaseObservation,
    observed_now: i64,
) -> bool {
    let next = match before.phase {
        Phase::First => State::Intermission,
        Phase::Second => State::Finished,
    };
    same_phase(before, after)
        && before.state == State::Reward
        && before.movie_acknowledged
        && before.phase_clears > 0
        && before.observed_reward_types.iter().copied().eq([0, 1, 3])
        && before.observed_cards.keys().copied().eq([0, 1, 3])
        && before.observed_cards.values().all(|&index| index <= 3)
        && after.state == next
        && observed_now.checked_add(600) == Some(after.deadline)
        && before.version.checked_add(1) == Some(after.version)
        && {
            let mut comparable = after.clone();
            comparable.state = before.state;
            comparable.deadline = before.deadline;
            comparable.version = before.version;
            comparable == *before
        }
}

/// A separate *participant evidence* comparison across two already-verified
/// phase observations. This is not proof that the actual team has qualified,
/// that any specific role earned rewards, or that the full raid succeeded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParticipantObservation {
    pub instance: u64,
    pub members: BTreeSet<u64>,
}

pub fn same_observed_participants(
    expected: &ParticipantObservation,
    first: &ParticipantObservation,
    second: &ParticipantObservation,
) -> bool {
    expected.instance != 0
        && !expected.members.is_empty()
        && !expected.members.contains(&0)
        && expected == first
        && first == second
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic labels in pure comparison unit tests; not real players, times,
    // source execution or an actual admission/completion receipt.
    fn fighting(phase: Phase, dungeon: u16) -> (PhaseObservation, Visit) {
        let visit = Visit {
            instance: 1,
            token: 42,
            phase,
            dungeon,
        };
        (
            PhaseObservation {
                instance: 1,
                phase,
                state: State::Fighting,
                version: 5,
                phase_started: 10,
                deadline: 2410,
                phase_clears: 3,
                clear_seconds: 0,
                current_visit: Some(visit),
                completed_visits: BTreeSet::from([40, 41]),
                clears: BTreeMap::new(),
                opened_maps: BTreeSet::from([dungeon]),
                barrier_open: false,
                movie_acknowledged: false,
                observed_cards: BTreeMap::new(),
                observed_reward_types: BTreeSet::new(),
            },
            visit,
        )
    }

    #[test]
    fn observed_clear_requires_actual_adjacent_outcome_and_threshold() {
        let (mut before, visit) = fighting(Phase::First, 213);
        before.clears.extend([(213, 1), (215, 2)]);
        let mut after = before.clone();
        after.version += 2;
        after.phase_clears += 1;
        after.current_visit = None;
        after.completed_visits.insert(visit.token);
        after.clears.insert(213, 2);
        after.clear_seconds = 100;
        after.state = State::Reward;
        after.opened_maps.clear();
        assert_eq!(
            compare_clear(&before, visit, &after, 110),
            Some(ClearObservation::PhaseThresholdObserved)
        );
        assert_eq!(compare_clear(&before, visit, &after, 2410), None);
        let mut wrong = after.clone();
        wrong.version -= 1;
        assert_eq!(compare_clear(&before, visit, &wrong, 110), None);
        wrong = after.clone();
        wrong.current_visit = Some(visit);
        assert_eq!(compare_clear(&before, visit, &wrong, 110), None);
        assert_eq!(
            compare_clear(&after, visit, &after, 2500),
            Some(ClearObservation::DuplicateNoChange)
        );
        assert_eq!(
            compare_clear(
                &after,
                Visit {
                    instance: 2,
                    ..visit
                },
                &after,
                2500
            ),
            None
        );
    }

    #[test]
    fn observed_heart_and_energy_are_distinct() {
        let (mut before, visit) = fighting(Phase::Second, 220);
        before.clears.insert(220, 4);
        let mut after = before.clone();
        after.current_visit = None;
        after.phase_clears += 1;
        after.version += 2;
        after.completed_visits.insert(visit.token);
        after.clears.insert(220, 5);
        after.state = State::Reward;
        after.clear_seconds = 2;
        after.opened_maps.clear();
        assert_eq!(
            compare_clear(&before, visit, &after, 12),
            Some(ClearObservation::PhaseThresholdObserved)
        );
        let (mut before, visit) = fighting(Phase::Second, 218);
        before.clears.insert(218, 3);
        let mut after = before.clone();
        after.current_visit = None;
        after.phase_clears += 1;
        after.version += 1;
        after.completed_visits.insert(visit.token);
        after.clears.insert(218, 0);
        assert_eq!(
            compare_clear(&before, visit, &after, 12),
            Some(ClearObservation::Counted)
        );
        after.clears.insert(218, 4);
        assert_eq!(compare_clear(&before, visit, &after, 12), None);
    }

    #[test]
    fn observed_prepare_start_and_map_open_transition() {
        let (mut before, _) = fighting(Phase::First, 210);
        before.state = State::Recruiting;
        before.current_visit = None;
        let mut after = before.clone();
        after.state = State::Preparing;
        after.version += 1;
        after.deadline = 103;
        assert!(compare_prepare(&before, &after, 100));
        let mut start = after.clone();
        start.state = State::Fighting;
        start.version += 1;
        start.phase_started = 103;
        start.deadline = 2503;
        start.phase_clears = 0;
        start.completed_visits.clear();
        assert!(compare_start(&after, &start, 103));
        assert!(!compare_start(&after, &start, 102));
        let (mut before, visit) = fighting(Phase::First, 210);
        before.clears.insert(210, 3);
        let mut after = before.clone();
        after.version += 1;
        after.phase_clears += 1;
        after.current_visit = None;
        after.completed_visits.insert(visit.token);
        after.clears.insert(210, 4);
        after.opened_maps = BTreeSet::from([212, 213, 214, 215]);
        assert_eq!(
            compare_clear(&before, visit, &after, 20),
            Some(ClearObservation::Counted)
        );
        after.opened_maps.insert(216);
        assert_eq!(compare_clear(&before, visit, &after, 20), None);
    }

    #[test]
    fn observed_reward_finish_and_participant_identity_are_independent() {
        let (mut before, _) = fighting(Phase::First, 215);
        before.state = State::Reward;
        before.current_visit = None;
        before.opened_maps.clear();
        before.movie_acknowledged = true;
        before.observed_cards.extend([(0, 1), (1, 2), (3, 3)]);
        before.observed_reward_types.extend([0, 1, 3]);
        let mut after = before.clone();
        after.state = State::Intermission;
        after.version += 1;
        after.deadline = 700;
        assert!(compare_finish_rewards(&before, &after, 100));
        before.observed_cards.remove(&3);
        assert!(!compare_finish_rewards(&before, &after, 100));
        let roster = ParticipantObservation {
            instance: 1,
            members: BTreeSet::from([10, 20]),
        };
        assert!(same_observed_participants(&roster, &roster, &roster));
        assert!(!same_observed_participants(
            &roster,
            &roster,
            &ParticipantObservation {
                instance: 1,
                members: BTreeSet::from([10])
            }
        ));
    }
}
