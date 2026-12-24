use dof100_domain::{
    AccountId, Character, CharacterId,
    native_story_range::{
        RangeError, RangeProposal, RangeQuestState, RangeRequest, StoryPosition, destination,
        plan_range, rectangles,
    },
};
use dof100_server::{ErrorCode, StoryRangeService, TrustedStoryRangeState};
use dof100_storage::{CharacterRepository, CharacterVersion, MemoryCharacterRepository};

fn body(quest: u16) -> [u8; 6] {
    let [lo, hi] = quest.to_le_bytes();
    [33, 0, lo, hi, 0, 0]
}

fn state() -> RangeQuestState<'static> {
    RangeQuestState {
        quest: 12177,
        level: 100,
        in_town: true,
        position: StoryPosition {
            town: 78,
            area: 0,
            x: 1073,
            y: 263,
        },
        session_accepted: &[12177],
        saved_accepted: &[12177],
        completed: &[],
        ready: false,
        character_eligible: true,
        parent_order_valid: true,
    }
}

#[test]
fn exact_native_rectangles_and_all_edges() {
    let expected = [
        (12112, 9, 0, 0, 0, 1300, 500),
        (12121, 6, 3, 0, 0, 1000, 500),
        (12142, 80, 0, 0, 0, 1300, 500),
        (12151, 38, 2, 11, 152, 1000, 200),
        (12177, 78, 0, 1073, 263, 100, 100),
        (12217, 77, 0, 0, 0, 2000, 2000),
        (12350, 39, 1, 192, 194, 520, 155),
        (12354, 92, 0, 11, 176, 2000, 230),
        (12363, 39, 0, 725, 155, 1000, 300),
        (12364, 92, 0, 7, 137, 2000, 400),
        (12383, 92, 0, 11, 176, 2000, 230),
        (12385, 80, 0, 1000, 180, 400, 200),
        (12388, 80, 3, 160, 110, 400, 230),
        (12392, 80, 0, 11, 176, 2000, 230),
        (12395, 80, 0, 11, 176, 2000, 230),
        (12399, 80, 0, 11, 176, 2000, 230),
    ];
    assert_eq!(rectangles().len(), expected.len());
    for (quest, town, area, x, y, w, h) in expected {
        let r = destination(quest).unwrap();
        assert_eq!(
            (r.town, r.area, r.x, r.y, r.width, r.height),
            (town, area, x, y, w, h)
        );
        let p = StoryPosition { town, area, x, y };
        assert!(r.contains(p));
        assert!(r.contains(StoryPosition {
            x: x + w - 1,
            y: y + h - 1,
            ..p
        }));
        for wrong in [
            StoryPosition { x: x - 1, ..p },
            StoryPosition { y: y - 1, ..p },
            StoryPosition { x: x + w, ..p },
            StoryPosition { y: y + h, ..p },
            StoryPosition {
                town: town + 1,
                ..p
            },
            StoryPosition {
                area: area + 1,
                ..p
            },
        ] {
            assert!(!r.contains(wrong));
        }
        let accepted = [quest];
        assert_eq!(
            plan_range(
                RangeQuestState {
                    quest,
                    position: p,
                    session_accepted: &accepted,
                    saved_accepted: &accepted,
                    ..state()
                },
                RangeRequest { quest }
            ),
            Ok(RangeProposal::RecordReady { quest })
        );
    }
    for unsupported in [0, 7978, 3759, 3868, 12398] {
        assert_eq!(destination(unsupported), None);
    }
}

#[test]
fn exact_c33_is_not_faction_question_or_movement_payload() {
    let valid = body(12177);
    assert_eq!(
        RangeRequest::decode(&valid),
        Ok(RangeRequest { quest: 12177 })
    );
    for index in [0, 1, 4, 5] {
        let mut invalid = valid;
        invalid[index] ^= 1;
        assert_eq!(RangeRequest::decode(&invalid), Err(RangeError::InvalidBody));
    }
    for n in 0..6 {
        assert_eq!(
            RangeRequest::decode(&valid[..n]),
            Err(RangeError::InvalidBody)
        );
    }
    assert_eq!(
        RangeRequest::decode(&[33, 0, 1, 2, 0, 0, 0]),
        Err(RangeError::InvalidBody)
    );
}

#[test]
fn original_eligibility_and_quest_binding_are_required_even_if_inside() {
    let s = state();
    let request = RangeRequest { quest: 12177 };
    for invalid in [
        RangeQuestState {
            in_town: false,
            ..s
        },
        RangeQuestState {
            character_eligible: false,
            ..s
        },
        RangeQuestState {
            parent_order_valid: false,
            ..s
        },
        RangeQuestState {
            session_accepted: &[],
            ..s
        },
        RangeQuestState {
            saved_accepted: &[],
            ..s
        },
        RangeQuestState {
            completed: &[12177],
            ..s
        },
        RangeQuestState { quest: 12112, ..s },
    ] {
        assert_eq!(plan_range(invalid, request), Err(RangeError::Ineligible));
    }
    assert_eq!(
        plan_range(s, RangeRequest { quest: 3868 }),
        Err(RangeError::UnsupportedQuest)
    );
}

#[test]
fn ready_is_idempotent_only_at_actual_destination() {
    let s = RangeQuestState {
        ready: true,
        ..state()
    };
    let request = RangeRequest { quest: 12177 };
    assert_eq!(plan_range(s, request), Ok(RangeProposal::AlreadyReady));
    let outside = RangeQuestState {
        position: StoryPosition {
            x: 1173,
            ..s.position
        },
        ..s
    };
    assert_eq!(plan_range(outside, request), Err(RangeError::WrongLocation));
}

#[test]
fn repository_service_binds_owner_revision_level_and_never_mutates() {
    let owner = AccountId::new(1).unwrap();
    let id = CharacterId::new(2).unwrap();
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(Character::restore(id, owner, "合成地点".into(), 100, 200).unwrap())
        .unwrap();
    let version = CharacterVersion {
        owner,
        id,
        revision: row.revision,
    };
    let trusted = TrustedStoryRangeState {
        version,
        original: state(),
    };
    let svc = StoryRangeService::new(&store);
    let report = svc
        .plan_trusted(owner, version, trusted, &body(12177))
        .unwrap();
    assert_eq!(report.version, version);
    assert_eq!(report.proposal, RangeProposal::RecordReady { quest: 12177 });
    assert_eq!(store.load(owner, id).unwrap(), row);
    assert_eq!(
        svc.plan_trusted(AccountId::new(9).unwrap(), version, trusted, &body(12177)),
        Err(ErrorCode::CharacterUnavailable)
    );
    let wrong = TrustedStoryRangeState {
        version: CharacterVersion {
            id: CharacterId::new(9).unwrap(),
            ..version
        },
        ..trusted
    };
    assert_eq!(
        svc.plan_trusted(owner, version, wrong, &body(12177)),
        Err(ErrorCode::CharacterUnavailable)
    );
    let wrong_level = TrustedStoryRangeState {
        original: RangeQuestState {
            level: 99,
            ..state()
        },
        ..trusted
    };
    assert_eq!(
        svc.plan_trusted(owner, version, wrong_level, &body(12177)),
        Err(ErrorCode::Conflict)
    );
    let updated = store.save(row.revision, row.state.clone()).unwrap();
    assert_eq!(
        svc.plan_trusted(owner, version, trusted, &body(12177)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner, id).unwrap(), updated);
}
