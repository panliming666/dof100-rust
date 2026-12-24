use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    native_skill179::{
        Skill179Direction as Direction, Skill179Error, Skill179Request, Skill179Scene as Scene,
    },
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemorySkill179Error as E, MemoryTutorialStart,
        NativeMemorySkill179Selection, NativeMemoryTutorialSession, SyntheticBirthAccount,
        SyntheticBirthRealm, SyntheticCeraSeed, SyntheticPostTutorialTownObservation,
    },
    native_birth_codec::{NativeBirthCodec, NativeBirthCodecError},
};
use std::{num::NonZeroU64, sync::Barrier, thread};
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::MIN)
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn repo(world: u64) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(),
        world_revision: world,
        next_id: 100,
        configured_max: 50,
        accounts: vec![
            SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 123,
                    revision: 4,
                }),
            },
            SyntheticBirthAccount {
                owner: owner(2),
                roster_revision: 9,
                wallet: Some(SyntheticCeraSeed {
                    amount: 456,
                    revision: 8,
                }),
            },
        ],
    })
    .unwrap()
}
fn birth(
    store: &MemoryNativeBirthRepository,
    who: AccountId,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> CharacterId {
    let a = store.observe_account(realm(), who).unwrap();
    let r = NativeRosterRequest {
        realm: realm(),
        owner: who,
        expected_world_revision: a.world_revision(),
        expected_account_revision: a.roster_revision(),
        name: NativeAsciiRoleName::new(raw).unwrap(),
        job,
        raw_branch: branch,
    };
    let c = store.plan_birth(who, &r, 1766613600).unwrap();
    store
        .commit_birth(who, &c, a.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn settle(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    job: u8,
) -> NativeMemoryTutorialSession<'_> {
    let mut s = store
        .start_tutorial(
            owner(1),
            MemoryTutorialStart {
                realm: realm(),
                character: id,
                expected_role_revision: 0,
                run: NonZeroU64::MIN,
                dungeon: ordinary_tutorial(job).unwrap().dungeon,
            },
        )
        .unwrap();
    let first = s.route().rooms[0];
    s.observe_loaded(s.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = s
        .route()
        .rooms
        .iter()
        .find(|r| r.map == s.route().boss_map)
        .unwrap();
    s.observe_loaded(s.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    s.observe_settlement(s.scope(), boss.map, boss.enemies)
        .unwrap();
    s
}
fn town(id: CharacterId, revision: u64) -> SyntheticPostTutorialTownObservation {
    // Explicit trusted synthetic host observation, not inferred from the plan.
    SyntheticPostTutorialTownObservation {
        realm: realm(),
        owner: owner(1),
        character: id,
        role_revision: revision,
        town: 38,
        area: 0,
        x: 1677,
        y: 222,
        direction: 5,
    }
}
fn request(
    selected: &NativeMemorySkill179Selection<'_>,
    direction: Direction,
    count: u8,
) -> Skill179Request {
    let state = selected.role().live_skill179().unwrap();
    let row = state.skills().iter().find(|r| r.id == 179);
    Skill179Request {
        scope: state.scope(),
        scene: Scene::Town,
        skill: 179,
        direction,
        count,
        expected_rank: row.map_or(0, |r| r.rank),
        expected_slot: row.map(|r| r.slot),
    }
}

#[test]
fn all_77_actual_births_tutorial_level2_return_and_skill_purchase_refund_commit() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut careers = 0;
    let mut skills = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let store = repo(8);
            let id = birth(&store, owner(1), b"Fresh", job as u8, branch);
            let other_id = birth(&store, owner(2), b"Other", 0, 0);
            let birth = store.load_role(realm(), owner(1), id).unwrap();
            let other = store.load_role(realm(), owner(2), other_id).unwrap();
            assert!(birth.live_skill179().is_none());
            assert_eq!(
                birth.current_skills(),
                birth.birth_profile().career().skills()
            );
            assert_eq!(birth.current_skill_paid_sp(), 0);
            let initial = birth.current_skills().to_vec();
            let mut s = settle(&store, id, job as u8);
            let proof = store.commit_tutorial(realm(), owner(1), &s).unwrap();
            assert!(proof.role().live_skill179().is_none());
            let progressed = store
                .commit_tutorial_level2(realm(), owner(1), &s, &proof)
                .unwrap();
            assert_eq!(progressed.role().current_skills(), initial);
            assert_eq!(progressed.role().current_skill_paid_sp(), 0);
            assert!(progressed.role().live_skill179().is_some());
            let start = store.load_role(realm(), owner(1), id).unwrap();
            let a = store.observe_account(realm(), owner(1)).unwrap();
            let other_a = store.observe_account(realm(), owner(2)).unwrap();
            let loc = town(id, 2);
            assert_eq!(
                store.select_skill179_role(owner(1), &s, &proof, loc).err(),
                Some(E::WrongReceipt)
            );
            s.plan_memory_return(&proof).unwrap();
            let floor = start.live_skill179().unwrap().floor();
            let expected_slot = initial
                .iter()
                .find(|r| r.id == 179)
                .map(|r| r.slot)
                .unwrap_or_else(|| {
                    (102..=254)
                        .find(|slot| !initial.iter().any(|r| r.slot == *slot))
                        .unwrap()
                });
            for n in 0..3 {
                let loc = town(id, 2 + n);
                let selected = store
                    .select_skill179_role(owner(1), &s, &proof, loc)
                    .unwrap();
                let r = request(&selected, Direction::Learn, 1);
                let result = store.commit_skill179(owner(1), &selected, loc, r).unwrap();
                assert_eq!(result.change().new_skill.unwrap().rank, floor + n as u8 + 1);
                assert_eq!(result.change().new_skill.unwrap().slot, expected_slot);
                assert_eq!(result.role().current_skill_paid_sp(), (n as u16 + 1) * 10);
                assert_eq!(result.role().revision(), 3 + n);
                assert_eq!(
                    &store.load_role(realm(), owner(1), id).unwrap(),
                    result.role()
                );
                assert_eq!(
                    store.commit_skill179(owner(1), &selected, loc, r),
                    Err(E::Stale)
                );
            }
            let loc = town(id, 5);
            let selected = store
                .select_skill179_role(owner(1), &s, &proof, loc)
                .unwrap();
            let receipt = store
                .commit_skill179(
                    owner(1),
                    &selected,
                    loc,
                    request(&selected, Direction::Refund, 3),
                )
                .unwrap();
            let row = store.load_role(realm(), owner(1), id).unwrap();
            assert_eq!(&row, receipt.role());
            assert_eq!(row.current_skills(), initial);
            assert_eq!(row.current_skill_paid_sp(), 0);
            assert_eq!(row.live_skill179().unwrap().scope().revision, 4);
            assert_eq!(row.live_skill179().unwrap().available_sp(), 30);
            assert_eq!(row.revision(), 6);
            assert_eq!(row.birth_profile(), birth.birth_profile());
            assert_eq!(row.items(), birth.items());
            assert_eq!(row.live_starter(), birth.live_starter());
            assert_eq!(row.native_quests(), birth.native_quests());
            assert_eq!(row.live_progression(), start.live_progression());
            assert!(row.tutorial_finished());
            assert_eq!(store.load_role(realm(), owner(2), other_id).unwrap(), other);
            let after = store.observe_account(realm(), owner(1)).unwrap();
            let after_other = store.observe_account(realm(), owner(2)).unwrap();
            assert_eq!(after.world_revision(), a.world_revision() + 4);
            assert_eq!(after.world_revision(), receipt.world_revision());
            assert_eq!(after.wallet(), a.wallet());
            assert_eq!(after.roster_revision(), a.roster_revision());
            assert_eq!(after.roster(), a.roster());
            assert_eq!(after_other.wallet(), other_a.wallet());
            assert_eq!(after_other.roster_revision(), other_a.roster_revision());
            assert_eq!(after_other.roster(), other_a.roster());
            assert_eq!(
                NativeBirthCodec::new(NonZeroU64::MIN).encode(&row),
                Err(NativeBirthCodecError::NotFreshBirth)
            );
            assert_eq!(birth_current_next(&store), other_id.get() + 1);
            careers += 1;
            skills += initial.len();
        }
    }
    assert_eq!((careers, skills), (77, 970));
}
fn birth_current_next(store: &MemoryNativeBirthRepository) -> u64 {
    birth(store, owner(1), b"Next", 0, 0).get()
}

#[test]
fn same_plan_is_not_town_and_wrong_actual_scope_or_other_repository_never_writes() {
    let store = repo(8);
    let other = repo(8);
    let id = birth(&store, owner(1), b"Same", 0, 0);
    let other_id = birth(&other, owner(1), b"Same", 0, 0);
    let mut s = settle(&store, id, 0);
    let mut foreign = settle(&other, other_id, 0);
    let proof = store.commit_tutorial(realm(), owner(1), &s).unwrap();
    let foreign_proof = other.commit_tutorial(realm(), owner(1), &foreign).unwrap();
    store
        .commit_tutorial_level2(realm(), owner(1), &s, &proof)
        .unwrap();
    other
        .commit_tutorial_level2(realm(), owner(1), &foreign, &foreign_proof)
        .unwrap();
    let loc = town(id, 2);
    assert_eq!(
        store.select_skill179_role(owner(1), &s, &proof, loc).err(),
        Some(E::WrongReceipt)
    );
    s.plan_memory_return(&proof).unwrap();
    foreign.plan_memory_return(&foreign_proof).unwrap();
    let a = store.observe_account(realm(), owner(1)).unwrap();
    assert_eq!(
        store
            .select_skill179_role(owner(1), &s, &foreign_proof, loc)
            .err(),
        Some(E::WrongReceipt)
    );
    assert_eq!(
        store
            .select_skill179_role(
                owner(1),
                &s,
                &proof,
                SyntheticPostTutorialTownObservation { area: 1, ..loc }
            )
            .err(),
        Some(E::WrongTown)
    );
    assert_eq!(
        store
            .select_skill179_role(
                owner(1),
                &s,
                &proof,
                SyntheticPostTutorialTownObservation {
                    role_revision: 1,
                    ..loc
                }
            )
            .err(),
        Some(E::Stale)
    );
    let selected = store
        .select_skill179_role(owner(1), &s, &proof, loc)
        .unwrap();
    let r = request(&selected, Direction::Learn, 1);
    assert_eq!(
        other.commit_skill179(owner(1), &selected, loc, r),
        Err(E::WrongRepository)
    );
    assert_eq!(
        store.commit_skill179(owner(2), &selected, loc, r),
        Err(E::WrongRole)
    );
    assert_eq!(
        store.commit_skill179(
            owner(1),
            &selected,
            SyntheticPostTutorialTownObservation {
                direction: 1,
                ..loc
            },
            r
        ),
        Err(E::WrongTown)
    );
    assert_eq!(
        store.commit_skill179(
            owner(1),
            &selected,
            loc,
            Skill179Request {
                scene: Scene::Other,
                ..r
            }
        ),
        Err(E::WrongTown)
    );
    assert_eq!(
        store.commit_skill179(
            owner(1),
            &selected,
            loc,
            Skill179Request { skill: 174, ..r }
        ),
        Err(E::Domain(Skill179Error::UnknownSkill))
    );
    assert_eq!(
        store.commit_skill179(
            owner(1),
            &selected,
            loc,
            Skill179Request {
                expected_rank: 0,
                ..r
            }
        ),
        Err(E::Domain(Skill179Error::RankChanged))
    );
    assert_eq!(store.observe_account(realm(), owner(1)).unwrap(), a);
    assert_eq!(
        &store.load_role(realm(), owner(1), id).unwrap(),
        selected.role()
    );
}

#[test]
fn role_asset_interleaving_invalidates_old_town_selection_and_new_current_selection_works() {
    let store = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 9, 0);
    let mut s = settle(&store, id, 9);
    let proof = store.commit_tutorial(realm(), owner(1), &s).unwrap();
    store
        .commit_tutorial_level2(realm(), owner(1), &s, &proof)
        .unwrap();
    s.plan_memory_return(&proof).unwrap();
    let loc = town(id, 2);
    let selected = store
        .select_skill179_role(owner(1), &s, &proof, loc)
        .unwrap();
    let before = request(&selected, Direction::Learn, 1);
    let gear = store.select_starter_role(realm(), owner(1), id, 2).unwrap();
    let assets = gear.role().live_starter();
    let item = assets.instances()[0];
    store
        .commit_starter_move(
            realm(),
            owner(1),
            &gear,
            StarterMoveRequest {
                scope: assets.scope(),
                local_id: item.local_id,
                item: item.item,
                source: item.position,
                target: StarterMoveTarget::AutoBag,
            },
        )
        .unwrap();
    assert_eq!(
        store.commit_skill179(owner(1), &selected, loc, before),
        Err(E::Stale)
    );
    let loc = town(id, 3);
    let current = store
        .select_skill179_role(owner(1), &s, &proof, loc)
        .unwrap();
    assert_eq!(current.role().live_skill179().unwrap().scope().revision, 0);
    let result = store
        .commit_skill179(
            owner(1),
            &current,
            loc,
            request(&current, Direction::Learn, 3),
        )
        .unwrap();
    assert_eq!(result.role().revision(), 4);
    assert_eq!(result.role().current_skill_paid_sp(), 30);
    let loc = town(id, 4);
    let current = store
        .select_skill179_role(owner(1), &s, &proof, loc)
        .unwrap();
    let too_many = request(&current, Direction::Learn, 1);
    assert_eq!(
        store.commit_skill179(owner(1), &current, loc, too_many),
        Err(E::Domain(Skill179Error::InsufficientSp))
    );
}

#[test]
fn actual_parallel_same_selection_one_commit_and_world_overflow_no_write() {
    let store = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 0, 0);
    let mut s = settle(&store, id, 0);
    let proof = store.commit_tutorial(realm(), owner(1), &s).unwrap();
    store
        .commit_tutorial_level2(realm(), owner(1), &s, &proof)
        .unwrap();
    s.plan_memory_return(&proof).unwrap();
    let loc = town(id, 2);
    let selected = store
        .select_skill179_role(owner(1), &s, &proof, loc)
        .unwrap();
    let r = request(&selected, Direction::Learn, 1);
    let barrier = Barrier::new(2);
    thread::scope(|scope| {
        let one = scope.spawn(|| {
            barrier.wait();
            store.commit_skill179(owner(1), &selected, loc, r)
        });
        let two = scope.spawn(|| {
            barrier.wait();
            store.commit_skill179(owner(1), &selected, loc, r)
        });
        let results = [one.join().unwrap(), two.join().unwrap()];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| r.as_ref().err() == Some(&E::Stale))
                .count(),
            1
        );
    });
    assert_eq!(
        store
            .load_role(realm(), owner(1), id)
            .unwrap()
            .current_skill_paid_sp(),
        10
    );
    let store = repo(u64::MAX - 3);
    let id = birth(&store, owner(1), b"Fresh", 0, 0);
    let mut s = settle(&store, id, 0);
    let proof = store.commit_tutorial(realm(), owner(1), &s).unwrap();
    store
        .commit_tutorial_level2(realm(), owner(1), &s, &proof)
        .unwrap();
    s.plan_memory_return(&proof).unwrap();
    let loc = town(id, 2);
    let selected = store
        .select_skill179_role(owner(1), &s, &proof, loc)
        .unwrap();
    assert_eq!(
        store.commit_skill179(
            owner(1),
            &selected,
            loc,
            request(&selected, Direction::Learn, 1)
        ),
        Err(E::Overflow)
    );
    assert_eq!(
        &store.load_role(realm(), owner(1), id).unwrap(),
        selected.role()
    );
    assert_eq!(
        store
            .observe_account(realm(), owner(1))
            .unwrap()
            .world_revision(),
        u64::MAX
    );
}
