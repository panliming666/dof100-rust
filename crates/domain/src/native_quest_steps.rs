//! Native quest parent/child relations and objective eligibility, independent
//! of the synthetic quest journal. No automatic task completion or reward.

use crate::{AccountId, CharacterId};
use std::{collections::BTreeMap, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepOrder {
    Sequential,
    Parallel,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestGroup {
    pub parent: u16,
    pub order: StepOrder,
    pub children: &'static [u16],
}

static GROUPS: &[QuestGroup] = &[
    QuestGroup {
        parent: 3146,
        order: StepOrder::Sequential,
        children: &[3157, 3054],
    },
    QuestGroup {
        parent: 3249,
        order: StepOrder::Sequential,
        children: &[3609, 3610],
    },
    QuestGroup {
        parent: 3273,
        order: StepOrder::Sequential,
        children: &[5149, 5150],
    },
    QuestGroup {
        parent: 3286,
        order: StepOrder::Sequential,
        children: &[3613, 3614],
    },
    QuestGroup {
        parent: 3347,
        order: StepOrder::Sequential,
        children: &[3425, 3426],
    },
    QuestGroup {
        parent: 3458,
        order: StepOrder::Sequential,
        children: &[3472, 3473],
    },
    QuestGroup {
        parent: 3466,
        order: StepOrder::Sequential,
        children: &[3474, 3475],
    },
    QuestGroup {
        parent: 3469,
        order: StepOrder::Sequential,
        children: &[3476, 3477],
    },
    QuestGroup {
        parent: 3492,
        order: StepOrder::Sequential,
        children: &[3510, 3511],
    },
    QuestGroup {
        parent: 3494,
        order: StepOrder::Sequential,
        children: &[3817, 3818],
    },
    QuestGroup {
        parent: 3521,
        order: StepOrder::Sequential,
        children: &[3555, 3556, 3557],
    },
    QuestGroup {
        parent: 3525,
        order: StepOrder::Sequential,
        children: &[3558, 3559, 3560],
    },
    QuestGroup {
        parent: 3532,
        order: StepOrder::Sequential,
        children: &[3561, 3562, 3563],
    },
    QuestGroup {
        parent: 3540,
        order: StepOrder::Sequential,
        children: &[3564, 3565],
    },
    QuestGroup {
        parent: 3547,
        order: StepOrder::Sequential,
        children: &[3566, 3567],
    },
    QuestGroup {
        parent: 3578,
        order: StepOrder::Sequential,
        children: &[3607, 3608],
    },
    QuestGroup {
        parent: 3617,
        order: StepOrder::Sequential,
        children: &[3680, 3681],
    },
    QuestGroup {
        parent: 3627,
        order: StepOrder::Sequential,
        children: &[3682, 3683],
    },
    QuestGroup {
        parent: 3637,
        order: StepOrder::Sequential,
        children: &[3684, 3685],
    },
    QuestGroup {
        parent: 3640,
        order: StepOrder::Sequential,
        children: &[3686, 3687, 3688],
    },
    QuestGroup {
        parent: 3644,
        order: StepOrder::Sequential,
        children: &[3689, 3690, 3691],
    },
    QuestGroup {
        parent: 3656,
        order: StepOrder::Sequential,
        children: &[3692, 3693],
    },
    QuestGroup {
        parent: 3670,
        order: StepOrder::Sequential,
        children: &[3694, 3695],
    },
    QuestGroup {
        parent: 3698,
        order: StepOrder::Sequential,
        children: &[3758, 3759],
    },
    QuestGroup {
        parent: 3699,
        order: StepOrder::Sequential,
        children: &[3760, 3761],
    },
    QuestGroup {
        parent: 3729,
        order: StepOrder::Sequential,
        children: &[3762, 3763],
    },
    QuestGroup {
        parent: 3736,
        order: StepOrder::Sequential,
        children: &[3764, 3765],
    },
    QuestGroup {
        parent: 3748,
        order: StepOrder::Sequential,
        children: &[3766, 3767],
    },
    QuestGroup {
        parent: 3830,
        order: StepOrder::Sequential,
        children: &[3831, 3832],
    },
    QuestGroup {
        parent: 3851,
        order: StepOrder::Sequential,
        children: &[3852, 3853],
    },
    QuestGroup {
        parent: 3971,
        order: StepOrder::Sequential,
        children: &[3972, 3973],
    },
    QuestGroup {
        parent: 8736,
        order: StepOrder::Parallel,
        children: &[8737, 8738, 8739, 8740, 8741, 8742, 8743],
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapStep {
    pub parent: u16,
    pub child: u16,
    pub map: u32,
    /// Actual route containing this map in the fixed original layout tables.
    pub chain: u16,
    pub dungeon: u32,
    pub maze: u8,
}

static MAP_STEPS: &[MapStep] = &[
    MapStep {
        parent: 3146,
        child: 3054,
        map: 76136,
        chain: 3146,
        dungeon: 3,
        maze: 2,
    },
    MapStep {
        parent: 3273,
        child: 5150,
        map: 70154,
        chain: 5150,
        dungeon: 239,
        maze: 0,
    },
    MapStep {
        parent: 3466,
        child: 3475,
        map: 70320,
        chain: 3475,
        dungeon: 7158,
        maze: 0,
    },
    MapStep {
        parent: 3469,
        child: 3476,
        map: 70347,
        chain: 3476,
        dungeon: 160,
        maze: 3,
    },
    MapStep {
        parent: 3492,
        child: 3511,
        map: 91577,
        chain: 3511,
        dungeon: 163,
        maze: 1,
    },
    MapStep {
        parent: 3494,
        child: 3818,
        map: 91599,
        chain: 3494,
        dungeon: 163,
        maze: 3,
    },
    MapStep {
        parent: 3521,
        child: 3557,
        map: 92217,
        chain: 3557,
        dungeon: 81,
        maze: 1,
    },
    MapStep {
        parent: 3525,
        child: 3560,
        map: 92247,
        chain: 3560,
        dungeon: 82,
        maze: 2,
    },
    MapStep {
        parent: 3540,
        child: 3565,
        map: 92360,
        chain: 3565,
        dungeon: 83,
        maze: 2,
    },
    MapStep {
        parent: 3547,
        child: 3567,
        map: 92415,
        chain: 3567,
        dungeon: 84,
        maze: 4,
    },
    MapStep {
        parent: 3578,
        child: 3607,
        map: 57858,
        chain: 3578,
        dungeon: 87,
        maze: 3,
    },
    MapStep {
        parent: 3578,
        child: 3608,
        map: 57866,
        chain: 3578,
        dungeon: 87,
        maze: 3,
    },
    MapStep {
        parent: 3627,
        child: 3683,
        map: 91736,
        chain: 3627,
        dungeon: 516,
        maze: 2,
    },
    MapStep {
        parent: 3640,
        child: 3686,
        map: 91845,
        chain: 3686,
        dungeon: 517,
        maze: 2,
    },
    MapStep {
        parent: 3656,
        child: 3692,
        map: 91986,
        chain: 3692,
        dungeon: 240,
        maze: 5,
    },
    MapStep {
        parent: 3851,
        child: 3852,
        map: 70486,
        chain: 3851,
        dungeon: 193,
        maze: 1,
    },
    MapStep {
        parent: 3971,
        child: 3973,
        map: 76781,
        chain: 3973,
        dungeon: 310,
        maze: 5,
    },
];

pub fn groups() -> &'static [QuestGroup] {
    GROUPS
}

pub fn group(parent: u16) -> Option<&'static QuestGroup> {
    groups().iter().find(|group| group.parent == parent)
}

pub fn parent_of(child: u16) -> Option<u16> {
    groups()
        .iter()
        .find(|g| g.children.contains(&child))
        .map(|g| g.parent)
}

pub fn map_steps() -> &'static [MapStep] {
    MAP_STEPS
}

/// Native subtype2 order is the resource order, not numeric quest order.
/// Parallel or unknown parent has no sequential next step.
pub fn next_step(parent: u16, completed: &[u16]) -> Option<u16> {
    let group = group(parent)?;
    if group.order != StepOrder::Sequential {
        return None;
    }
    group
        .children
        .iter()
        .copied()
        .find(|child| !completed.contains(child))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChildEligibility {
    Unmanaged,
    ParentInactive,
    ParentCompleted,
    ChildCompleted,
    OutOfOrder,
    Eligible,
}

/// A known child requires its active unfinished parent. Sequential children
/// additionally require all earlier children complete. Unmanaged is not
/// permission to complete other quests. The actual service owns all other
/// class, level, resource, trigger, ownership and progression checks.
pub fn child_eligibility(child: u16, active: &[u16], completed: &[u16]) -> ChildEligibility {
    let Some(g) = groups().iter().find(|g| g.children.contains(&child)) else {
        return ChildEligibility::Unmanaged;
    };
    let parent = g.parent;
    if completed.contains(&parent) {
        return ChildEligibility::ParentCompleted;
    }
    if !active.contains(&parent) {
        return ChildEligibility::ParentInactive;
    }
    if completed.contains(&child) {
        return ChildEligibility::ChildCompleted;
    }
    if g.order == StepOrder::Sequential && next_step(parent, completed) != Some(child) {
        return ChildEligibility::OutOfOrder;
    }
    ChildEligibility::Eligible
}

/// Propose only missing currently eligible child records to append on parent
/// acceptance/selection. Preserve existing records and order. Native 8736
/// has seven parallel trials restored before sequential parents in active order.
/// Does not persist the additions, mark completion or issue any reward.
pub fn missing_child_entries(active: &[u16], completed: &[u16]) -> Vec<u16> {
    let mut additions = Vec::new();
    for group in groups().iter().filter(|g| g.order == StepOrder::Parallel) {
        for &child in group.children {
            if !active.contains(&child)
                && child_eligibility(child, active, completed) == ChildEligibility::Eligible
            {
                additions.push(child);
            }
        }
    }
    for &parent in active {
        if completed.contains(&parent) {
            continue;
        }
        if let Some(child) = next_step(parent, completed)
            .filter(|child| !active.contains(child) && !additions.contains(child))
        {
            additions.push(child);
        }
    }
    additions
}

/// Original business readiness only; does not itself allow or execute a
/// hand-in. Ordinary known parent checks the trusted effective completed set.
/// Parent 355 reads actual 2674 completion independently and never owns it.
pub fn parent_ready(
    parent: u16,
    raw_completed: &[u16],
    effective_completed: &[u16],
) -> Option<bool> {
    if parent == 355 {
        return Some(raw_completed.contains(&2674));
    }
    let g = group(parent)?;
    Some(
        g.children
            .iter()
            .all(|child| effective_completed.contains(child)),
    )
}

/// Opaque identity from the actual server entry and selected account/role,
/// not a guessed client-side request field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapStepEntry<A = AccountId, C = CharacterId> {
    pub account: A,
    pub character: C,
    pub stamp: NonZeroU64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapStepSnapshot<A = AccountId, C = CharacterId> {
    pub entry: MapStepEntry<A, C>,
    pub chain: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub current_player: bool,
    pub loaded: bool,
    /// True only when the live server's admitted route matches this snapshot.
    pub admitted_route_matches: bool,
}

/// Assumes the real server has verified the original map clear and all
/// additional native conditions. For example, the escort rule cannot be
/// bypassed by a map ID alone. Never construct this from client self-report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedMapStepClear<A = AccountId, C = CharacterId> {
    pub entry: MapStepEntry<A, C>,
    pub chain: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub original_clear_validated: bool,
}

/// Identify the one native eligible map child after a trusted current-entry
/// clear. This returns a candidate only; the actual service must atomically
/// apply native child progression with required items/conditions and its
/// own replay receipt, and separately publish actual quest/reward effects.
pub fn plan_map_step<A: Eq, C: Eq>(
    snapshot: MapStepSnapshot<A, C>,
    proof: VerifiedMapStepClear<A, C>,
    active: &[u16],
    completed: &[u16],
) -> Option<u16> {
    if !snapshot.current_player
        || !snapshot.loaded
        || !snapshot.admitted_route_matches
        || !proof.original_clear_validated
        || proof.entry != snapshot.entry
        || proof.chain != snapshot.chain
        || proof.dungeon != snapshot.dungeon
        || proof.maze != snapshot.maze
        || proof.map != snapshot.map
    {
        return None;
    }
    map_steps()
        .iter()
        .find(|step| {
            step.map == snapshot.map
                && step.chain == snapshot.chain
                && step.dungeon == snapshot.dungeon
                && step.maze == snapshot.maze
                && child_eligibility(step.child, active, completed) == ChildEligibility::Eligible
        })
        .map(|step| step.child)
}

/// Detached, narrow progress-list candidate after a trusted ordinary 3054
/// map step. These are the expected and proposed raw lists, not a stored
/// character, completion receipt or permission to submit a map event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapStep3054Projection {
    expected_active: Vec<u16>,
    expected_completed: Vec<u16>,
    next_active: Vec<u16>,
    next_completed: Vec<u16>,
}

impl MapStep3054Projection {
    pub fn expected_active(&self) -> &[u16] {
        &self.expected_active
    }

    pub fn expected_completed(&self) -> &[u16] {
        &self.expected_completed
    }

    pub fn next_active(&self) -> &[u16] {
        &self.next_active
    }

    pub fn next_completed(&self) -> &[u16] {
        &self.next_completed
    }

    /// Original CharStore.QuestCompletion cleanup, for the detached object
    /// sections of the same raw list observation. Non-object or absent
    /// sections are not projected by the caller and remain untouched.
    /// Returns only copied progress sections, not a character or a save.
    /// No new section or key is added. The validated map candidate is not an
    /// authority to execute this change against a physical record.
    pub fn project_progress_sections<T: Clone>(
        &self,
        active: &[u16],
        completed: &[u16],
        sections: &BTreeMap<String, BTreeMap<String, T>>,
    ) -> Option<BTreeMap<String, BTreeMap<String, T>>> {
        // Recheck both the expected lists and the exact proposed list delta,
        // so a stale detached observation cannot be used to clean progress.
        if project_3054_lists(active, completed).as_ref() != Some(self) {
            return None;
        }
        let mut next = sections.clone();
        for key in [
            "npc_quest_ready",
            "epic_hunt_counts",
            "quest_hunt_ready",
            "wisdom_map_ready",
            "quest_clear_counts",
            "quest_last_clear_day",
        ] {
            if let Some(section) = next.get_mut(key) {
                section.remove("3054");
            }
        }
        Some(next)
    }
}

/// The existing current-entry proof must first identify exactly the native
/// 3054 map step. The physical caller would still have to check the current
/// owner, character eligibility, complete snapshot and atomic revision, then
/// publish only a successful actual save. This function is not wired to the
/// native host; it performs no persistence, grants no rewards and cannot
/// create the validated map event.
pub fn plan_3054_projection<A: Eq, C: Eq>(
    snapshot: MapStepSnapshot<A, C>,
    proof: VerifiedMapStepClear<A, C>,
    active: &[u16],
    completed: &[u16],
) -> Option<MapStep3054Projection> {
    if plan_map_step(snapshot, proof, active, completed) != Some(3054) {
        return None;
    }
    project_3054_lists(active, completed)
}

fn project_3054_lists(active: &[u16], completed: &[u16]) -> Option<MapStep3054Projection> {
    // The ordinary natural chain is already past the two village hand-ins.
    // Only a current actual child after 3157 is in this narrow projection;
    // legacy missing-child repairs remain outside this operation.
    if ![3145, 4873, 3157].iter().all(|id| completed.contains(id))
        || !active.contains(&3054)
        || child_eligibility(3054, active, completed) != ChildEligibility::Eligible
        || active
            .iter()
            .enumerate()
            .any(|(i, id)| active[..i].contains(id))
        || completed
            .iter()
            .enumerate()
            .any(|(i, id)| completed[..i].contains(id))
        || active.iter().any(|id| completed.contains(id))
    {
        return None;
    }
    let next_active: Vec<_> = active.iter().copied().filter(|id| *id != 3054).collect();
    let mut next_completed = completed.to_vec();
    next_completed.push(3054);
    // Original AddNextSteps must have nothing else to repair. Don't partially
    // normalize an unrelated active parent in this deliberately narrow path.
    if !missing_child_entries(&next_active, &next_completed).is_empty() {
        return None;
    }
    Some(MapStep3054Projection {
        expected_active: active.to_vec(),
        expected_completed: completed.to_vec(),
        next_active,
        next_completed,
    })
}

#[cfg(test)]
mod map_3054_projection_tests {
    use super::*;

    #[test]
    fn projection_signature_keeps_native_owner_text_and_role_identity() {
        // Type-only check: never construct an account, character, entry or
        // clear proof. The live adapter can use native identity types rather
        // than invent a numeric account surrogate.
        let _ = plan_3054_projection::<&str, u16>;
    }

    #[test]
    fn detached_catalog_lists_preserve_parent_order_and_unrelated_entries() {
        // Abstract list arithmetic only. This test does not construct a
        // character, an owner, an admitted route or a verified map event.
        let active = [3146, 3054, 9];
        let completed = [3145, 4873, 3157, 10];
        let candidate = project_3054_lists(&active, &completed).unwrap();
        assert_eq!(candidate.expected_active, active);
        assert_eq!(candidate.expected_completed, completed);
        assert_eq!(candidate.next_active, [3146, 9]);
        assert_eq!(candidate.next_completed, [3145, 4873, 3157, 10, 3054]);
        assert_eq!(
            parent_ready(3146, &candidate.next_completed, &candidate.next_completed),
            Some(true)
        );
        assert!(!candidate.next_completed.contains(&3146));
        assert!(project_3054_lists(&candidate.next_active, &candidate.next_completed).is_none());
    }

    #[test]
    fn detached_progress_cleanup_keeps_other_keys_and_missing_sections() {
        // Abstract catalog-list/map arithmetic only. No real character or
        // current-entry proof is invented to exercise the copy operation.
        let active = [3146, 3054, 9];
        let completed = [3145, 4873, 3157, 10];
        let candidate = project_3054_lists(&active, &completed).unwrap();
        let keys = [
            "npc_quest_ready",
            "epic_hunt_counts",
            "quest_hunt_ready",
            "wisdom_map_ready",
            "quest_clear_counts",
            "quest_last_clear_day",
        ];
        let mut original = BTreeMap::new();
        for key in keys.into_iter().take(5) {
            original.insert(
                key.to_string(),
                BTreeMap::from([
                    ("3054".to_string(), 1),
                    ("3157".to_string(), 2),
                    ("3146".to_string(), 3),
                    ("other".to_string(), 4),
                ]),
            );
        }
        original.insert(
            "unrelated".to_string(),
            BTreeMap::from([("3054".to_string(), 5)]),
        );
        let before = original.clone();
        let result = candidate
            .project_progress_sections(&active, &completed, &original)
            .unwrap();
        assert_eq!(original, before);
        assert_eq!(result.len(), original.len());
        for key in keys.into_iter().take(5) {
            assert_eq!(
                result[key],
                BTreeMap::from([
                    ("3157".to_string(), 2),
                    ("3146".to_string(), 3),
                    ("other".to_string(), 4),
                ])
            );
        }
        assert!(!result.contains_key(keys[5]));
        assert_eq!(result["unrelated"], original["unrelated"]);
        assert!(
            candidate
                .project_progress_sections(&[3146], &completed, &original)
                .is_none()
        );
        assert!(
            candidate
                .project_progress_sections(&active, &[3145, 4873], &original)
                .is_none()
        );
        assert!(
            candidate
                .project_progress_sections(
                    candidate.next_active(),
                    candidate.next_completed(),
                    &original
                )
                .is_none()
        );
        let all_present = BTreeMap::from([(
            keys[5].to_string(),
            BTreeMap::from([("3054".to_string(), 1)]),
        )]);
        let result = candidate
            .project_progress_sections(&active, &completed, &all_present)
            .unwrap();
        assert!(result[keys[5]].is_empty());
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn detached_invalid_lists_cannot_produce_a_map_step_projection() {
        for (active, completed) in [
            (vec![3146, 3054], vec![3145, 4873]),
            (vec![3146, 3054], vec![3145, 4873, 3157, 3146]),
            (vec![3146, 3054], vec![3145, 4873, 3157, 3054]),
            (vec![3054], vec![3145, 4873, 3157]),
            (vec![3146], vec![3145, 4873, 3157]),
            (vec![3146, 3054, 3054], vec![3145, 4873, 3157]),
            (vec![3146, 3054], vec![3145, 4873, 3157, 3157]),
            (vec![3146, 3054, 8736], vec![3145, 4873, 3157]),
        ] {
            assert!(project_3054_lists(&active, &completed).is_none());
        }
    }
}
