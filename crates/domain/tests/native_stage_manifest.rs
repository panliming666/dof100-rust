use dof100_domain::{
    AccountId, CharacterId, SERIA_SHOP, SeriaOffer,
    content_stage::{ContentAdmission, ContentStage, ProgressionPolicy},
    native_stage_manifest::{
        StageContentKey, StageManifest, StageManifestError, StageRoomKey, StageRule,
    },
    raid_admission::{
        RaidAdmission, RaidAdmissionError, RaidCalendar, RaidKind, RaidMemberId, RaidMemberView,
        RaidMode, RaidQuota,
    },
};

use ContentAdmission::{Allowed, OriginalDenied, StageLocked, UnknownRequirement};
use ContentStage::{Level86, Level90, Level95, Level100};

const TUTORIAL: StageContentKey = StageContentKey::Tutorial {
    job: 9,
    dungeon: 10001,
};
const STORY: StageContentKey = StageContentKey::Story {
    quest: 3581,
    dungeon: 91,
    maze: 0,
};
const FULL_STORY: StageContentKey = StageContentKey::Story {
    quest: 3536,
    dungeon: 89,
    maze: 1,
};
const GUIDE: StageContentKey = StageContentKey::RaidFirstMap {
    mode: RaidMode::SiroccoGuide,
    map: 100000387,
};
const HUNT: StageContentKey = StageContentKey::Hunt {
    quest: 3520,
    dungeon: 80,
};
const CLEAR: StageContentKey = StageContentKey::Clear {
    quest: 6400,
    dungeon: 7601,
};
const UNKNOWN: StageContentKey = StageContentKey::Tutorial {
    job: 9,
    dungeon: 10002,
};

fn rule(key: StageContentKey, required_stage: ContentStage) -> StageRule {
    StageRule {
        key,
        required_stage,
    }
}

fn policy(stage: ContentStage) -> ProgressionPolicy {
    ProgressionPolicy::new(stage)
}

#[test]
fn actual_current_catalog_identity_is_mode_quest_and_route_specific() {
    for key in [TUTORIAL, STORY, FULL_STORY, GUIDE, HUNT, CLEAR] {
        assert!(key.is_source_known(), "{key:?}");
    }
    for wrong in [
        UNKNOWN,
        StageContentKey::Tutorial {
            job: 16,
            dungeon: 10001,
        },
        StageContentKey::Story {
            quest: 3581,
            dungeon: 91,
            maze: 1,
        },
        StageContentKey::RaidFirstMap {
            mode: RaidMode::SiroccoSquad,
            map: 100000387,
        },
        StageContentKey::Hunt {
            quest: 3520,
            dungeon: 81,
        },
        StageContentKey::Hunt {
            quest: 2942,
            dungeon: 5097,
        },
        StageContentKey::Clear {
            quest: 6400,
            dungeon: 1,
        },
    ] {
        assert!(!wrong.is_source_known(), "{wrong:?}");
        assert_eq!(
            StageManifest::from_server_config(&[rule(wrong, Level86)]),
            Err(StageManifestError::UnknownSourceKey(wrong))
        );
    }
}

#[test]
fn explicit_config_is_policy_not_inferred_historical_matching() {
    let manifest = StageManifest::from_server_config(&[
        rule(TUTORIAL, Level86),
        rule(STORY, Level90),
        rule(HUNT, Level95),
        rule(CLEAR, Level100),
    ])
    .unwrap();
    for (key, stage, minimum, expected) in [
        (TUTORIAL, Level86, Level86, Allowed),
        (STORY, Level86, Level90, StageLocked),
        (STORY, Level90, Level90, Allowed),
        (HUNT, Level90, Level95, StageLocked),
        (HUNT, Level95, Level95, Allowed),
        (CLEAR, Level95, Level100, StageLocked),
        (CLEAR, Level100, Level100, Allowed),
    ] {
        let decision = manifest.admit(policy(stage), key, true);
        assert!(decision.source_known);
        assert_eq!(decision.configured_stage, Some(minimum));
        assert_eq!(decision.admission, expected);
    }
    let absent = manifest.admit(policy(Level95), GUIDE, true);
    assert!(absent.source_known);
    assert_eq!(absent.configured_stage, None);
    assert_eq!(absent.admission, UnknownRequirement);
}

#[test]
fn stage_config_rejects_identical_duplicate_conflicting_duplicate_or_unknown_key() {
    for repeated in [Level86, Level95] {
        assert_eq!(
            StageManifest::from_server_config(
                &[rule(TUTORIAL, Level86), rule(TUTORIAL, repeated),]
            ),
            Err(StageManifestError::DuplicateKey(TUTORIAL))
        );
    }
    assert_eq!(
        StageManifest::from_server_config(&[rule(TUTORIAL, Level86), rule(UNKNOWN, Level86)]),
        Err(StageManifestError::UnknownSourceKey(UNKNOWN))
    );
}

#[test]
fn default_100_is_exact_original_gate_passthrough_even_without_stage_annotations() {
    let manifest = StageManifest::from_server_config(&[rule(TUTORIAL, Level86)]).unwrap();
    for key in [TUTORIAL, STORY, FULL_STORY, GUIDE, HUNT, CLEAR, UNKNOWN] {
        assert_eq!(
            manifest
                .admit(ProgressionPolicy::default(), key, true)
                .admission,
            Allowed
        );
        assert_eq!(
            manifest
                .admit(ProgressionPolicy::default(), key, false)
                .admission,
            OriginalDenied
        );
    }
}

#[test]
fn every_earlier_stage_fails_closed_on_known_unconfigured_or_unknown_identity() {
    let manifest = StageManifest::default();
    for stage in [Level86, Level90, Level95] {
        for key in [TUTORIAL, STORY, FULL_STORY, GUIDE, HUNT, CLEAR, UNKNOWN] {
            let decision = manifest.admit(policy(stage), key, true);
            assert_eq!(decision.source_known, key.is_source_known());
            assert_eq!(decision.configured_stage, None);
            assert_eq!(decision.admission, UnknownRequirement);
            assert_eq!(
                manifest.admit(policy(stage), key, false).admission,
                OriginalDenied
            );
        }
    }
}

#[test]
fn map_scopes_require_exact_source_route_and_inherit_only_that_config() {
    let manifest = StageManifest::from_server_config(&[
        rule(TUTORIAL, Level86),
        rule(STORY, Level90),
        rule(FULL_STORY, Level95),
    ])
    .unwrap();
    let tutorial_room = StageRoomKey::Tutorial {
        job: 9,
        dungeon: 10001,
        map: 61013,
    };
    let train_room = StageRoomKey::Story {
        quest: 3581,
        dungeon: 91,
        maze: 0,
        map: 70078,
    };
    let full_room = StageRoomKey::Story {
        quest: 3536,
        dungeon: 89,
        maze: 1,
        map: 92318,
    };
    for (room, route, stage) in [
        (tutorial_room, TUTORIAL, Level86),
        (train_room, STORY, Level90),
        (full_room, FULL_STORY, Level95),
    ] {
        assert_eq!(room.source_route(), Some(route));
        let decision = manifest.admit_room(policy(stage), room, true);
        assert!(decision.source_known);
        assert_eq!(decision.configured_stage, Some(stage));
        assert_eq!(decision.admission, Allowed);
        assert_eq!(
            manifest.admit_room(policy(stage), room, false).admission,
            OriginalDenied
        );
    }
    for bad in [
        StageRoomKey::Tutorial {
            job: 9,
            dungeon: 10001,
            map: 61020,
        },
        StageRoomKey::Story {
            quest: 3581,
            dungeon: 91,
            maze: 2,
            map: 70078,
        },
        StageRoomKey::Story {
            quest: 3581,
            dungeon: 91,
            maze: 0,
            map: 70171,
        },
    ] {
        assert_eq!(bad.source_route(), None);
        let decision = manifest.admit_room(policy(Level95), bad, true);
        assert!(!decision.source_known);
        assert_eq!(decision.configured_stage, None);
        assert_eq!(decision.admission, UnknownRequirement);
        // Default 100 still does not replace the real native room gate.
        assert_eq!(
            manifest.admit_room(policy(Level100), bad, false).admission,
            OriginalDenied
        );
    }
}

#[test]
fn configured_lower_stage_cannot_bypass_real_raid_level_gate() {
    let manifest = StageManifest::from_server_config(&[rule(GUIDE, Level86)]).unwrap();
    let calendar = RaidCalendar::from_unix_seconds(0);
    let roster = [RaidMemberView {
        member: RaidMemberId {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
        },
        level: 86,
        quota: RaidQuota::fresh(calendar),
        bag: &[],
    }];
    let original = RaidAdmission::prepare(RaidKind::Sirocco, &roster, calendar);
    assert!(matches!(original, Err(RaidAdmissionError::InvalidLevel)));
    let decision = manifest.admit(policy(Level86), GUIDE, original.is_ok());
    assert_eq!(decision.configured_stage, Some(Level86));
    assert_eq!(decision.admission, OriginalDenied);
}

#[test]
fn explicit_hunt_and_clear_rules_never_replace_verified_quest_or_combat_gate() {
    let manifest =
        StageManifest::from_server_config(&[rule(HUNT, Level86), rule(CLEAR, Level86)]).unwrap();
    for key in [HUNT, CLEAR] {
        assert_eq!(
            manifest.admit(policy(Level86), key, false).admission,
            OriginalDenied
        );
        assert_eq!(
            manifest.admit(policy(Level86), key, true).admission,
            Allowed
        );
    }
}

#[test]
fn only_the_exact_current_ordinary_seria_shop_catalog_can_be_configured() {
    for item in SeriaOffer::ITEMS {
        let key = StageContentKey::ShopOffer {
            shop: SERIA_SHOP,
            item,
        };
        assert!(key.is_source_known());
        let empty = StageManifest::default();
        assert_eq!(
            empty.admit(policy(Level86), key, true).admission,
            UnknownRequirement
        );
        let configured = StageManifest::from_server_config(&[rule(key, Level90)]).unwrap();
        assert_eq!(
            configured.admit(policy(Level90), key, true).admission,
            Allowed
        );
        assert_eq!(
            configured.admit(policy(Level90), key, false).admission,
            OriginalDenied
        );
    }
    for key in [
        StageContentKey::ShopOffer {
            shop: 16,
            item: 3033,
        },
        StageContentKey::ShopOffer {
            shop: SERIA_SHOP,
            item: 490711078,
        },
        StageContentKey::ShopOffer {
            shop: SERIA_SHOP,
            item: 0,
        },
    ] {
        assert!(!key.is_source_known());
        assert_eq!(
            StageManifest::from_server_config(&[rule(key, Level86)]),
            Err(StageManifestError::UnknownSourceKey(key))
        );
    }
}

#[test]
fn exact_3145_route_and_six_rooms_are_configurable_not_historical_unlocks() {
    let key = StageContentKey::Story {
        quest: 3145,
        dungeon: 3,
        maze: 1,
    };
    assert!(key.is_source_known());
    let empty = StageManifest::default();
    let manifest = StageManifest::from_server_config(&[rule(key, Level90)]).unwrap();
    for map in [76121, 76122, 76123, 76124, 76125, 76126] {
        let room = StageRoomKey::Story {
            quest: 3145,
            dungeon: 3,
            maze: 1,
            map,
        };
        assert_eq!(room.source_route(), Some(key));
        assert_eq!(
            empty.admit_room(policy(Level90), room, true).admission,
            UnknownRequirement
        );
        assert_eq!(
            manifest.admit_room(policy(Level86), room, true).admission,
            StageLocked
        );
        assert_eq!(
            manifest.admit_room(policy(Level90), room, true).admission,
            Allowed
        );
        assert_eq!(
            manifest.admit_room(policy(Level100), room, false).admission,
            OriginalDenied
        );
    }
    for wrong in [
        StageContentKey::Story {
            quest: 3146,
            dungeon: 3,
            maze: 1,
        },
        StageContentKey::Story {
            quest: 3145,
            dungeon: 4,
            maze: 1,
        },
        StageContentKey::Story {
            quest: 3145,
            dungeon: 3,
            maze: 0,
        },
    ] {
        assert!(!wrong.is_source_known());
        assert_eq!(
            StageManifest::from_server_config(&[rule(wrong, Level90)]),
            Err(StageManifestError::UnknownSourceKey(wrong))
        );
    }
    for wrong in [
        StageRoomKey::Story {
            quest: 3145,
            dungeon: 3,
            maze: 1,
            map: 76127,
        },
        StageRoomKey::Story {
            quest: 3145,
            dungeon: 4,
            maze: 1,
            map: 76121,
        },
        StageRoomKey::Story {
            quest: 3145,
            dungeon: 3,
            maze: 0,
            map: 76121,
        },
        StageRoomKey::Story {
            quest: 3146,
            dungeon: 3,
            maze: 1,
            map: 76121,
        },
    ] {
        assert_eq!(wrong.source_route(), None);
        assert_eq!(
            manifest.admit_room(policy(Level90), wrong, true).admission,
            UnknownRequirement
        );
    }
}

#[test]
fn production_recipe_source_keys_are_exact_current_31_recipes() {
    // Independent expected current product20 IDs, not historical unlock claims.
    let exact = [
        5057, 5058, 5059, 5060, 5061, 5062, 5063, 5064, 5065, 5066, 5067, 5068, 5069, 5070,
        5071, 5072, 5073, 5074, 5075, 5076, 5077, 5078, 5079, 5080, 5081, 5082, 5083, 5084,
        5085, 5101, 5102,
    ];
    let known: Vec<_> = (0..=5200)
        .filter(|&recipe| StageContentKey::ProductionRecipe { recipe }.is_source_known())
        .collect();
    assert_eq!(known, exact);
    for recipe in exact {
        let key = StageContentKey::ProductionRecipe { recipe };
        assert!(key.is_source_known());
        for stage in [Level86, Level90, Level95] {
            let decision = StageManifest::default().admit(policy(stage), key, true);
            assert!(decision.source_known);
            assert_eq!(decision.configured_stage, None);
            assert_eq!(decision.admission, UnknownRequirement);
        }
        assert_eq!(
            StageManifest::default()
                .admit(ProgressionPolicy::default(), key, true)
                .admission,
            Allowed
        );
    }
    // Unknown recipe, output item IDs and unrelated shop identity may not
    // be configured as a production recipe.
    for recipe in [0, 5056, 5086, 5100, 5103, 3241, 3240, 3033, u32::MAX] {
        let key = StageContentKey::ProductionRecipe { recipe };
        assert!(!key.is_source_known());
        assert_eq!(
            StageManifest::from_server_config(&[rule(key, Level86)]),
            Err(StageManifestError::UnknownSourceKey(key))
        );
        assert_eq!(
            StageManifest::default()
                .admit(policy(Level95), key, true)
                .admission,
            UnknownRequirement
        );
        // On 100, the original caller must reject an invalid recipe.
        // The stage policy alone must not replace that original gate.
        assert_eq!(
            StageManifest::default()
                .admit(ProgressionPolicy::default(), key, false)
                .admission,
            OriginalDenied
        );
    }
}

#[test]
fn explicit_production_policy_restricts_each_recipe_without_replacing_original_gate() {
    let first = StageContentKey::ProductionRecipe { recipe: 5101 };
    let second = StageContentKey::ProductionRecipe { recipe: 5102 };
    let unconfigured = StageContentKey::ProductionRecipe { recipe: 5057 };
    let manifest =
        StageManifest::from_server_config(&[rule(first, Level86), rule(second, Level95)]).unwrap();
    for (key, stage, expected) in [
        (first, Level86, Allowed),
        (second, Level86, StageLocked),
        (second, Level90, StageLocked),
        (second, Level95, Allowed),
        (unconfigured, Level95, UnknownRequirement),
        (first, Level100, Allowed),
        (second, Level100, Allowed),
        (unconfigured, Level100, Allowed),
    ] {
        assert_eq!(manifest.admit(policy(stage), key, true).admission, expected);
        assert_eq!(
            manifest.admit(policy(stage), key, false).admission,
            OriginalDenied
        );
    }
    assert_eq!(
        StageManifest::from_server_config(&[rule(first, Level86), rule(first, Level95)]),
        Err(StageManifestError::DuplicateKey(first))
    );
}
