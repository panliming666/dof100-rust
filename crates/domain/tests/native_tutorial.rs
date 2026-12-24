use dof100_domain::{
    AccountId, CharacterId,
    native_fresh_role::plan_native_fresh_role,
    native_tutorial::{
        NativeTutorialRun, SyntheticTutorialCompletionStore, TutorialError as E, TutorialReturn,
        TutorialScope, ordinary_tutorial,
    },
};
use std::num::NonZeroU64;

fn start(job: u8, id: u64) -> NativeTutorialRun {
    let profile = plan_native_fresh_role(job, 0, 0).unwrap();
    NativeTutorialRun::start(
        TutorialScope {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            run: NonZeroU64::new(id).unwrap(),
            revision: 0,
        },
        &profile,
        ordinary_tutorial(job).unwrap().dungeon,
    )
    .unwrap()
}

fn load_boss(run: &mut NativeTutorialRun) {
    let first = run.route().rooms[0];
    run.observe_loaded(run.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = *run
        .route()
        .rooms
        .iter()
        .find(|r| r.map == run.route().boss_map)
        .unwrap();
    run.observe_loaded(run.scope(), boss.map, boss.x, boss.y)
        .unwrap();
}

#[test]
fn all_sixteen_ordinary_routes_use_real_map_and_enemy_facts_before_return() {
    let dungeons = [
        7115, 7114, 7110, 7111, 7113, 7116, 7119, 7112, 7117, 10001, 10002, 7118, 7124, 10005,
        7125, 7145,
    ];
    let bosses = [
        53130, 76031, 53121, 76023, 76027, 53134, 310004, 53126, 53138, 61013, 61020, 91210, 57800,
        61034, 57805, 70579,
    ];
    for job in 0..16 {
        let mut run = start(job, u64::from(job) + 1);
        assert_eq!(run.route().dungeon, dungeons[usize::from(job)]);
        assert_eq!(run.route().boss_map, bosses[usize::from(job)]);
        let mut store = SyntheticTutorialCompletionStore::pending(&run).unwrap();
        load_boss(&mut run);
        let map = run.route().boss_map;
        let boss = run.route().rooms.iter().find(|r| r.map == map).unwrap();
        assert_eq!(
            run.observe_settlement(run.scope(), map, &[]),
            Err(E::NotCleared)
        );
        let c = run
            .observe_settlement(run.scope(), map, boss.enemies)
            .unwrap();
        assert_eq!(
            run.observe_settlement(run.scope(), map, boss.enemies),
            Err(E::NotPending)
        );
        let proof = store.commit(c).unwrap();
        assert_eq!(store.commit(c), Err(E::AlreadyCommitted));
        assert_eq!(
            run.plan_synthetic_return(proof).unwrap(),
            TutorialReturn {
                town: 38,
                area: 0,
                x: 1677,
                y: 222,
                direction: 5
            }
        );
        assert_eq!(run.plan_synthetic_return(proof), Err(E::WrongCompletion));
    }
    assert!(ordinary_tutorial(16).is_none());
}

#[test]
fn fixed_actor_and_non_contiguous_map_evidence_cannot_be_inferred() {
    let route = ordinary_tutorial(10).unwrap();
    assert_eq!(
        route.rooms.iter().map(|r| r.map).collect::<Vec<_>>(),
        [61014, 61015, 61016, 61017, 61018, 61021, 61019, 61020]
    );
    let route = ordinary_tutorial(13).unwrap();
    assert_eq!(
        (route.rooms[0].map, route.rooms[0].x, route.rooms[0].y),
        (61030, 0, 1)
    );
    let sword = ordinary_tutorial(0).unwrap();
    assert_eq!(sword.rooms[0].enemies, &[402, 403, 404]);
    assert_eq!(sword.rooms[1].enemies, &[405, 406, 407]);
    assert_eq!(sword.rooms[2].enemies, &[408, 409, 410, 411, 412]);
    let mut run = start(0, 1);
    load_boss(&mut run);
    let scope = run.scope();
    assert_eq!(
        run.observe_settlement(scope, 53130, &[401, 402, 403, 404, 405]),
        Err(E::UnknownActor)
    );
    assert_eq!(
        run.observe_settlement(scope, 53130, &[416, 417, 418, 419]),
        Err(E::NotCleared)
    );
    assert_eq!(
        run.observe_settlement(scope, 53130, &[416, 416, 417, 418, 419, 420]),
        Err(E::DuplicateActor)
    );
    assert_eq!(run.scope(), scope);
    run.observe_settlement(scope, 53130, &[416, 417, 418, 419, 420])
        .unwrap();
}

#[test]
fn ordinary_boss_subset_is_exact_not_any_enemy_or_unknown_actor() {
    let mut run = start(1, 2);
    load_boss(&mut run);
    let scope = run.scope();
    assert_eq!(
        run.observe_settlement(scope, 76031, &[401]),
        Err(E::NotCleared)
    );
    assert_eq!(
        run.observe_settlement(scope, 76031, &[402, 403]),
        Err(E::UnknownActor)
    );
    run.observe_settlement(scope, 76031, &[403]).unwrap();
    let mut run = start(7, 3);
    load_boss(&mut run);
    assert_eq!(
        run.observe_settlement(run.scope(), 53126, &[401]),
        Err(E::NotCleared)
    );
    run.observe_settlement(run.scope(), 53126, &[401, 402])
        .unwrap();
}

#[test]
fn wrong_map_owner_run_revision_and_receipt_cannot_advance() {
    let mut run = start(13, 2);
    let original = run.scope();
    let mut store = SyntheticTutorialCompletionStore::pending(&run).unwrap();
    let mut wrong = original;
    wrong.owner = AccountId::new(90).unwrap();
    assert_eq!(run.observe_loaded(wrong, 61030, 0, 1), Err(E::WrongRun));
    wrong = original;
    wrong.character = CharacterId::new(90).unwrap();
    assert_eq!(run.observe_loaded(wrong, 61030, 0, 1), Err(E::WrongRun));
    wrong = original;
    wrong.run = NonZeroU64::new(99).unwrap();
    assert_eq!(run.observe_loaded(wrong, 61030, 0, 1), Err(E::WrongRun));
    assert_eq!(run.observe_loaded(original, 61030, 0, 0), Err(E::WrongRoom));
    assert_eq!(run.observe_loaded(original, 61034, 3, 0), Err(E::WrongRoom));
    run.observe_loaded(original, 61030, 0, 1).unwrap();
    assert_eq!(run.observe_loaded(original, 61034, 3, 0), Err(E::Stale));
    assert_eq!(
        run.observe_loaded(run.scope(), 61030, 0, 1),
        Err(E::DuplicateRoom)
    );
    assert_eq!(
        run.observe_settlement(run.scope(), 61034, &[401]),
        Err(E::WrongRoom)
    );
    run.observe_loaded(run.scope(), 61034, 3, 0).unwrap();
    let c = run.observe_settlement(run.scope(), 61034, &[401]).unwrap();
    let mut other = start(13, 3);
    let mut other_store = SyntheticTutorialCompletionStore::pending(&other).unwrap();
    load_boss(&mut other);
    let other_c = other
        .observe_settlement(other.scope(), 61034, &[401])
        .unwrap();
    assert_eq!(store.commit(other_c), Err(E::WrongCompletion));
    let proof = other_store.commit(other_c).unwrap();
    assert_eq!(run.plan_synthetic_return(proof), Err(E::WrongCompletion));
    run.plan_synthetic_return(store.commit(c).unwrap()).unwrap();
}

#[test]
fn event_and_other_career_dungeons_never_start_in_normal_profile() {
    let p = plan_native_fresh_role(11, 0, 0).unwrap();
    let scope = start(11, 1).scope();
    for dungeon in [100002457, 100002493, 7115, 0] {
        assert_eq!(
            NativeTutorialRun::start(scope, &p, dungeon),
            Err(E::RouteMismatch)
        );
    }
}
