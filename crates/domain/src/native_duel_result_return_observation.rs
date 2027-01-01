//! Compare an already observed ordinary duel result-to-waiting return.
//! Fixed fd72 FreeDuel.cs 7964a2850557793aa50727a535f622140218822a,
//! Advance and Reset: the original phase 3 return clears Ready and Reported.
//! No room, participant identity, phase advance, winner, kill or award is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedReturnSeat {
    pub seat: u8,
    pub team: u8,
    pub ready: bool,
    pub reported: bool,
    pub alive: bool,
    pub recorded_kills: u32,
}

/// Compare two independently observed snapshots for the source's normal
/// result-to-waiting return only. The supplied phases are observations,
/// never an instruction to move to a phase. The comparison does not
/// verify ownership, authorize a return, or infer a winner or match result.
pub fn matches_observed_duel_result_return(
    before_phase: Option<u8>,
    after_phase: Option<u8>,
    before: &[ObservedReturnSeat],
    after: &[ObservedReturnSeat],
) -> Option<bool> {
    if before_phase? != 3 || after_phase? != 0 {
        return None;
    }
    fn known_seats(members: &[ObservedReturnSeat]) -> bool {
        if !(1..=4).contains(&members.len()) {
            return false;
        }
        let mut present = [false; 4];
        for member in members {
            let index = usize::from(member.seat);
            if index >= present.len() || present[index] || member.team > 2 {
                return false;
            }
            present[index] = true;
        }
        true
    }
    if !known_seats(before) || !known_seats(after) {
        return None;
    }
    if before.len() != after.len() {
        return Some(false);
    }
    Some(before.iter().all(|prior| {
        after
            .iter()
            .find(|member| member.seat == prior.seat)
            .is_some_and(|next| {
                !next.ready
                    && !next.reported
                    && next.team == prior.team
                    && next.alive == prior.alive
                    && next.recorded_kills == prior.recorded_kills
            })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(
        seat: u8,
        team: u8,
        ready: bool,
        reported: bool,
        alive: bool,
        recorded_kills: u32,
    ) -> ObservedReturnSeat {
        ObservedReturnSeat {
            seat,
            team,
            ready,
            reported,
            alive,
            recorded_kills,
        }
    }

    #[test]
    fn observed_result_return_resets_flags_but_retains_existing_result_counters() {
        let before = [
            seat(0, 1, true, true, true, 1),
            seat(1, 2, true, false, false, 0),
        ];
        let after = [
            seat(1, 2, false, false, false, 0),
            seat(0, 1, false, false, true, 1),
        ];
        assert_eq!(
            matches_observed_duel_result_return(Some(3), Some(0), &before, &after),
            Some(true)
        );
        for wrong in [
            [seat(1, 2, true, false, false, 0), after[1]],
            [seat(1, 2, false, true, false, 0), after[1]],
            [seat(1, 2, false, false, true, 0), after[1]],
            [seat(1, 2, false, false, false, 1), after[1]],
            [seat(1, 1, false, false, false, 0), after[1]],
            [seat(2, 2, false, false, false, 0), after[1]],
        ] {
            assert_eq!(
                matches_observed_duel_result_return(Some(3), Some(0), &before, &wrong),
                Some(false)
            );
        }
    }

    #[test]
    fn unknown_phase_and_other_actions_do_not_establish_return_observation() {
        let members = [seat(0, 0, false, false, true, 0)];
        for (before, after) in [
            (None, Some(0)),
            (Some(3), None),
            (Some(2), Some(0)),
            (Some(3), Some(1)),
        ] {
            assert_eq!(
                matches_observed_duel_result_return(before, after, &members, &members),
                None
            );
        }
        assert_eq!(
            matches_observed_duel_result_return(Some(3), Some(0), &[], &members),
            None
        );
        assert_eq!(
            matches_observed_duel_result_return(Some(3), Some(0), &[members[0]; 2], &members),
            None
        );
    }
}
