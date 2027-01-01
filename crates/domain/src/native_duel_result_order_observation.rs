//! Read-only ordinary duel result ordering for independently observed results.
//! Fixed fd72 FreeDuel.cs 7964a2850557793aa50727a535f622140218822a,
//! Results (stable winner, winning team, descending kills; source seat order).
//! No room, participant identity, winner decision, match, kill or award is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedDuelResultMode {
    Individual,
    Teams,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedDuelResultSeat {
    /// Anonymous source seat index, not a character or account identifier.
    pub seat: u8,
    pub team: u8,
    pub recorded_kills: u32,
}

/// Compare, rather than produce, the observed result order. The observed
/// winner must be supplied independently (None describes the source draw).
/// Scope is ordinary occupied seats 0..=3 with a still-observed winner, if
/// there is one. Missing winner observation is not interpreted as a draw.
pub fn matches_observed_duel_result_order(
    mode: ObservedDuelResultMode,
    members: &[ObservedDuelResultSeat],
    winner: Option<Option<u8>>,
    observed_order: &[u8],
) -> Option<bool> {
    let winner = winner?;
    if !(1..=4).contains(&members.len()) {
        return None;
    }
    let mut seen = [false; 4];
    for member in members {
        let seat = usize::from(member.seat);
        if seat >= seen.len() || seen[seat] {
            return None;
        }
        seen[seat] = true;
        match mode {
            ObservedDuelResultMode::Individual if member.team == 0 => {}
            ObservedDuelResultMode::Teams if (1..=2).contains(&member.team) => {}
            _ => return None,
        }
    }
    let winning_team = match winner {
        Some(seat) => Some(members.iter().find(|member| member.seat == seat)?.team),
        None => None,
    };
    let mut comparison_order: Vec<_> = members.iter().collect();
    let key = |member: &ObservedDuelResultSeat| {
        let winner_first = winner == Some(member.seat);
        let winning_team_first =
            mode == ObservedDuelResultMode::Teams && winning_team == Some(member.team);
        (winner_first, winning_team_first, member.recorded_kills)
    };
    comparison_order.sort_by(|a, b| key(b).cmp(&key(a)).then_with(|| a.seat.cmp(&b.seat)));
    Some(
        comparison_order
            .iter()
            .map(|member| member.seat)
            .eq(observed_order.iter().copied()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(seat: u8, team: u8, recorded_kills: u32) -> ObservedDuelResultSeat {
        ObservedDuelResultSeat {
            seat,
            team,
            recorded_kills,
        }
    }

    #[test]
    fn independently_observed_winner_and_team_precede_kills_and_preserve_ties() {
        let individual = [
            member(3, 0, 1),
            member(0, 0, 0),
            member(1, 0, 1),
            member(2, 0, 0),
        ];
        assert_eq!(
            matches_observed_duel_result_order(
                ObservedDuelResultMode::Individual,
                &individual,
                Some(Some(2)),
                &[2, 1, 3, 0]
            ),
            Some(true)
        );
        assert_eq!(
            matches_observed_duel_result_order(
                ObservedDuelResultMode::Individual,
                &individual,
                Some(None),
                &[1, 3, 0, 2]
            ),
            Some(true)
        );
        let teams = [
            member(3, 1, 2),
            member(0, 2, 1),
            member(2, 1, 0),
            member(1, 2, 0),
        ];
        assert_eq!(
            matches_observed_duel_result_order(
                ObservedDuelResultMode::Teams,
                &teams,
                Some(Some(3)),
                &[3, 2, 0, 1]
            ),
            Some(true)
        );
        assert_eq!(
            matches_observed_duel_result_order(
                ObservedDuelResultMode::Teams,
                &teams,
                Some(Some(3)),
                &[3, 0, 1, 2]
            ),
            Some(false)
        );
    }

    #[test]
    fn missing_invalid_or_different_observation_is_not_inferred() {
        let mode = ObservedDuelResultMode::Teams;
        let members = [member(0, 1, 0), member(2, 2, 0)];
        assert_eq!(
            matches_observed_duel_result_order(mode, &members, None, &[0, 2]),
            None
        );
        assert_eq!(
            matches_observed_duel_result_order(mode, &members, Some(Some(1)), &[0, 2]),
            None
        );
        assert_eq!(
            matches_observed_duel_result_order(mode, &members, Some(None), &[0, 2]),
            Some(true)
        );
        assert_eq!(
            matches_observed_duel_result_order(mode, &members, Some(None), &[2, 0]),
            Some(false)
        );
        assert_eq!(
            matches_observed_duel_result_order(mode, &[members[0]; 2], Some(None), &[0, 0]),
            None
        );
        assert_eq!(
            matches_observed_duel_result_order(mode, &[member(4, 1, 0)], Some(None), &[4]),
            None
        );
        assert_eq!(
            matches_observed_duel_result_order(mode, &[member(0, 0, 0)], Some(None), &[0]),
            None
        );
    }
}
