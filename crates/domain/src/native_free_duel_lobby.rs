//! CN100 fd72 ordinary free-duel lobby business observations only.
//! Source FreeDuel.cs 7964a2850557793aa50727a535f622140218822a
//! and GameServer.FreeDuel.cs b8a595983ad92b90a6532dc9bc055d47282e3dcc.
//! Pure expected layout after independently observed source acceptance.
//! No identities, account lookup, passwords, channel/peer/relay, runtime
//! registration, admission, battle start, result or award handling.

/// Abstract nonzero label for comparing a previously observed member.
/// This is not a role identifier, account, authenticated identity, or permit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemberLabel(u16);

impl MemberLabel {
    pub const fn observation_label(label: u16) -> Option<Self> {
        if label == 0 { None } else { Some(Self(label)) }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LobbyMode {
    Individual,
    Teams,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Team {
    Individual,
    First,
    Second,
}

/// Descriptive source map choice. Zero is the original random choice.
/// This model does not resolve random maps or enter any map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapChoice {
    Random,
    Fixed1,
    Fixed2,
    Fixed3,
    Fixed4,
    Fixed5,
    Fixed6,
    Fixed7,
}

impl MapChoice {
    pub const fn from_source_observation(value: u16) -> Option<Self> {
        match value {
            0 | u16::MAX => Some(Self::Random),
            1 => Some(Self::Fixed1),
            2 => Some(Self::Fixed2),
            3 => Some(Self::Fixed3),
            4 => Some(Self::Fixed4),
            5 => Some(Self::Fixed5),
            6 => Some(Self::Fixed6),
            7 => Some(Self::Fixed7),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Seat {
    Open,
    Closed,
    Member {
        label: MemberLabel,
        team: Team,
        ready: bool,
    },
}

/// Waiting-lobby metadata only. A new value is an expected image, never a
/// mutation or evidence of source admission. All source channel, participant,
/// password, ownership, current-session and network checks remain external.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WaitingLobby {
    seats: [Seat; 8],
    owner_index: usize,
    mode: LobbyMode,
    map: MapChoice,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompositionFacts {
    pub members: usize,
    pub non_owner_members: usize,
    pub non_owner_ready: usize,
    pub team_first: usize,
    pub team_second: usize,
}

/// Pure expected training display kind. Source qualification, room creation,
/// level, channel, area and runtime restrictions are not modeled here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PracticeKind {
    Solo,
    Challenge1,
    Challenge2,
    Challenge3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PracticeDisplay {
    pub display_mode: u8,
    pub map: u16,
    pub member_count: u8,
}

impl PracticeKind {
    /// Source display data after an independently accepted training action.
    /// No progression, money, ranking, experience or result calculation.
    pub const fn expected_display(self) -> PracticeDisplay {
        PracticeDisplay {
            display_mode: match self {
                Self::Solo => 6,
                Self::Challenge1 | Self::Challenge2 | Self::Challenge3 => 10,
            },
            map: 50_036,
            member_count: 1,
        }
    }
}

impl WaitingLobby {
    /// Compute the source waiting image after an observed ordinary creation.
    /// Source metadata starts with eight seats, of which four are available.
    pub fn after_observed_creation(owner: MemberLabel, map: MapChoice) -> Self {
        let mut seats = [Seat::Closed; 8];
        seats[..4].fill(Seat::Open);
        seats[0] = Seat::Member {
            label: owner,
            team: Team::First,
            ready: false,
        };
        Self {
            seats,
            owner_index: 0,
            mode: LobbyMode::Teams,
            map,
        }
    }

    pub fn seats(&self) -> &[Seat; 8] {
        &self.seats
    }
    pub const fn owner_index(&self) -> usize {
        self.owner_index
    }
    pub const fn mode(&self) -> LobbyMode {
        self.mode
    }
    pub const fn map(&self) -> MapChoice {
        self.map
    }

    fn seat_of(&self, label: MemberLabel) -> Option<usize> {
        self.seats.iter().position(
            |seat| matches!(seat, Seat::Member { label: present, .. } if *present == label),
        )
    }

    fn reset_ready(&mut self) {
        for seat in &mut self.seats {
            if let Seat::Member { ready, .. } = seat {
                *ready = false;
            }
        }
    }

    /// Compare only the expected first open seat and team balance after an
    /// independently accepted join. Duplicate synthetic labels are rejected;
    /// this does not check or replace actual same-account/session restrictions.
    pub fn after_observed_join(&self, label: MemberLabel) -> Option<Self> {
        if self.seat_of(label).is_some() {
            return None;
        }
        let index = self.seats.iter().position(|seat| *seat == Seat::Open)?;
        let team = match self.mode {
            LobbyMode::Individual => Team::Individual,
            LobbyMode::Teams => {
                let facts = self.composition();
                if facts.team_first > facts.team_second {
                    Team::Second
                } else {
                    Team::First
                }
            }
        };
        let mut next = self.clone();
        next.seats[index] = Seat::Member {
            label,
            team,
            ready: false,
        };
        Some(next)
    }

    /// Remove an observed departing member from the waiting lobby.
    /// Outer None is an inconsistent observation; inner None is the source's
    /// expected empty/deleted lobby. No disconnect or session handling.
    pub fn after_observed_leave(&self, label: MemberLabel) -> Option<Option<Self>> {
        let index = self.seat_of(label)?;
        let mut next = self.clone();
        next.seats[index] = if index < 4 { Seat::Open } else { Seat::Closed };
        let Some(first) = next
            .seats
            .iter()
            .position(|seat| matches!(seat, Seat::Member { .. }))
        else {
            return Some(None);
        };
        if next.owner_index == index {
            next.owner_index = first;
        }
        next.reset_ready();
        Some(Some(next))
    }

    /// Expected vacant-seat display update only; never remove another member.
    /// Source editable seats are the first four. Ownership is external.
    pub fn after_observed_vacant_seat_change(&self, index: usize, open: bool) -> Option<Self> {
        if index >= 4 || !matches!(self.seats[index], Seat::Open | Seat::Closed) {
            return None;
        }
        let mut next = self.clone();
        next.seats[index] = if open { Seat::Open } else { Seat::Closed };
        Some(next)
    }

    /// Source accepted mode changes alternate occupied teams in seat order
    /// and clear ready markers, including same-mode changes.
    pub fn after_observed_mode_change(&self, mode: LobbyMode) -> Self {
        let mut next = self.clone();
        next.mode = mode;
        let mut first_team = true;
        for seat in &mut next.seats {
            if let Seat::Member { team, .. } = seat {
                *team = match mode {
                    LobbyMode::Individual => Team::Individual,
                    LobbyMode::Teams => {
                        let assigned = if first_team {
                            Team::First
                        } else {
                            Team::Second
                        };
                        first_team = !first_team;
                        assigned
                    }
                };
            }
        }
        next.reset_ready();
        next
    }

    /// Source waiting map change clears ready markers. No travel or start.
    pub fn after_observed_map_change(&self, map: MapChoice) -> Self {
        let mut next = self.clone();
        next.map = map;
        next.reset_ready();
        next
    }

    /// Expected source member's own team change. No role or owner authorization.
    pub fn after_observed_team_change(&self, label: MemberLabel, team: Team) -> Option<Self> {
        if self.mode != LobbyMode::Teams || !matches!(team, Team::First | Team::Second) {
            return None;
        }
        let index = self.seat_of(label)?;
        let mut next = self.clone();
        let Seat::Member { team: assigned, .. } = &mut next.seats[index] else {
            return None;
        };
        *assigned = team;
        next.reset_ready();
        Some(next)
    }

    /// Ordinary waiting non-owner ready display observation only. The source
    /// owner action is a separate start path, intentionally not modeled.
    pub fn after_observed_ready_change(&self, label: MemberLabel, ready: bool) -> Option<Self> {
        let index = self.seat_of(label)?;
        if index == self.owner_index {
            return None;
        }
        let mut next = self.clone();
        let Seat::Member { ready: value, .. } = &mut next.seats[index] else {
            return None;
        };
        *value = ready;
        Some(next)
    }

    /// Descriptive waiting-lobby counts. These are not a start decision:
    /// original runtime authorization and actual network readiness are absent.
    pub fn composition(&self) -> CompositionFacts {
        let mut facts = CompositionFacts {
            members: 0,
            non_owner_members: 0,
            non_owner_ready: 0,
            team_first: 0,
            team_second: 0,
        };
        for (index, seat) in self.seats.iter().enumerate() {
            if let Seat::Member { team, ready, .. } = seat {
                facts.members += 1;
                if index != self.owner_index {
                    facts.non_owner_members += 1;
                    if *ready {
                        facts.non_owner_ready += 1;
                    }
                }
                match team {
                    Team::First => facts.team_first += 1,
                    Team::Second => facts.team_second += 1,
                    Team::Individual => {}
                }
            }
        }
        facts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(n: u16) -> MemberLabel {
        MemberLabel::observation_label(n).unwrap()
    }
    fn lobby() -> WaitingLobby {
        WaitingLobby::after_observed_creation(label(1), MapChoice::Random)
    }
    fn occupied(n: u16, team: Team, ready: bool) -> Seat {
        Seat::Member {
            label: label(n),
            team,
            ready,
        }
    }

    #[test]
    fn exact_default_and_canonical_map_choice() {
        let l = lobby();
        assert_eq!(l.owner_index(), 0);
        assert_eq!(l.mode(), LobbyMode::Teams);
        assert_eq!(l.map(), MapChoice::Random);
        assert_eq!(
            l.seats(),
            &[
                occupied(1, Team::First, false),
                Seat::Open,
                Seat::Open,
                Seat::Open,
                Seat::Closed,
                Seat::Closed,
                Seat::Closed,
                Seat::Closed
            ]
        );
        assert_eq!(
            MapChoice::from_source_observation(u16::MAX),
            Some(MapChoice::Random)
        );
        assert_eq!(
            MapChoice::from_source_observation(0),
            Some(MapChoice::Random)
        );
        assert_eq!(
            MapChoice::from_source_observation(7),
            Some(MapChoice::Fixed7)
        );
        assert_eq!(MapChoice::from_source_observation(8), None);
        assert_eq!(MemberLabel::observation_label(0), None);
    }

    #[test]
    fn observed_join_uses_first_open_and_balanced_color() {
        let l = lobby().after_observed_vacant_seat_change(1, false).unwrap();
        let l = l.after_observed_join(label(2)).unwrap();
        assert_eq!(l.seats()[1], Seat::Closed);
        assert_eq!(l.seats()[2], occupied(2, Team::Second, false));
        let l = l.after_observed_vacant_seat_change(1, true).unwrap();
        let l = l
            .after_observed_join(label(3))
            .unwrap()
            .after_observed_join(label(4))
            .unwrap();
        assert_eq!(l.seats()[1], occupied(3, Team::First, false));
        assert_eq!(l.seats()[3], occupied(4, Team::Second, false));
        assert!(l.after_observed_join(label(5)).is_none());
        assert!(l.after_observed_join(label(2)).is_none());
        assert!(l.after_observed_vacant_seat_change(4, true).is_none());
        assert!(l.after_observed_vacant_seat_change(0, false).is_none());
    }

    #[test]
    fn ready_facts_and_mode_or_map_reset_are_observations_only() {
        let l = lobby().after_observed_join(label(2)).unwrap();
        assert!(l.after_observed_ready_change(label(1), true).is_none());
        let l = l.after_observed_ready_change(label(2), true).unwrap();
        assert_eq!(
            l.composition(),
            CompositionFacts {
                members: 2,
                non_owner_members: 1,
                non_owner_ready: 1,
                team_first: 1,
                team_second: 1
            }
        );
        let changed = l.after_observed_team_change(label(2), Team::First).unwrap();
        assert_eq!(changed.composition().team_second, 0);
        assert_eq!(changed.composition().non_owner_ready, 0);
        let solo = l.after_observed_mode_change(LobbyMode::Individual);
        assert_eq!(solo.seats()[0], occupied(1, Team::Individual, false));
        assert_eq!(solo.seats()[1], occupied(2, Team::Individual, false));
        assert!(
            solo.after_observed_team_change(label(2), Team::Second)
                .is_none()
        );
        let l = l.after_observed_map_change(MapChoice::Fixed4);
        assert_eq!(l.map(), MapChoice::Fixed4);
        assert_eq!(l.composition().non_owner_ready, 0);
        let same = l
            .after_observed_ready_change(label(2), true)
            .unwrap()
            .after_observed_mode_change(LobbyMode::Teams);
        assert_eq!(same.composition().non_owner_ready, 0);
    }

    #[test]
    fn waiting_leave_transfers_owner_to_first_remaining_seat() {
        let l = lobby()
            .after_observed_join(label(2))
            .unwrap()
            .after_observed_join(label(3))
            .unwrap()
            .after_observed_ready_change(label(2), true)
            .unwrap();
        let next = l.after_observed_leave(label(1)).unwrap().unwrap();
        assert_eq!(next.owner_index(), 1);
        assert_eq!(next.seats()[0], Seat::Open);
        assert_eq!(next.seats()[1], occupied(2, Team::Second, false));
        assert_eq!(next.seats()[2], occupied(3, Team::First, false));
        assert!(next.after_observed_leave(label(1)).is_none());
        let next = next.after_observed_leave(label(2)).unwrap().unwrap();
        assert_eq!(next.owner_index(), 2);
        assert!(next.after_observed_leave(label(3)).unwrap().is_none());
    }

    #[test]
    fn fixed_training_display_separate_from_ordinary_lobby() {
        assert_eq!(
            PracticeKind::Solo.expected_display(),
            PracticeDisplay {
                display_mode: 6,
                map: 50_036,
                member_count: 1
            }
        );
        for p in [
            PracticeKind::Challenge1,
            PracticeKind::Challenge2,
            PracticeKind::Challenge3,
        ] {
            assert_eq!(
                p.expected_display(),
                PracticeDisplay {
                    display_mode: 10,
                    map: 50_036,
                    member_count: 1
                }
            );
        }
        assert_eq!(lobby().mode(), LobbyMode::Teams);
    }
}
