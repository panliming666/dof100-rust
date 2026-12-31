use ContentStage::{Level86, Level90, Level95, Level100};
use DungeonStageRestriction as D;
use dof100_domain::native_stage_manifest::StageRule;
use dof100_domain::{
    content_stage::ContentStage,
    native_stage_manifest::{StageContentKey, StageManifest},
    stage_launch_policy::{
        DungeonStageRestriction, MissingAccountQualification, StageLaunch, StageLimit,
    },
};

const A: StageContentKey = StageContentKey::Tutorial {
    job: 9,
    dungeon: 10001,
};
const B: StageContentKey = StageContentKey::Story {
    quest: 3581,
    dungeon: 91,
    maze: 0,
};
const C: StageContentKey = StageContentKey::Clear {
    quest: 6400,
    dungeon: 7601,
};
const U: StageContentKey = StageContentKey::Tutorial {
    job: 9,
    dungeon: 10002,
};

// Synthetic launch requirements for policy unit tests, not historical
// classification of these source-known current-version identities.
fn manifest() -> StageManifest {
    StageManifest::from_server_config(&[
        StageRule {
            key: A,
            required_stage: Level86,
        },
        StageRule {
            key: B,
            required_stage: Level90,
        },
        StageRule {
            key: C,
            required_stage: Level95,
        },
    ])
    .unwrap()
}

#[test]
fn caps_are_the_minimum_of_independent_stages() {
    for release_highest in [Level86, Level90, Level95, Level100] {
        let policy = StageLaunch::Staged { release_highest };
        for qualified in [Level86, Level90, Level95, Level100] {
            let effective = policy.effective_limit(Some(qualified));
            assert_eq!(effective, StageLimit::Known(qualified.min(release_highest)));
            assert_eq!(
                effective.character_level_cap(),
                Ok(Some(qualified.min(release_highest).max_level()))
            );
        }
        assert_eq!(
            policy.effective_limit(None),
            StageLimit::UnknownAccountQualification
        );
    }
    assert_eq!(
        StageLaunch::Legacy.effective_limit(None),
        StageLimit::Legacy
    );
    assert_eq!(StageLimit::Legacy.character_level_cap(), Ok(None));
    assert_eq!(
        StageLimit::UnknownAccountQualification.character_level_cap(),
        Err(MissingAccountQualification)
    );
}

#[test]
fn stage_requirement_is_only_a_conjunction_with_existing_eligibility() {
    let configured = manifest();
    let policy = StageLaunch::Staged {
        release_highest: Level90,
    };
    assert_eq!(
        policy.evaluate_existing(Some(Level86), 86, &configured, A, true),
        D::NoAdditionalRestriction
    );
    assert_eq!(
        policy.evaluate_existing(Some(Level86), 86, &configured, B, true),
        D::AccountNotQualified
    );
    assert_eq!(
        policy.evaluate_existing(Some(Level95), 90, &configured, C, true),
        D::ReleaseNotOpen
    );
    assert_eq!(
        policy.evaluate_existing(Some(Level95), 90, &configured, B, true),
        D::NoAdditionalRestriction
    );
    assert_eq!(
        policy.evaluate_existing(Some(Level95), 91, &configured, A, true),
        D::RoleAboveCap
    );
    assert_eq!(
        policy.evaluate_existing(Some(Level95), 0, &configured, A, true),
        D::InvalidRoleLevel
    );
    assert_eq!(
        policy.evaluate_existing(None, 1, &configured, A, true),
        D::UnknownAccountQualification
    );
    for key in [A, B, C, U] {
        assert_eq!(
            policy.evaluate_existing(Some(Level100), 1, &configured, key, false),
            D::ExistingDenied
        );
    }
}

#[test]
fn unknown_or_wrong_identity_is_closed_even_in_explicit_staged_100() {
    let configured = manifest();
    let full = StageLaunch::Staged {
        release_highest: Level100,
    };
    for key in [
        U,
        StageContentKey::Story {
            quest: 3581,
            dungeon: 91,
            maze: 1,
        },
    ] {
        assert_eq!(
            full.evaluate_existing(Some(Level100), 100, &configured, key, true),
            D::UnknownDungeonRequirement
        );
    }
    assert_eq!(
        full.evaluate_existing(Some(Level100), 100, &StageManifest::default(), A, true),
        D::UnknownDungeonRequirement
    );
    assert_eq!(
        full.evaluate_existing(Some(Level100), 100, &configured, C, true),
        D::NoAdditionalRestriction
    );
    let nondungeon = StageContentKey::QuestOffer { quest: 4873 };
    let other_manifest = StageManifest::from_server_config(&[StageRule {
        key: nondungeon,
        required_stage: Level86,
    }])
    .unwrap();
    assert_eq!(
        full.evaluate_existing(Some(Level100), 100, &other_manifest, nondungeon, true),
        D::UnknownDungeonRequirement
    );
}

#[test]
fn legacy_preserves_the_existing_result_without_new_requirements() {
    let configured = manifest();
    for key in [A, B, C, U] {
        assert_eq!(
            StageLaunch::Legacy.evaluate_existing(None, 0, &configured, key, true),
            D::NoAdditionalRestriction
        );
        assert_eq!(
            StageLaunch::Legacy.evaluate_existing(None, 0, &configured, key, false),
            D::ExistingDenied
        );
    }
}

#[test]
fn ordinary_identity_requires_exact_mode_and_explicit_operator_rule() {
    use dof100_domain::{
        native_stage_manifest::StageManifestError,
        native_stage_ordinary_catalog::OrdinaryDungeonIdentity as Ordinary,
    };
    let base = StageContentKey::OrdinaryDungeon(Ordinary::Base { dungeon: 3 });
    let anton = StageContentKey::OrdinaryDungeon(Ordinary::AntonHunt {
        dungeon: 9595,
        maze: 0,
    });
    let luke = StageContentKey::OrdinaryDungeon(Ordinary::LukeHunt {
        dungeon: 5054,
        maze: 0,
    });
    let wrong = [
        StageContentKey::OrdinaryDungeon(Ordinary::Base { dungeon: 9595 }),
        StageContentKey::OrdinaryDungeon(Ordinary::LukeHunt {
            dungeon: 9595,
            maze: 0,
        }),
        StageContentKey::OrdinaryDungeon(Ordinary::AntonHunt {
            dungeon: 9595,
            maze: 1,
        }),
    ];
    // These are mathematical operator-rule fixtures, not historical release
    // assignments. Even exact layout facts carry no implicit stage rule.
    let empty = StageManifest::default();
    let fully_staged = StageLaunch::Staged {
        release_highest: Level100,
    };
    for key in [base, anton, luke] {
        assert!(key.is_source_known());
        assert_eq!(empty.configured_stage(key), None);
        assert_eq!(
            fully_staged.evaluate_existing(Some(Level100), 100, &empty, key, true),
            D::UnknownDungeonRequirement
        );
        assert_eq!(
            fully_staged.evaluate_existing(Some(Level100), 100, &empty, key, false),
            D::ExistingDenied
        );
    }
    let explicit = StageManifest::from_server_config(&[
        StageRule {
            key: base,
            required_stage: Level86,
        },
        StageRule {
            key: anton,
            required_stage: Level86,
        },
        StageRule {
            key: luke,
            required_stage: Level90,
        },
    ])
    .unwrap();
    let launch = StageLaunch::Staged {
        release_highest: Level90,
    };
    for key in [base, anton] {
        assert_eq!(
            launch.evaluate_existing(Some(Level86), 86, &explicit, key, true),
            D::NoAdditionalRestriction
        );
    }
    assert_eq!(
        launch.evaluate_existing(Some(Level86), 86, &explicit, luke, true),
        D::AccountNotQualified
    );
    assert_eq!(
        StageLaunch::Staged {
            release_highest: Level86,
        }
        .evaluate_existing(Some(Level90), 86, &explicit, luke, true),
        D::ReleaseNotOpen
    );
    assert_eq!(
        launch.evaluate_existing(Some(Level90), 90, &explicit, luke, true),
        D::NoAdditionalRestriction
    );
    for key in [base, anton, luke] {
        assert_eq!(
            launch.evaluate_existing(Some(Level90), 90, &explicit, key, false),
            D::ExistingDenied
        );
    }
    for key in wrong {
        assert!(!key.is_source_known());
        assert_eq!(
            StageManifest::from_server_config(&[StageRule {
                key,
                required_stage: Level86,
            }]),
            Err(StageManifestError::UnknownSourceKey(key))
        );
        assert_eq!(
            fully_staged.evaluate_existing(Some(Level100), 100, &explicit, key, true),
            D::UnknownDungeonRequirement
        );
        assert_eq!(
            StageLaunch::Legacy.evaluate_existing(None, 0, &explicit, key, false),
            D::ExistingDenied
        );
    }
}
