use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    content_stage::{ContentAdmission, ContentStage, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
    native_tutorial::TutorialError,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemoryTutorialError, MemoryTutorialStart,
        SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    memory_native_stage_tutorial::{MemoryTutorialStageError, MemoryTutorialStageGateway},
};
use std::num::NonZeroU64;

const JOB9: StageContentKey = StageContentKey::Tutorial {
    job: 9,
    dungeon: 10001,
};

fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(1).unwrap())
}

fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}

fn born() -> (MemoryNativeBirthRepository, CharacterId) {
    // The existing repository's real synthetic birth contract, preserving
    // the actual initial level-one profile. No high-level role is fabricated.
    let repository = MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(),
        world_revision: 5,
        next_id: 100,
        configured_max: 50,
        accounts: vec![
            SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 123,
                    revision: 8,
                }),
            },
            SyntheticBirthAccount {
                owner: owner(2),
                roster_revision: 9,
                wallet: Some(SyntheticCeraSeed {
                    amount: 456,
                    revision: 10,
                }),
            },
        ],
    })
    .unwrap();
    let before = repository.observe_account(realm(), owner(1)).unwrap();
    let request = NativeRosterRequest {
        realm: realm(),
        owner: owner(1),
        expected_world_revision: before.world_revision(),
        expected_account_revision: before.roster_revision(),
        name: NativeAsciiRoleName::new(b"StageFresh").unwrap(),
        job: 9,
        raw_branch: 0,
    };
    let candidate = repository
        .plan_birth(owner(1), &request, 1766613600)
        .unwrap();
    let id = repository
        .commit_birth(owner(1), &candidate, before.wallet())
        .unwrap()
        .role()
        .identity()
        .id;
    let role = repository.load_role(realm(), owner(1), id).unwrap();
    assert_eq!(role.birth_profile().career().job(), 9);
    assert_eq!(role.birth_profile().progression().level(), 1);
    assert_eq!(role.birth_profile().progression().total_exp(), 0);
    assert!(!role.tutorial_finished());
    (repository, id)
}

fn start(id: CharacterId, revision: u64, dungeon: u32) -> MemoryTutorialStart {
    MemoryTutorialStart {
        realm: realm(),
        character: id,
        expected_role_revision: revision,
        run: NonZeroU64::new(2).unwrap(),
        dungeon,
    }
}

#[test]
fn all_earlier_stages_without_explicit_rule_refuse_without_a_session_or_write() {
    let (repository, id) = born();
    let role = repository.load_role(realm(), owner(1), id).unwrap();
    let account = repository.observe_account(realm(), owner(1)).unwrap();
    let other = repository.observe_account(realm(), owner(2)).unwrap();
    let manifest = StageManifest::default();
    let request = start(id, role.revision(), 10001);
    // The exact existing role and route are independently admissible.
    assert!(repository.start_tutorial(owner(1), request).is_ok());
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
    ] {
        let gateway =
            MemoryTutorialStageGateway::new(&repository, ProgressionPolicy::new(stage), &manifest);
        assert_eq!(
            gateway.start(owner(1), request).err(),
            Some(MemoryTutorialStageError::StageDenied(
                ContentAdmission::UnknownRequirement
            ))
        );
        assert_eq!(repository.load_role(realm(), owner(1), id).unwrap(), role);
        assert_eq!(
            repository.observe_account(realm(), owner(1)).unwrap(),
            account
        );
        assert_eq!(
            repository.observe_account(realm(), owner(2)).unwrap(),
            other
        );
    }
}

#[test]
fn explicit_current_source_rule_only_admits_at_or_after_configured_stage() {
    let (repository, id) = born();
    let role = repository.load_role(realm(), owner(1), id).unwrap();
    let account = repository.observe_account(realm(), owner(1)).unwrap();
    let other = repository.observe_account(realm(), owner(2)).unwrap();
    // Operator policy for this synthetic test only, not a claim that job9
    // existed in the historical 86/90 content release.
    let manifest = StageManifest::from_server_config(&[StageRule {
        key: JOB9,
        required_stage: ContentStage::Level90,
    }])
    .unwrap();
    let request = start(id, role.revision(), 10001);
    let locked = MemoryTutorialStageGateway::new(
        &repository,
        ProgressionPolicy::new(ContentStage::Level86),
        &manifest,
    );
    assert_eq!(
        locked.start(owner(1), request).err(),
        Some(MemoryTutorialStageError::StageDenied(
            ContentAdmission::StageLocked
        ))
    );
    for stage in [ContentStage::Level90, ContentStage::Level95] {
        let gateway =
            MemoryTutorialStageGateway::new(&repository, ProgressionPolicy::new(stage), &manifest);
        let legacy = repository.start_tutorial(owner(1), request).unwrap();
        let granted = gateway.start(owner(1), request).unwrap();
        assert_eq!(granted.route(), legacy.route());
        assert_eq!(granted.scope(), legacy.scope());
        assert_eq!(granted.route().dungeon, 10001);
        assert_eq!(granted.route().job, 9);
    }
    assert_eq!(repository.load_role(realm(), owner(1), id).unwrap(), role);
    assert_eq!(
        repository.observe_account(realm(), owner(1)).unwrap(),
        account
    );
    assert_eq!(
        repository.observe_account(realm(), owner(2)).unwrap(),
        other
    );
}

#[test]
fn owner_version_and_true_original_route_errors_take_precedence_over_stage() {
    let (repository, id) = born();
    let role = repository.load_role(realm(), owner(1), id).unwrap();
    let account = repository.observe_account(realm(), owner(1)).unwrap();
    let other = repository.observe_account(realm(), owner(2)).unwrap();
    let manifest = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::Tutorial {
            job: 10,
            dungeon: 10002,
        },
        required_stage: ContentStage::Level86,
    }])
    .unwrap();
    let gateway = MemoryTutorialStageGateway::new(
        &repository,
        ProgressionPolicy::new(ContentStage::Level86),
        &manifest,
    );
    let request = start(id, role.revision(), 10001);
    let wrong_route = start(id, role.revision(), 10002);
    let stale = start(id, role.revision() + 1, 10001);
    assert_eq!(
        gateway.start(owner(1), wrong_route).err(),
        Some(MemoryTutorialStageError::Original(
            MemoryTutorialError::Domain(TutorialError::RouteMismatch)
        ))
    );
    assert_eq!(
        gateway.start(owner(1), stale).err(),
        Some(MemoryTutorialStageError::Original(
            MemoryTutorialError::StaleRole
        ))
    );
    let outside_owner = repository.start_tutorial(owner(2), request).err().unwrap();
    assert_eq!(
        gateway.start(owner(2), request).err(),
        Some(MemoryTutorialStageError::Original(outside_owner))
    );
    assert_eq!(
        gateway.start(owner(1), request).err(),
        Some(MemoryTutorialStageError::StageDenied(
            ContentAdmission::UnknownRequirement
        ))
    );
    assert_eq!(repository.load_role(realm(), owner(1), id).unwrap(), role);
    assert_eq!(
        repository.observe_account(realm(), owner(1)).unwrap(),
        account
    );
    assert_eq!(
        repository.observe_account(realm(), owner(2)).unwrap(),
        other
    );
}

#[test]
fn default_100_preserves_actual_original_start_results_and_no_write() {
    let (repository, id) = born();
    let role = repository.load_role(realm(), owner(1), id).unwrap();
    let account = repository.observe_account(realm(), owner(1)).unwrap();
    let other = repository.observe_account(realm(), owner(2)).unwrap();
    let manifest = StageManifest::default();
    let gateway =
        MemoryTutorialStageGateway::new(&repository, ProgressionPolicy::default(), &manifest);
    let good = start(id, role.revision(), 10001);
    let original = repository.start_tutorial(owner(1), good).unwrap();
    let staged = gateway.start(owner(1), good).unwrap();
    assert_eq!(staged.scope(), original.scope());
    assert_eq!(staged.route(), original.route());
    for (caller, request) in [
        (owner(1), start(id, role.revision(), 10002)),
        (owner(1), start(id, role.revision() + 1, 10001)),
        (owner(2), good),
    ] {
        let failure = repository.start_tutorial(caller, request).err().unwrap();
        assert_eq!(
            gateway.start(caller, request).err(),
            Some(MemoryTutorialStageError::Original(failure))
        );
    }
    assert_eq!(repository.load_role(realm(), owner(1), id).unwrap(), role);
    assert_eq!(
        repository.observe_account(realm(), owner(1)).unwrap(),
        account
    );
    assert_eq!(
        repository.observe_account(realm(), owner(2)).unwrap(),
        other
    );
}
