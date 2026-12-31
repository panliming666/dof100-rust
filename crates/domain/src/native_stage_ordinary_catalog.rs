//! Versioned source-fact classification, not a historical release catalog or entry grant.
//! Fixed CN100 fd72e69992bcdf9cf46257469944832420df8a28:
//! StoryEntry.Pvf.cs df76fc0d9c82dff7f16a06a0737f209ff1eca3b2;
//! OrdinaryHunts.Pvf.cs 65ee01da94467b86a7e7063ac86aa93a621e881a;
//! LukeNormal.cs 4b5b572ae84706b2d7eaf00c5f60c3db778d7eaf.
use crate::{content_stage::ContentStage, native_ordinary_hunt_route_metadata};

pub const CLASSIFICATION_VERSION: u8 = 1;

/// These distinguish the original game modes even where two layouts share a map.
/// Base mode has no maze field in the verified source Door; it is never inferred
/// from a story quest or a room number.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum OrdinaryDungeonIdentity {
    Base { dungeon: u32 },
    AntonHunt { dungeon: u32, maze: u8 },
    LukeHunt { dungeon: u32, maze: u8 },
}

/// Original source facts only: do not interpret a source minimum role level,
/// gate level, or enemy level as a historical content stage or an admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinarySourceFacts {
    pub source_gate: u32,
    pub source_town: u32,
    pub source_area: u32,
    pub source_gate_minimum_level: u8,
    pub source_gate_completed_quest: Option<u32>,
    pub source_dungeon_minimum_level: u8,
    pub source_dungeon_completed_quest: Option<u32>,
    pub source_fixed_difficulty: u8,
    pub source_maze: Option<u8>,
    pub source_first_and_boss_map: Option<(u32, u32)>,
    /// The reference has no historical version classification. A separate
    /// explicit operator manifest is the only place for a stage rule.
    pub required_stage: Option<ContentStage>,
}

impl OrdinaryDungeonIdentity {
    pub fn source_facts(self) -> Option<OrdinarySourceFacts> {
        let (gate, town, area, gate_level, gate_quest, level, quest, difficulty, maze, maps) =
            match self {
                Self::Base { dungeon } => {
                    let level = match dungeon {
                        3 => 1,
                        5 => 3,
                        6 => 5,
                        7 => 11,
                        8 => 13,
                        9 => 8,
                        1000 => 14,
                        _ => return None,
                    };
                    (2, 38, 2, 1, None, level, None, 0, None, None)
                }
                Self::AntonHunt { dungeon, maze } => {
                    if maze != 0 || !matches!(dungeon, 9595 | 9597 | 9599..=9606) {
                        return None;
                    }
                    let layout = native_ordinary_hunt_route_metadata::layout(dungeon, maze)?;
                    if layout.source_level != 85 {
                        return None;
                    }
                    (
                        28,
                        20,
                        2,
                        84,
                        Some(3757),
                        85,
                        None,
                        2,
                        Some(maze),
                        Some((layout.first_map, layout.boss_map)),
                    )
                }
                Self::LukeHunt { dungeon, maze } => {
                    if maze != 0
                        || !matches!(
                            dungeon,
                            5054 | 5055
                                | 5056
                                | 5057
                                | 5058
                                | 5059
                                | 5060
                                | 5061
                                | 5062
                                | 5064
                                | 5065
                                | 100000153
                                | 100000154
                                | 100000155
                        )
                    {
                        return None;
                    }
                    let layout = native_ordinary_hunt_route_metadata::layout(dungeon, maze)?;
                    if layout.source_level != 90 {
                        return None;
                    }
                    (
                        42,
                        22,
                        4,
                        85,
                        Some(3779),
                        90,
                        Some(4872),
                        2,
                        Some(maze),
                        Some((layout.first_map, layout.boss_map)),
                    )
                }
            };
        Some(OrdinarySourceFacts {
            source_gate: gate,
            source_town: town,
            source_area: area,
            source_gate_minimum_level: gate_level,
            source_gate_completed_quest: gate_quest,
            source_dungeon_minimum_level: level,
            source_dungeon_completed_quest: quest,
            source_fixed_difficulty: difficulty,
            source_maze: maze,
            source_first_and_boss_map: maps,
            required_stage: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_stage_manifest::{StageContentKey, StageManifest};
    use OrdinaryDungeonIdentity as D;

    #[test]
    fn fixed_source_identities_remain_unclassified() {
        let manifest = StageManifest::default();
        let base = [(3, 1), (5, 3), (6, 5), (7, 11), (8, 13), (9, 8), (1000, 14)];
        let anton = [9595, 9597, 9599, 9600, 9601, 9602, 9603, 9604, 9605, 9606];
        let luke = [
            5054, 5055, 5056, 5057, 5059, 5064, 5061, 100000153, 100000154, 100000155, 5058, 5060,
            5065, 5062,
        ];
        assert_eq!(base.len() + anton.len() + luke.len(), 31);
        for (dungeon, level) in base {
            let key = D::Base { dungeon };
            let facts = key.source_facts().unwrap();
            assert_eq!(facts.source_dungeon_minimum_level, level);
            assert_eq!(facts.source_maze, None);
            assert_eq!(facts.source_gate_completed_quest, None);
            assert_eq!(facts.required_stage, None);
            assert!(StageContentKey::OrdinaryDungeon(key).is_source_known());
            assert_eq!(
                manifest.configured_stage(StageContentKey::OrdinaryDungeon(key)),
                None
            );
        }
        for dungeon in anton {
            let key = D::AntonHunt { dungeon, maze: 0 };
            let facts = key.source_facts().unwrap();
            assert_eq!(facts.source_gate_completed_quest, Some(3757));
            assert_eq!(facts.source_dungeon_minimum_level, 85);
            assert_eq!(facts.required_stage, None);
            assert!(StageContentKey::OrdinaryDungeon(key).is_source_known());
            assert_eq!(
                manifest.configured_stage(StageContentKey::OrdinaryDungeon(key)),
                None
            );
            assert!(D::LukeHunt { dungeon, maze: 0 }.source_facts().is_none());
        }
        for dungeon in luke {
            let key = D::LukeHunt { dungeon, maze: 0 };
            let facts = key.source_facts().unwrap();
            assert_eq!(facts.source_gate_completed_quest, Some(3779));
            assert_eq!(facts.source_dungeon_completed_quest, Some(4872));
            assert_eq!(facts.source_dungeon_minimum_level, 90);
            assert_eq!(facts.required_stage, None);
            assert!(StageContentKey::OrdinaryDungeon(key).is_source_known());
            assert_eq!(
                manifest.configured_stage(StageContentKey::OrdinaryDungeon(key)),
                None
            );
            assert!(D::AntonHunt { dungeon, maze: 0 }.source_facts().is_none());
        }
        // Shared map endpoints do not collapse two actual dungeon identities.
        assert_ne!(
            D::LukeHunt {
                dungeon: 5054,
                maze: 0
            },
            D::LukeHunt {
                dungeon: 100000153,
                maze: 0
            }
        );
        for key in [
            D::Base { dungeon: 101 },
            D::Base { dungeon: 9595 },
            D::Base { dungeon: 5054 },
            D::AntonHunt {
                dungeon: 210,
                maze: 0,
            },
            D::AntonHunt {
                dungeon: 9596,
                maze: 0,
            },
            D::AntonHunt {
                dungeon: 9595,
                maze: 1,
            },
            D::LukeHunt {
                dungeon: 5109,
                maze: 0,
            },
            D::LukeHunt {
                dungeon: 5054,
                maze: 1,
            },
        ] {
            assert!(key.source_facts().is_none());
            assert!(!StageContentKey::OrdinaryDungeon(key).is_source_known());
            assert_eq!(
                manifest.configured_stage(StageContentKey::OrdinaryDungeon(key)),
                None
            );
        }
    }
}
