use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    native_level_progression::OriginalLevelXp,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemoryTutorialLevelError as E, MemoryTutorialStart,
        NativeMemoryTutorialSession, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_birth_codec::{NativeBirthCodec, NativeBirthCodecError},
};
use std::{num::NonZeroU64, sync::Barrier, thread};

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn repo(world: u64) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(1),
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
    name: &[u8],
    job: u8,
    branch: u8,
) -> CharacterId {
    let current = store.observe_account(realm(1), who).unwrap();
    let request = NativeRosterRequest {
        realm: realm(1),
        owner: who,
        expected_world_revision: current.world_revision(),
        expected_account_revision: current.roster_revision(),
        name: NativeAsciiRoleName::new(name).unwrap(),
        job,
        raw_branch: branch,
    };
    let candidate = store.plan_birth(who, &request, 1766613600).unwrap();
    store
        .commit_birth(who, &candidate, current.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn start(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    job: u8,
    run: u64,
) -> NativeMemoryTutorialSession<'_> {
    store
        .start_tutorial(
            owner(1),
            MemoryTutorialStart {
                realm: realm(1),
                character: id,
                expected_role_revision: 0,
                run: NonZeroU64::new(run).unwrap(),
                dungeon: ordinary_tutorial(job).unwrap().dungeon,
            },
        )
        .unwrap()
}
fn settle(session: &mut NativeMemoryTutorialSession<'_>) {
    let first = session.route().rooms[0];
    session
        .observe_loaded(session.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = session
        .route()
        .rooms
        .iter()
        .find(|r| r.map == session.route().boss_map)
        .unwrap();
    session
        .observe_loaded(session.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    session
        .observe_settlement(session.scope(), boss.map, boss.enemies)
        .unwrap();
}

#[test]
fn all_77_actual_birth_careers_commit_only_fixed_tutorial_level2_and_keep_initial_skills() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut tested = 0;
    let mut skills = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let store = repo(8);
            let id = birth(&store, owner(1), b"Fresh", job as u8, branch);
            let other_id = birth(&store, owner(2), b"Other", 0, 0);
            let original = store.load_role(realm(1), owner(1), id).unwrap();
            let other = store.load_role(realm(1), owner(2), other_id).unwrap();
            let account = store.observe_account(realm(1), owner(1)).unwrap();
            let other_account = store.observe_account(realm(1), owner(2)).unwrap();
            assert_eq!(original.live_progression(), OriginalLevelXp::level_one());
            let codec = NativeBirthCodec::new(NonZeroU64::MIN);
            assert!(codec.encode(&original).is_ok());
            let mut session = start(&store, id, job as u8, 1);
            settle(&mut session);
            let proof = store.commit_tutorial(realm(1), owner(1), &session).unwrap();
            assert_eq!(
                proof.role().live_progression(),
                OriginalLevelXp::level_one()
            );
            let result = store
                .commit_tutorial_level2(realm(1), owner(1), &session, &proof)
                .unwrap();
            let row = store.load_role(realm(1), owner(1), id).unwrap();
            assert_eq!(&row, result.role());
            assert_eq!(
                (
                    row.live_progression().level(),
                    row.live_progression().total_exp()
                ),
                (2, 1000)
            );
            assert_eq!(
                (
                    result.progression().applied_character_exp,
                    result.progression().natural_points_increase.sp,
                    result.progression().natural_points_increase.tp
                ),
                (1000, 30, 0)
            );
            assert_eq!(row.live_progression().natural_points().sp, 30);
            assert_eq!(row.revision(), 2);
            assert_eq!(row.birth_profile(), original.birth_profile());
            assert_eq!(row.birth_profile().career().level(), 1);
            assert_eq!(row.birth_profile().sp_spent(), 0);
            assert_eq!(row.items(), original.items());
            assert_eq!(row.live_starter(), original.live_starter());
            assert_eq!(row.native_quests(), original.native_quests());
            assert_eq!(row.identity(), original.identity());
            assert!(row.tutorial_finished());
            assert_eq!(
                codec.encode(&row),
                Err(NativeBirthCodecError::NotFreshBirth)
            );
            assert_eq!(
                store.load_role(realm(1), owner(2), other_id).unwrap(),
                other
            );
            let after = store.observe_account(realm(1), owner(1)).unwrap();
            let after_other = store.observe_account(realm(1), owner(2)).unwrap();
            assert_eq!(after.world_revision(), account.world_revision() + 2);
            assert_eq!(after.world_revision(), result.world_revision());
            assert_eq!(after.wallet(), account.wallet());
            assert_eq!(after.roster(), account.roster());
            assert_eq!(after.roster_revision(), account.roster_revision());
            assert_eq!(after_other.wallet(), other_account.wallet());
            assert_eq!(after_other.roster(), other_account.roster());
            assert_eq!(
                after_other.roster_revision(),
                other_account.roster_revision()
            );
            assert_eq!(
                store.commit_tutorial_level2(realm(1), owner(1), &session, &proof),
                Err(E::StaleRole)
            );
            let ret = session.plan_memory_return(&proof).unwrap();
            assert_eq!(
                (ret.town, ret.area, ret.x, ret.y, ret.direction),
                (38, 0, 1677, 222, 5)
            );
            assert_eq!(
                store.commit_tutorial_level2(realm(1), owner(1), &session, &proof),
                Err(E::WrongReceipt)
            );
            assert_eq!(
                birth(&store, owner(1), b"Next", 0, 0).get(),
                other_id.get() + 1
            );
            tested += 1;
            skills += row.birth_profile().career().skills().len();
        }
    }
    assert_eq!((tested, skills), (77, 970));
}

#[test]
fn wrong_repository_same_run_duplicate_wrong_owner_and_early_return_are_denied() {
    let store = repo(8);
    let other = repo(8);
    let id = birth(&store, owner(1), b"Same", 0, 0);
    let other_id = birth(&other, owner(1), b"Same", 0, 0);
    let mut a = start(&store, id, 0, 1);
    let mut duplicate = start(&store, id, 0, 1);
    let mut foreign = start(&other, other_id, 0, 1);
    settle(&mut a);
    settle(&mut duplicate);
    settle(&mut foreign);
    let proof = store.commit_tutorial(realm(1), owner(1), &a).unwrap();
    let wrong = other.commit_tutorial(realm(1), owner(1), &foreign).unwrap();
    let before = store.load_role(realm(1), owner(1), id).unwrap();
    let account = store.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        store.commit_tutorial_level2(realm(1), owner(1), &a, &wrong),
        Err(E::WrongReceipt)
    );
    assert_eq!(
        store.commit_tutorial_level2(realm(1), owner(1), &duplicate, &proof),
        Err(E::WrongReceipt)
    );
    assert_eq!(
        store.commit_tutorial_level2(realm(1), owner(2), &a, &proof),
        Err(E::WrongRole)
    );
    assert_eq!(
        store.commit_tutorial_level2(realm(2), owner(1), &a, &proof),
        Err(E::WrongRole)
    );
    a.plan_memory_return(&proof).unwrap();
    assert_eq!(
        store.commit_tutorial_level2(realm(1), owner(1), &a, &proof),
        Err(E::WrongReceipt)
    );
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), before);
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), account);
}

#[test]
fn intervening_role_or_world_change_and_world_revision_overflow_do_not_write() {
    for same_role in [true, false] {
        let store = repo(8);
        let id = birth(&store, owner(1), b"Fresh", 0, 0);
        let mut session = start(&store, id, 0, 1);
        settle(&mut session);
        let proof = store.commit_tutorial(realm(1), owner(1), &session).unwrap();
        if same_role {
            let selection = store
                .select_starter_role(realm(1), owner(1), id, 1)
                .unwrap();
            let asset = selection.role().live_starter();
            let item = asset.instances()[0];
            store
                .commit_starter_move(
                    realm(1),
                    owner(1),
                    &selection,
                    StarterMoveRequest {
                        scope: asset.scope(),
                        local_id: item.local_id,
                        item: item.item,
                        source: item.position,
                        target: StarterMoveTarget::AutoBag,
                    },
                )
                .unwrap();
        } else {
            birth(&store, owner(2), b"Other", 0, 0);
        }
        let row = store.load_role(realm(1), owner(1), id).unwrap();
        let account = store.observe_account(realm(1), owner(1)).unwrap();
        assert_eq!(
            store.commit_tutorial_level2(realm(1), owner(1), &session, &proof),
            Err(E::StaleRole)
        );
        assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), row);
        assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), account);
    }
    let store = repo(u64::MAX - 2);
    let id = birth(&store, owner(1), b"Fresh", 0, 0);
    let mut session = start(&store, id, 0, 1);
    settle(&mut session);
    let proof = store.commit_tutorial(realm(1), owner(1), &session).unwrap();
    let row = store.load_role(realm(1), owner(1), id).unwrap();
    assert_eq!(
        store.commit_tutorial_level2(realm(1), owner(1), &session, &proof),
        Err(E::Overflow)
    );
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), row);
    assert_eq!(
        store
            .observe_account(realm(1), owner(1))
            .unwrap()
            .world_revision(),
        u64::MAX
    );
}

#[test]
fn actual_same_receipt_parallel_commit_only_once() {
    let store = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 0, 0);
    let mut session = start(&store, id, 0, 1);
    settle(&mut session);
    let proof = store.commit_tutorial(realm(1), owner(1), &session).unwrap();
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        let a = s.spawn(|| {
            barrier.wait();
            store.commit_tutorial_level2(realm(1), owner(1), &session, &proof)
        });
        let b = s.spawn(|| {
            barrier.wait();
            store.commit_tutorial_level2(realm(1), owner(1), &session, &proof)
        });
        let results = [a.join().unwrap(), b.join().unwrap()];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| r.as_ref().err() == Some(&E::StaleRole))
                .count(),
            1
        );
    });
    assert_eq!(
        store
            .load_role(realm(1), owner(1), id)
            .unwrap()
            .live_progression()
            .total_exp(),
        1000
    );
}
