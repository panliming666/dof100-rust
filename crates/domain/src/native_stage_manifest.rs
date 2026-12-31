//! Trusted operator stage rules keyed by already-known current CN100 content.
//! No historical 86/90/95 catalog is asserted, and no entry authority is granted.

use crate::{
    RogerRecipe, SERIA_SHOP, SeriaOffer,
    content_stage::{ContentAdmission, ContentRequirement, ContentStage, ProgressionPolicy},
    native_clear_quests, native_early_quest4873, native_early_story3145, native_hunts,
    native_stage_ordinary_catalog::OrdinaryDungeonIdentity,
    native_story, native_story_full_clear, native_tutorial,
    raid_admission::RaidMode,
};
use std::collections::BTreeMap;

/// A closed set of identities already represented by the existing domain
/// catalogs. A key is only descriptive; it does not prove a selected role,
/// current run, actor, map permission, payment or quest eligibility.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StageContentKey {
    Tutorial {
        job: u8,
        dungeon: u32,
    },
    Story {
        quest: u16,
        dungeon: u32,
        maze: u8,
    },
    /// Exact ordinary route identity; not an admission or historical classification.
    OrdinaryDungeon(OrdinaryDungeonIdentity),
    RaidFirstMap {
        mode: RaidMode,
        map: u32,
    },
    Hunt {
        quest: u16,
        dungeon: u32,
    },
    Clear {
        quest: u16,
        dungeon: u32,
    },
    ShopOffer {
        shop: u32,
        item: u32,
    },
    /// Exact current material-production recipe, shared by Roger and Melvin.
    /// Native C25 has no NPC ID; original location/eligibility is separate.
    ProductionRecipe {
        recipe: u32,
    },
    /// Exact source-supported ordinary new quest offer only.
    QuestOffer {
        quest: u16,
    },
}

impl StageContentKey {
    /// Current 100CN identity only, not a historical minimum stage.
    pub fn is_source_known(self) -> bool {
        match self {
            Self::Tutorial { job, dungeon } => {
                native_tutorial::ordinary_tutorial(job).is_some_and(|r| r.dungeon == dungeon)
            }
            Self::Story {
                quest,
                dungeon,
                maze,
            } => {
                native_story::route(quest, dungeon, maze).is_some()
                    || native_story_full_clear::route(quest, dungeon, maze).is_some()
                    || native_early_story3145::route(quest, dungeon, maze).is_some()
            }
            Self::OrdinaryDungeon(identity) => identity.source_facts().is_some(),
            Self::RaidFirstMap { mode, map } => mode.first_maps().contains(&map),
            Self::Hunt { quest, dungeon } => native_hunts::definition(quest).is_some_and(|d| {
                d.source == native_hunts::HuntCreditSource::Ordinary
                    && d.targets.iter().any(|target| match target.dungeon {
                        native_hunts::HuntDungeon::Exact(id) => id == dungeon,
                        native_hunts::HuntDungeon::Listed(ids) => ids.contains(&dungeon),
                    })
            }),
            Self::Clear { quest, dungeon } => native_clear_quests::definition(quest)
                .is_some_and(|d| d.dungeons.iter().any(|&(id, _)| id == dungeon)),
            Self::ShopOffer { shop, item } => {
                shop == SERIA_SHOP && SeriaOffer::lookup(item).is_ok()
            }
            Self::ProductionRecipe { recipe } => RogerRecipe::lookup(recipe).is_some(),
            Self::QuestOffer { quest } => quest == native_early_quest4873::QUEST,
        }
    }
}

/// Room checks reuse a configured route requirement only after validating the
/// exact room membership. A map identifier by itself is not admission evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageRoomKey {
    Tutorial {
        job: u8,
        dungeon: u32,
        map: u32,
    },
    Story {
        quest: u16,
        dungeon: u32,
        maze: u8,
        map: u32,
    },
}

impl StageRoomKey {
    pub fn source_route(self) -> Option<StageContentKey> {
        match self {
            Self::Tutorial { job, dungeon, map } => native_tutorial::ordinary_tutorial(job)
                .filter(|r| r.dungeon == dungeon && r.rooms.iter().any(|room| room.map == map))
                .map(|_| StageContentKey::Tutorial { job, dungeon }),
            Self::Story {
                quest,
                dungeon,
                maze,
                map,
            } => {
                let present = native_story::route(quest, dungeon, maze)
                    .is_some_and(|r| r.room(map).is_some())
                    || native_story_full_clear::route(quest, dungeon, maze)
                        .is_some_and(|r| r.rooms.iter().any(|room| room.map == map))
                    || native_early_story3145::room(quest, dungeon, maze, map).is_some();
                present.then_some(StageContentKey::Story {
                    quest,
                    dungeon,
                    maze,
                })
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageRule {
    pub key: StageContentKey,
    /// Explicit operator progression policy, not a historical-release claim.
    pub required_stage: ContentStage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageManifestError {
    UnknownSourceKey(StageContentKey),
    DuplicateKey(StageContentKey),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageDecision {
    pub source_known: bool,
    /// None means no explicit operator policy. Even a known CN100 identity
    /// has an unknown historical requirement without independent evidence.
    pub configured_stage: Option<ContentStage>,
    pub admission: ContentAdmission,
}

/// Server-owned configuration only. Parse and establish its trust in the
/// future host, never populate it from a network request. An empty manifest is
/// the default: CN100 unchanged, earlier stages fail closed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StageManifest {
    rules: BTreeMap<StageContentKey, ContentStage>,
}

impl StageManifest {
    /// Validates the entire configuration before exposing any rules. A repeated
    /// key is rejected even when its two requirements are identical.
    pub fn from_server_config(rules: &[StageRule]) -> Result<Self, StageManifestError> {
        let mut known = BTreeMap::new();
        for rule in rules {
            if !rule.key.is_source_known() {
                return Err(StageManifestError::UnknownSourceKey(rule.key));
            }
            if known.insert(rule.key, rule.required_stage).is_some() {
                return Err(StageManifestError::DuplicateKey(rule.key));
            }
        }
        Ok(Self { rules: known })
    }

    pub fn configured_stage(&self, key: StageContentKey) -> Option<ContentStage> {
        self.rules.get(&key).copied()
    }

    /// Original gate must be evaluated independently on actual trusted state.
    /// A stage requirement may further restrict it, never replace it.
    pub fn admit(
        &self,
        policy: ProgressionPolicy,
        key: StageContentKey,
        original_allowed: bool,
    ) -> StageDecision {
        self.decide(
            policy,
            key.is_source_known(),
            self.configured_stage(key),
            original_allowed,
        )
    }

    /// Validates the room against its exact current route before inheriting a
    /// configured requirement. Original room/run/party checks are still mandatory.
    pub fn admit_room(
        &self,
        policy: ProgressionPolicy,
        room: StageRoomKey,
        original_allowed: bool,
    ) -> StageDecision {
        let route = room.source_route();
        self.decide(
            policy,
            route.is_some(),
            route.and_then(|key| self.configured_stage(key)),
            original_allowed,
        )
    }

    fn decide(
        &self,
        policy: ProgressionPolicy,
        source_known: bool,
        configured_stage: Option<ContentStage>,
        original_allowed: bool,
    ) -> StageDecision {
        // Verified here means the trusted explicit operator rule for a
        // catalog-verified current identity, not a verified historical release.
        let requirement =
            configured_stage.map_or(ContentRequirement::Unknown, ContentRequirement::Verified);
        StageDecision {
            source_known,
            configured_stage,
            admission: policy.admit_content(original_allowed, requirement),
        }
    }
}
