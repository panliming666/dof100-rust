//! Fixed public fd72 exclusive-scene room content. This provider serves only
//! typed room content; it cannot create/enter a run, certify kills, complete
//! a quest, award items, or publish a live packet without its future caller's
//! independently established ordinary source lifecycle.
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExclusiveScene {
    AwakeningTrial,
    EnlightenmentMemory,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneRoom {
    TrialEntry,
    TrialBattle,
    TrialMemoryLayer,
    EnlightenmentMemory,
}

/// Static source actor use, not an observed kill/settlement/permission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActorUse {
    SceneDummy,
    TrialOpponent,
    OtherSourceActor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneActor {
    pub id: u16,
    pub code: u32,
    pub level: u8,
    pub kind: u8,
    pub source_index: u32,
    pub usage: ActorUse,
}

const DUMMY: SceneActor = SceneActor {
    id: 402,
    code: 107009972,
    level: 100,
    kind: 3,
    source_index: 0,
    usage: ActorUse::SceneDummy,
};

const BATTLE: &[SceneActor] = &[
    DUMMY,
    SceneActor {
        id: 403,
        code: 25437,
        level: 100,
        kind: 5,
        source_index: 0,
        usage: ActorUse::TrialOpponent,
    },
    SceneActor {
        id: 404,
        code: 5449,
        level: 100,
        kind: 5,
        source_index: 1,
        usage: ActorUse::TrialOpponent,
    },
    SceneActor {
        id: 405,
        code: 10456,
        level: 100,
        kind: 5,
        source_index: 2,
        usage: ActorUse::TrialOpponent,
    },
];
const LAYER: &[SceneActor] = &[DUMMY];
const ENLIGHTENMENT: &[SceneActor] = &[
    DUMMY,
    SceneActor {
        id: 403,
        code: 109011017,
        level: 100,
        kind: 0,
        source_index: 1,
        usage: ActorUse::OtherSourceActor,
    },
];

/// Fixed source SendTrialRoomAsync places 0/1/2 in N29 byte2. Values are
/// content variants only, never permission to move or change stage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomProjection {
    Ordinary,
    TrialMemoryLayer,
    TrialReturnBattle,
}

impl ExclusiveScene {
    pub fn dungeon(self) -> u32 {
        match self {
            Self::AwakeningTrial => 100000194,
            Self::EnlightenmentMemory => 100000175,
        }
    }

    /// Typed scene scope is required: these numerical IDs can occur in
    /// other independent catalogs. The map alone never selects a route.
    pub fn room(self, map: u32) -> Option<SceneRoom> {
        match (self, map) {
            (Self::AwakeningTrial, 100000354) => Some(SceneRoom::TrialEntry),
            (Self::AwakeningTrial, 100000355) => Some(SceneRoom::TrialBattle),
            (Self::AwakeningTrial, 100000442) => Some(SceneRoom::TrialMemoryLayer),
            (Self::EnlightenmentMemory, 100000443) => Some(SceneRoom::EnlightenmentMemory),
            _ => None,
        }
    }
}

impl SceneRoom {
    pub fn map(self) -> u32 {
        match self {
            Self::TrialEntry => 100000354,
            Self::TrialBattle => 100000355,
            Self::TrialMemoryLayer => 100000442,
            Self::EnlightenmentMemory => 100000443,
        }
    }
    pub fn coordinates(self) -> (u8, u8) {
        match self {
            Self::TrialEntry | Self::EnlightenmentMemory => (0, 0),
            Self::TrialBattle | Self::TrialMemoryLayer => (1, 0),
        }
    }
    pub fn actors(self) -> &'static [SceneActor] {
        match self {
            Self::TrialEntry => &[],
            Self::TrialBattle => BATTLE,
            Self::TrialMemoryLayer => LAYER,
            Self::EnlightenmentMemory => ENLIGHTENMENT,
        }
    }

    /// Fixed source full N29 content (mode1), preserving original placement
    /// indices when the caller filters already-observed actors. Filtering
    /// matches the original StartMap content operation; it validates no
    /// live exclusion, actor death, quest, account or room movement.
    pub fn body29(
        self,
        seed: u32,
        projection: RoomProjection,
        excluded: &BTreeSet<u32>,
    ) -> Option<Vec<u8>> {
        let transition = match projection {
            RoomProjection::Ordinary => 0,
            RoomProjection::TrialMemoryLayer if self == Self::TrialMemoryLayer => 1,
            RoomProjection::TrialReturnBattle if self == Self::TrialBattle => 2,
            _ => return None,
        };
        let actors: Vec<_> = self
            .actors()
            .iter()
            .filter(|actor| !excluded.contains(&u32::from(actor.id)))
            .collect();
        // Same full 23+22*n framing used by the existing native ordinary
        // room/acceleration providers; no special route in ordinary3_room.
        let mut out = vec![0u8; 23 + 22 * actors.len()];
        let (x, y) = self.coordinates();
        out[0] = x;
        out[1] = y;
        out[2] = transition;
        out[3..7].copy_from_slice(&seed.to_le_bytes());
        out[7] = 2;
        out[9] = 1;
        out[13] = 1;
        out[14..18].copy_from_slice(&self.map().to_le_bytes());
        out[18] = u8::try_from(actors.len()).ok()?;
        for (i, actor) in actors.into_iter().enumerate() {
            let at = 19 + 22 * i;
            out[at + 2..at + 6].copy_from_slice(&actor.source_index.to_le_bytes());
            out[at + 6..at + 8].copy_from_slice(&actor.id.to_le_bytes());
            out[at + 8..at + 12].copy_from_slice(&actor.code.to_le_bytes());
            out[at + 12] = actor.level;
            out[at + 13] = actor.kind;
            out[at + 16] = 255;
        }
        *out.last_mut()? = 255;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::Value;

    #[test]
    fn exclusive_scene_content_scope_and_indices() {
        let trial = ExclusiveScene::AwakeningTrial;
        let memory = ExclusiveScene::EnlightenmentMemory;
        assert!(trial.room(100000443).is_none() && memory.room(100000355).is_none());
        assert!(trial.room(trial.dungeon()).is_none());
        assert_eq!(SceneRoom::TrialEntry.actors().len(), 0);
        let battle = trial.room(100000355).unwrap();
        assert_eq!(
            battle
                .actors()
                .iter()
                .filter(|a| a.usage == ActorUse::TrialOpponent)
                .count(),
            3
        );
        let out = battle
            .body29(
                523124044,
                RoomProjection::TrialReturnBattle,
                &BTreeSet::from([403, 404]),
            )
            .unwrap();
        assert_eq!(out.len(), 67);
        assert_eq!(out[2], 2);
        assert_eq!(out[18], 2);
        // Both original placement vectors remain source-indexed: dummy0,
        // APC405 index2. Never reindex after filtering.
        assert_eq!(&out[21..25], &0u32.to_le_bytes());
        assert_eq!(&out[43..47], &2u32.to_le_bytes());
        assert_eq!(&out[47..49], &405u16.to_le_bytes());
        assert!(
            SceneRoom::EnlightenmentMemory
                .body29(0, RoomProjection::TrialReturnBattle, &BTreeSet::new())
                .is_none()
        );
        assert!(
            SceneRoom::TrialEntry
                .body29(0, RoomProjection::TrialMemoryLayer, &BTreeSet::new())
                .is_none()
        );
    }

    #[test]
    #[ignore = "requires private local deterministic output of fixed fd72 static source exporter"]
    fn exclusive_scene_content_exact_source_bodies() {
        // Public static source room projection only, no accounts, actors
        // inserted into a live run, credentials or real state.
        let path = std::env::var_os("EXCLUSIVE_SCENE_SOURCE_JSON").expect("source export required");
        let data: Value =
            serde_json::from_slice(&std::fs::read(path).expect("source export read failed"))
                .expect("source export malformed");
        assert_eq!(
            data["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let cases = data["Cases"].as_array().expect("source cases required");
        use RoomProjection::{Ordinary, TrialMemoryLayer, TrialReturnBattle};
        use SceneRoom::{EnlightenmentMemory, TrialBattle, TrialEntry, TrialMemoryLayer as Layer};
        let expected: &[(SceneRoom, u32, RoomProjection, u8, &[u32])] = &[
            (TrialEntry, 523124044, Ordinary, 0, &[]),
            (TrialBattle, 523124044, Ordinary, 0, &[]),
            (TrialBattle, 523124044, TrialReturnBattle, 2, &[403, 404]),
            (
                TrialBattle,
                523124044,
                TrialReturnBattle,
                2,
                &[403, 404, 405],
            ),
            (Layer, 523124044, TrialMemoryLayer, 1, &[]),
            (Layer, 523124044, TrialMemoryLayer, 1, &[402]),
            (EnlightenmentMemory, 523124044, Ordinary, 0, &[]),
            (EnlightenmentMemory, 523124044, Ordinary, 0, &[402]),
            (TrialBattle, 17, Ordinary, 0, &[999999]),
        ];
        assert_eq!(cases.len(), expected.len());
        for (case, &(room, seed, projection, transition, excluded)) in cases.iter().zip(expected) {
            assert_eq!(case["Map"], room.map());
            assert_eq!(case["Seed"], seed);
            assert_eq!(case["Transition"], transition);
            assert_eq!(case["Excluded"], serde_json::json!(excluded));
            let source = STANDARD
                .decode(case["Body"].as_str().expect("source body"))
                .expect("source base64");
            let native = room
                .body29(seed, projection, &excluded.iter().copied().collect())
                .expect("native source room");
            assert!(
                native == source,
                "exact static source room content mismatch"
            );
        }
        println!(
            "NATIVE_EXCLUSIVE_SCENE_CONTENT_PASS rooms=4 comparisons=9 static_only=true no_entry=true"
        );
    }
}
