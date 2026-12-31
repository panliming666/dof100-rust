//! Pure observation comparison for already-observed ordinary party scenes.
//! Source: CN100 fd72 GameServer.OrdinaryParty.cs
//! 09a4bfd8a720e29d84db6d45b0d6c10237a33e11, GameServer.cs.
//! No party admission, identity, transport, movement, combat authorization,
//! event synthesis, settlement, persistence or reward calculation.

use std::collections::BTreeSet;

/// A comparison label only, not an account or role identifier.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ObservationLabel(pub u16);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberRoomObservation {
    pub label: ObservationLabel,
    pub dungeon: u32,
    pub map: u32,
    pub room_index: u32,
    pub in_dungeon: bool,
    pub removed_actors: BTreeSet<u32>,
    /// Observed cumulative count, not a credit or reward amount.
    pub recorded_kills: u32,
    pub room_cleared: bool,
    pub settlement_started: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComparisonError {
    UnsupportedMemberCount,
    InvalidOrDuplicateMemberLabel,
    MissingSceneIdentity,
    DifferentMemberSet,
    DifferentScene,
    RemovalRecordRegressed,
    RecordedKillsRegressed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SceneComparison {
    pub same_dungeon_map: bool,
    pub same_room_index: bool,
    pub all_in_dungeon: bool,
    pub common_removed_actors: Option<BTreeSet<u32>>,
    pub removal_records_match: Option<bool>,
    pub all_report_room_cleared: bool,
    pub any_report_settlement_started: bool,
}

/// Reports independent observed records; matching records do not prove a
/// valid shared run or authorize any action.
pub fn compare_scene(
    members: &[MemberRoomObservation],
) -> Result<SceneComparison, ComparisonError> {
    validate(members)?;
    let first = &members[0];
    let same_dungeon_map = members
        .iter()
        .all(|m| m.dungeon == first.dungeon && m.map == first.map);
    let all_in_dungeon = members.iter().all(|m| m.in_dungeon);
    let same_room_index = members.iter().all(|m| m.room_index == first.room_index);
    let common_scene = same_dungeon_map && same_room_index && all_in_dungeon;
    let common_removed_actors = common_scene.then(|| {
        members
            .iter()
            .skip(1)
            .fold(first.removed_actors.clone(), |acc, member| {
                acc.intersection(&member.removed_actors).copied().collect()
            })
    });
    Ok(SceneComparison {
        same_dungeon_map,
        same_room_index,
        all_in_dungeon,
        common_removed_actors,
        removal_records_match: common_scene.then(|| {
            members
                .iter()
                .all(|m| m.removed_actors == first.removed_actors)
        }),
        all_report_room_cleared: members.iter().all(|m| m.room_cleared),
        any_report_settlement_started: members.iter().any(|m| m.settlement_started),
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberObservationDelta {
    pub label: ObservationLabel,
    pub newly_recorded_removals: BTreeSet<u32>,
    pub recorded_kill_increase: u32,
}

/// Compares successive snapshots of the same observed members in the same
/// known scene. Removal and kill count are intentionally separate: the C#
/// source records some scene removals without increasing its kill counter.
/// This is not a shared-kill dispatcher or attribution algorithm.
pub fn compare_same_scene_records(
    before: &[MemberRoomObservation],
    after: &[MemberRoomObservation],
) -> Result<Vec<MemberObservationDelta>, ComparisonError> {
    validate(before)?;
    validate(after)?;
    if before.len() != after.len() {
        return Err(ComparisonError::DifferentMemberSet);
    }
    let prior_scene = compare_scene(before)?;
    let next_scene = compare_scene(after)?;
    if !prior_scene.same_dungeon_map
        || !next_scene.same_dungeon_map
        || !prior_scene.same_room_index
        || !next_scene.same_room_index
        || !prior_scene.all_in_dungeon
        || !next_scene.all_in_dungeon
    {
        return Err(ComparisonError::DifferentScene);
    }
    let mut deltas = Vec::with_capacity(before.len());
    for prior in before {
        let next = after
            .iter()
            .find(|m| m.label == prior.label)
            .ok_or(ComparisonError::DifferentMemberSet)?;
        if !prior.in_dungeon
            || !next.in_dungeon
            || prior.dungeon != next.dungeon
            || prior.map != next.map
            || prior.room_index != next.room_index
        {
            return Err(ComparisonError::DifferentScene);
        }
        if !prior.removed_actors.is_subset(&next.removed_actors) {
            return Err(ComparisonError::RemovalRecordRegressed);
        }
        let recorded_kill_increase = next
            .recorded_kills
            .checked_sub(prior.recorded_kills)
            .ok_or(ComparisonError::RecordedKillsRegressed)?;
        deltas.push(MemberObservationDelta {
            label: prior.label,
            newly_recorded_removals: next
                .removed_actors
                .difference(&prior.removed_actors)
                .copied()
                .collect(),
            recorded_kill_increase,
        });
    }
    Ok(deltas)
}

fn validate(members: &[MemberRoomObservation]) -> Result<(), ComparisonError> {
    if !(2..=4).contains(&members.len()) {
        return Err(ComparisonError::UnsupportedMemberCount);
    }
    let mut labels = BTreeSet::new();
    for member in members {
        if member.label.0 == 0 || !labels.insert(member.label) {
            return Err(ComparisonError::InvalidOrDuplicateMemberLabel);
        }
        if member.dungeon == 0 || member.map == 0 {
            return Err(ComparisonError::MissingSceneIdentity);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(label: u16, actors: &[u32], kills: u32) -> MemberRoomObservation {
        MemberRoomObservation {
            label: ObservationLabel(label),
            dungeon: 1,
            map: 2,
            room_index: 0,
            in_dungeon: true,
            removed_actors: actors.iter().copied().collect(),
            recorded_kills: kills,
            room_cleared: false,
            settlement_started: false,
        }
    }

    #[test]
    fn reports_agreement_and_disagreement_without_authorizing() {
        let mut a = member(1, &[10, 11], 2);
        let mut b = member(2, &[10, 11], 2);
        a.room_cleared = true;
        b.room_cleared = true;
        let same = compare_scene(&[a.clone(), b.clone()]).unwrap();
        assert!(same.same_dungeon_map && same.removal_records_match == Some(true));
        assert!(same.all_report_room_cleared && !same.any_report_settlement_started);
        b.removed_actors.remove(&11);
        b.room_cleared = false;
        b.map = 3;
        b.in_dungeon = false;
        b.settlement_started = true;
        let different = compare_scene(&[a, b]).unwrap();
        assert!(!different.same_dungeon_map && !different.all_in_dungeon);
        assert!(different.removal_records_match.is_none() && !different.all_report_room_cleared);
        assert!(different.any_report_settlement_started);
    }

    #[test]
    fn compares_removal_and_recorded_kill_increase_separately() {
        let before = [member(1, &[10], 1), member(2, &[10], 1)];
        let after = [member(2, &[10, 11], 2), member(1, &[10, 11], 1)];
        let deltas = compare_same_scene_records(&before, &after).unwrap();
        assert_eq!(deltas[0].label, ObservationLabel(1));
        assert_eq!(deltas[0].newly_recorded_removals, BTreeSet::from([11]));
        assert_eq!(deltas[0].recorded_kill_increase, 0);
        assert_eq!(deltas[1].recorded_kill_increase, 1);
        let replay = compare_same_scene_records(&after, &after).unwrap();
        assert!(
            replay
                .iter()
                .all(|d| d.newly_recorded_removals.is_empty() && d.recorded_kill_increase == 0)
        );
    }

    #[test]
    fn rejects_incomplete_or_duplicate_comparison_members() {
        let a = member(1, &[], 0);
        assert_eq!(
            compare_scene(std::slice::from_ref(&a)),
            Err(ComparisonError::UnsupportedMemberCount)
        );
        assert_eq!(
            compare_scene(&[a.clone(), a]),
            Err(ComparisonError::InvalidOrDuplicateMemberLabel)
        );
    }

    #[test]
    fn refuses_cross_scene_or_changed_membership_deltas() {
        let before = [member(1, &[], 0), member(2, &[], 0)];
        let mut after = before.clone();
        after[0].map = 3;
        assert_eq!(
            compare_same_scene_records(&before, &after),
            Err(ComparisonError::DifferentScene)
        );
        after[0] = member(1, &[], 0);
        after[0].room_index = 1;
        assert_eq!(
            compare_same_scene_records(&before, &after),
            Err(ComparisonError::DifferentScene)
        );
        after[0] = member(3, &[], 0);
        assert_eq!(
            compare_same_scene_records(&before, &after),
            Err(ComparisonError::DifferentMemberSet)
        );
    }

    #[test]
    fn detects_regressions_without_creating_any_new_state() {
        let before = [member(1, &[10], 1), member(2, &[10], 1)];
        let mut after = before.clone();
        after[0].removed_actors.clear();
        assert_eq!(
            compare_same_scene_records(&before, &after),
            Err(ComparisonError::RemovalRecordRegressed)
        );
        after[0] = member(1, &[10], 0);
        assert_eq!(
            compare_same_scene_records(&before, &after),
            Err(ComparisonError::RecordedKillsRegressed)
        );
    }
}
