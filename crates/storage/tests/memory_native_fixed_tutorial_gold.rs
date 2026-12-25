use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    native_fixed_tutorial_gold::{
        FixedGoldError, TrustedTutorialActorDeath, TrustedTutorialGoldPublication,
        fixed_tutorial_gold_rule,
    },
    native_skill179::{Skill179Direction, Skill179Request, Skill179Scene},
};
use dof100_storage::{
    memory_native_birth::{
        MemoryFixedGoldError as E, MemoryNativeBirthRepository, MemoryTutorialStart,
        NativeMemoryTutorialSession, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
        SyntheticPostTutorialTownObservation,
    },
    native_birth_codec::{NativeBirthCodec, NativeBirthCodecError},
};
use std::num::NonZeroU64;
fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn run_id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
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
fn birth(store: &MemoryNativeBirthRepository, who: AccountId, name: &[u8], job: u8) -> CharacterId {
    let a = store.observe_account(realm(1), who).unwrap();
    let r = NativeRosterRequest {
        realm: realm(1),
        owner: who,
        expected_world_revision: a.world_revision(),
        expected_account_revision: a.roster_revision(),
        name: NativeAsciiRoleName::new(name).unwrap(),
        job,
        raw_branch: 0,
    };
    let candidate = store.plan_birth(who, &r, 1766613600).unwrap();
    store
        .commit_birth(who, &candidate, a.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn start(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    rev: u64,
    run: u64,
    dungeon: u32,
) -> NativeMemoryTutorialSession<'_> {
    store
        .start_tutorial(
            owner(1),
            MemoryTutorialStart {
                realm: realm(1),
                character: id,
                expected_role_revision: rev,
                run: run_id(run),
                dungeon,
            },
        )
        .unwrap()
}
fn load(session: &mut NativeMemoryTutorialSession<'_>, map: u32, x: u8) {
    session.observe_loaded(session.scope(), map, x, 0).unwrap();
}
fn evid(
    session: &NativeMemoryTutorialSession<'_>,
    key: u16,
) -> (TrustedTutorialActorDeath, TrustedTutorialGoldPublication) {
    let rule = fixed_tutorial_gold_rule(key).unwrap();
    (
        TrustedTutorialActorDeath {
            scope: session.scope(),
            map: rule.map,
            actor: rule.actor,
        },
        TrustedTutorialGoldPublication {
            scope: session.scope(),
            map: rule.map,
            actor: rule.actor,
            key,
            counter: rule.counter,
            gold: rule.gold,
        },
    )
}
fn publish(
    store: &MemoryNativeBirthRepository,
    session: &mut NativeMemoryTutorialSession<'_>,
    key: u16,
) {
    let (d, p) = evid(session, key);
    store
        .observe_fixed_tutorial_gold(realm(1), owner(1), session, d, p)
        .unwrap();
}

#[test]
fn actual_0_18_35_commit_rebinds_own_session_and_preserves_complete_tutorial_level_skill_flow() {
    let store = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 0);
    let other_id = birth(&store, owner(2), b"Other", 1);
    let original = store.load_role(realm(1), owner(1), id).unwrap();
    let other = store.load_role(realm(1), owner(2), other_id).unwrap();
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let other_a = store.observe_account(realm(1), owner(2)).unwrap();
    assert_eq!(original.live_gold(), 0);
    assert!(
        NativeBirthCodec::new(NonZeroU64::MIN)
            .encode(&original)
            .is_ok()
    );
    let mut s = start(&store, id, 0, 5, 7115);
    load(&mut s, 53127, 0);
    load(&mut s, 53129, 2);
    publish(&store, &mut s, 415);
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), original);
    let scope = s.scope();
    let a = store
        .commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415)
        .unwrap();
    assert_eq!((a.pickup().gold_before, a.pickup().gold_after), (0, 18));
    assert_eq!(a.role().live_gold(), 18);
    assert_eq!(a.role().revision(), 1);
    assert_eq!(s.scope(), scope);
    assert_eq!(&store.load_role(realm(1), owner(1), id).unwrap(), a.role());
    assert!(a.role().fixed_tutorial_gold_received(run_id(5), 415));
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::AlreadyReceived)
    );
    load(&mut s, 53130, 3);
    publish(&store, &mut s, 421);
    let scope = s.scope();
    let b = store
        .commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 421)
        .unwrap();
    assert_eq!((b.pickup().gold_before, b.pickup().gold_after), (18, 35));
    assert_eq!(b.role().live_gold(), 35);
    assert_eq!(b.role().revision(), 2);
    assert_eq!(b.world_revision(), before.world_revision() + 2);
    assert_eq!(b.role().live_progression(), original.live_progression());
    assert_eq!(b.role().current_skills(), original.current_skills());
    assert_eq!(b.role().live_starter(), original.live_starter());
    assert_eq!(b.role().native_quests(), original.native_quests());
    assert_eq!(b.role().birth_profile(), original.birth_profile());
    assert_eq!(b.role().items(), original.items());
    assert!(!b.role().tutorial_finished());
    assert_eq!(
        NativeBirthCodec::new(NonZeroU64::MIN).encode(b.role()),
        Err(NativeBirthCodecError::NotFreshBirth)
    );
    s.observe_settlement(s.scope(), 53130, &[416, 417, 418, 419, 420])
        .unwrap();
    let proof = store.commit_tutorial(realm(1), owner(1), &s).unwrap();
    assert_eq!(proof.role().revision(), 3);
    assert_eq!(proof.role().live_gold(), 35);
    let leveled = store
        .commit_tutorial_level2(realm(1), owner(1), &s, &proof)
        .unwrap();
    assert_eq!(leveled.role().revision(), 4);
    assert_eq!(leveled.role().live_gold(), 35);
    s.plan_memory_return(&proof).unwrap();
    let town = SyntheticPostTutorialTownObservation {
        realm: realm(1),
        owner: owner(1),
        character: id,
        role_revision: 4,
        town: 38,
        area: 0,
        x: 1677,
        y: 222,
        direction: 5,
    };
    let selected = store
        .select_skill179_role(owner(1), &s, &proof, town)
        .unwrap();
    let skill = selected.role().live_skill179().unwrap();
    let old = skill.skills().iter().find(|r| r.id == 179).unwrap();
    let learned = store
        .commit_skill179(
            owner(1),
            &selected,
            town,
            Skill179Request {
                scope: skill.scope(),
                skill: 179,
                scene: Skill179Scene::Town,
                direction: Skill179Direction::Learn,
                count: 1,
                expected_rank: old.rank,
                expected_slot: Some(old.slot),
            },
        )
        .unwrap();
    assert_eq!(learned.role().live_gold(), 35);
    assert_eq!(learned.role().revision(), 5);
    assert_eq!(learned.role().current_skill_paid_sp(), 10);
    assert_eq!(
        store.load_role(realm(1), owner(2), other_id).unwrap(),
        other
    );
    let after = store.observe_account(realm(1), owner(1)).unwrap();
    let after_other = store.observe_account(realm(1), owner(2)).unwrap();
    assert_eq!(after.world_revision(), before.world_revision() + 5);
    assert_eq!(after.wallet(), before.wallet());
    assert_eq!(after.roster_revision(), before.roster_revision());
    assert_eq!(after.roster(), before.roster());
    assert_eq!(after_other.wallet(), other_a.wallet());
    assert_eq!(after_other.roster_revision(), other_a.roster_revision());
    assert_eq!(after_other.roster(), other_a.roster());
    assert_eq!(
        birth(&store, owner(1), b"Next", 0).get(),
        other_id.get() + 1
    );
}

#[test]
fn same_run_new_session_cannot_mint_same_key_even_with_fresh_published_evidence() {
    let store = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 0);
    let mut first = start(&store, id, 0, 7, 7115);
    load(&mut first, 53127, 0);
    load(&mut first, 53129, 2);
    publish(&store, &mut first, 415);
    let scope = first.scope();
    store
        .commit_fixed_tutorial_gold(realm(1), owner(1), &mut first, scope, 415)
        .unwrap();
    let mut duplicate = start(&store, id, 1, 7, 7115);
    load(&mut duplicate, 53127, 0);
    load(&mut duplicate, 53129, 2);
    let (d, p) = evid(&duplicate, 415);
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        store.observe_fixed_tutorial_gold(realm(1), owner(1), &mut duplicate, d, p),
        Err(E::AlreadyReceived)
    );
    let scope = duplicate.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut duplicate, scope, 415),
        Err(E::AlreadyReceived)
    );
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), before);
    assert_eq!(
        store.load_role(realm(1), owner(1), id).unwrap().live_gold(),
        18
    );
    let mut different = start(&store, id, 1, 8, 7115);
    load(&mut different, 53127, 0);
    load(&mut different, 53129, 2);
    let scope = different.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut different, scope, 415),
        Err(E::Domain(FixedGoldError::NotPublished))
    );
    assert_eq!(
        store.load_role(realm(1), owner(1), id).unwrap().live_gold(),
        18
    );
}

#[test]
fn wrong_scope_room_actor_unpublished_and_other_tutorial_never_credit() {
    let store = repo(8);
    let other = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 0);
    let other_id = birth(&other, owner(1), b"Fresh", 0);
    let mut s = start(&store, id, 0, 1, 7115);
    let mut foreign = start(&other, other_id, 0, 1, 7115);
    load(&mut s, 53127, 0);
    load(&mut foreign, 53127, 0);
    let scope = s.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::Domain(FixedGoldError::WrongRoom))
    );
    load(&mut s, 53129, 2);
    load(&mut foreign, 53129, 2);
    let scope = foreign.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut foreign, scope, 415),
        Err(E::WrongRepository)
    );
    let scope = s.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(2), &mut s, scope, 415),
        Err(E::WrongRole)
    );
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(2), owner(1), &mut s, scope, 415),
        Err(E::WrongRole)
    );
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::Domain(FixedGoldError::NotPublished))
    );
    let (d, p) = evid(&s, 415);
    assert_eq!(
        store.observe_fixed_tutorial_gold(
            realm(1),
            owner(1),
            &mut s,
            TrustedTutorialActorDeath { actor: 416, ..d },
            p
        ),
        Err(E::Domain(FixedGoldError::WrongActor))
    );
    assert_eq!(
        store.observe_fixed_tutorial_gold(
            realm(1),
            owner(1),
            &mut s,
            d,
            TrustedTutorialGoldPublication { gold: 19, ..p }
        ),
        Err(E::Domain(FixedGoldError::WrongPublication))
    );
    let row = store.load_role(realm(1), owner(1), id).unwrap();
    assert_eq!(row.live_gold(), 0);
    let other_tutorial = birth(&store, owner(1), b"Another", 1);
    let mut non = start(&store, other_tutorial, 0, 2, 7114);
    let scope = non.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut non, scope, 415),
        Err(E::UnsupportedTutorial)
    );
}

#[test]
fn stale_world_and_overflow_leave_actual_role_and_pending_candidate_unconsumed() {
    let store = repo(8);
    let id = birth(&store, owner(1), b"Fresh", 0);
    let mut s = start(&store, id, 0, 1, 7115);
    load(&mut s, 53127, 0);
    load(&mut s, 53129, 2);
    publish(&store, &mut s, 415);
    let row = store.load_role(realm(1), owner(1), id).unwrap();
    birth(&store, owner(2), b"Other", 0);
    let account = store.observe_account(realm(1), owner(1)).unwrap();
    let scope = s.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::StaleRole)
    );
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::StaleRole)
    );
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), row);
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), account);
    let store = repo(u64::MAX - 1);
    let id = birth(&store, owner(1), b"Fresh", 0);
    let mut s = start(&store, id, 0, 1, 7115);
    load(&mut s, 53127, 0);
    load(&mut s, 53129, 2);
    publish(&store, &mut s, 415);
    let row = store.load_role(realm(1), owner(1), id).unwrap();
    let scope = s.scope();
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::Overflow)
    );
    assert_eq!(
        store.commit_fixed_tutorial_gold(realm(1), owner(1), &mut s, scope, 415),
        Err(E::Overflow)
    );
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), row);
    assert!(!row.fixed_tutorial_gold_received(run_id(1), 415));
    assert_eq!(
        store
            .observe_account(realm(1), owner(1))
            .unwrap()
            .world_revision(),
        u64::MAX
    );
}
