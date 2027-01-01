//! Fixed original World Tree ordinary daily/weekly count display only.
//! fd72 Activities03/GameServer.WorldTreeDisplay.cs
//! 4f9c3b5db29552c0ce6791f5e4b66d5ff98128ba (count clamp),
//! WorldTree.Pvf.cs b63506035f9d9620ed03698f306ec572f9638c02 (goal table).
//! No challenge, raid, claim mask, points, role, task fact, qualification,
//! state update, entry, location or protocol is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrdinaryTreeMissionGroup {
    Daily,
    Weekly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TreeProgressDisplay {
    pub count: i32,
    pub source_goal: i32,
}

/// Describe only the source goal and an independently observed count.
/// Unknown observations or group/ID combinations are not shown as zero.
pub fn observed_ordinary_tree_progress(
    group: OrdinaryTreeMissionGroup,
    id: u8,
    observed_count: Option<i32>,
) -> Option<TreeProgressDisplay> {
    use OrdinaryTreeMissionGroup::*;
    let source_goal = match (group, id) {
        (Daily, 0) => 3,
        (Daily, 1..=3) => 1,
        (Weekly, 4 | 6 | 7) => 3,
        (Weekly, 5) => 1,
        _ => return None,
    };
    Some(TreeProgressDisplay {
        count: observed_count?.clamp(0, source_goal),
        source_goal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use OrdinaryTreeMissionGroup::*;

    #[test]
    fn source_eight_ordinary_mission_labels_clamp_observed_counts() {
        for (group, id, goal) in [
            (Daily, 0, 3),
            (Daily, 1, 1),
            (Daily, 2, 1),
            (Daily, 3, 1),
            (Weekly, 4, 3),
            (Weekly, 5, 1),
            (Weekly, 6, 3),
            (Weekly, 7, 3),
        ] {
            for (count, expected) in [
                (i32::MIN, 0),
                (-1, 0),
                (0, 0),
                (goal - 1, goal - 1),
                (goal, goal),
                (goal + 1, goal),
                (i32::MAX, goal),
            ] {
                assert_eq!(
                    observed_ordinary_tree_progress(group, id, Some(count)),
                    Some(TreeProgressDisplay {
                        count: expected,
                        source_goal: goal
                    })
                );
            }
        }
    }

    #[test]
    fn missing_observation_or_wrong_group_never_invents_progress() {
        for id in 0..=7 {
            let (right, wrong) = if id <= 3 {
                (Daily, Weekly)
            } else {
                (Weekly, Daily)
            };
            assert!(observed_ordinary_tree_progress(right, id, None).is_none());
            assert!(observed_ordinary_tree_progress(wrong, id, Some(0)).is_none());
        }
        for id in [8, 9, u8::MAX] {
            assert!(observed_ordinary_tree_progress(Daily, id, Some(1)).is_none());
            assert!(observed_ordinary_tree_progress(Weekly, id, Some(1)).is_none());
        }
    }
}
