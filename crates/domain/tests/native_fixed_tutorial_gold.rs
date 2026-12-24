use dof100_domain::{
    AccountId, CharacterId,
    native_fixed_tutorial_gold::{
        FixedGoldError as E, NativeFixedTutorialGold, TrustedTutorialActorDeath,
        TrustedTutorialGoldPublication, fixed_tutorial_gold_rule,
    },
    native_fresh_role::plan_native_fresh_role,
    native_tutorial::{NativeTutorialRun, SyntheticTutorialCompletionStore, TutorialScope},
};
use std::num::NonZeroU64;

fn start(job: u8, dungeon: u32, id: u64) -> NativeTutorialRun {
    let p = plan_native_fresh_role(job, 0, 0).unwrap();
    NativeTutorialRun::start(
        TutorialScope {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            run: NonZeroU64::new(id).unwrap(),
            revision: 0,
        },
        &p,
        dungeon,
    )
    .unwrap()
}
fn load(run: &mut NativeTutorialRun, map: u32, x: u8) {
    run.observe_loaded(run.scope(), map, x, 0).unwrap();
}
fn evidence(
    run: &NativeTutorialRun,
    key: u16,
) -> (TrustedTutorialActorDeath, TrustedTutorialGoldPublication) {
    let rule = fixed_tutorial_gold_rule(key).unwrap();
    let death = TrustedTutorialActorDeath {
        scope: run.scope(),
        map: rule.map,
        actor: rule.actor,
    };
    let publication = TrustedTutorialGoldPublication {
        scope: run.scope(),
        map: rule.map,
        actor: rule.actor,
        key,
        counter: rule.counter,
        gold: rule.gold,
    };
    (death, publication)
}

#[test]
fn exact_two_native_drops_produce_once_only_with_actual_scoped_publication() {
    let a = fixed_tutorial_gold_rule(415).unwrap();
    let b = fixed_tutorial_gold_rule(421).unwrap();
    assert_eq!(
        (a.map, a.actor, a.key, a.counter, a.gold),
        (53129, 412, 415, 1, 18)
    );
    assert_eq!(
        (b.map, b.actor, b.key, b.counter, b.gold),
        (53130, 416, 421, 2, 17)
    );
    assert!(fixed_tutorial_gold_rule(416).is_none());
    let mut run = start(0, 7115, 1);
    let mut state = NativeFixedTutorialGold::for_run(&run).unwrap();
    load(&mut run, 53127, 0);
    assert_eq!(
        NativeFixedTutorialGold::for_run(&run),
        Err(E::AlreadyLoaded)
    );
    load(&mut run, 53129, 2);
    assert_eq!(
        state.plan_pickup(&run, run.scope(), 415, 0),
        Err(E::NotPublished)
    );
    let (d, p) = evidence(&run, 415);
    let proof = state.observe_published(&run, d, p).unwrap();
    assert_eq!(proof.rule(), a);
    assert_eq!(proof.scope(), run.scope());
    assert_eq!(
        state.observe_published(&run, d, p),
        Err(E::AlreadyPublished)
    );
    let first = state.plan_pickup(&run, run.scope(), 415, 0).unwrap();
    assert_eq!((first.gold_before, first.gold_after), (0, 18));
    assert_eq!(
        state.plan_pickup(&run, run.scope(), 415, 18),
        Err(E::AlreadyPlanned)
    );
    load(&mut run, 53130, 3);
    let (d, p) = evidence(&run, 421);
    let proof = state.observe_published(&run, d, p).unwrap();
    assert_eq!(proof.rule(), b);
    let second = state.plan_pickup(&run, run.scope(), 421, 18).unwrap();
    assert_eq!((second.gold_before, second.gold_after), (18, 35));
    assert_eq!(
        state.plan_pickup(&run, run.scope(), 421, 35),
        Err(E::AlreadyPlanned)
    );
}

#[test]
fn wrong_actor_publication_amount_room_and_run_do_not_publish_or_mint() {
    let mut run = start(0, 7115, 1);
    let mut state = NativeFixedTutorialGold::for_run(&run).unwrap();
    load(&mut run, 53127, 0);
    let (d, p) = evidence(&run, 415);
    assert_eq!(state.observe_published(&run, d, p), Err(E::WrongRoom));
    load(&mut run, 53129, 2);
    let (d, p) = evidence(&run, 415);
    assert_eq!(
        state.observe_published(&run, TrustedTutorialActorDeath { actor: 416, ..d }, p),
        Err(E::WrongActor)
    );
    assert_eq!(
        state.observe_published(&run, d, TrustedTutorialGoldPublication { actor: 416, ..p }),
        Err(E::WrongActor)
    );
    assert_eq!(
        state.observe_published(&run, d, TrustedTutorialGoldPublication { key: 421, ..p }),
        Err(E::WrongRoom)
    );
    assert_eq!(
        state.observe_published(&run, d, TrustedTutorialGoldPublication { gold: 19, ..p }),
        Err(E::WrongPublication)
    );
    assert_eq!(
        state.observe_published(&run, d, TrustedTutorialGoldPublication { counter: 2, ..p }),
        Err(E::WrongPublication)
    );
    assert_eq!(
        state.observe_published(&run, d, TrustedTutorialGoldPublication { key: 999, ..p }),
        Err(E::UnknownKey)
    );
    let mut wrong = d;
    wrong.scope.owner = AccountId::new(3).unwrap();
    assert_eq!(state.observe_published(&run, wrong, p), Err(E::WrongRun));
    wrong = d;
    wrong.scope.character = CharacterId::new(4).unwrap();
    assert_eq!(state.observe_published(&run, wrong, p), Err(E::WrongRun));
    let mut wrong = p;
    wrong.scope.run = NonZeroU64::new(2).unwrap();
    assert_eq!(state.observe_published(&run, d, wrong), Err(E::WrongRun));
    wrong = p;
    wrong.scope.revision -= 1;
    assert_eq!(state.observe_published(&run, d, wrong), Err(E::Stale));
    assert_eq!(
        state.plan_pickup(&run, run.scope(), 415, 0),
        Err(E::NotPublished)
    );
    assert_eq!(
        state.plan_pickup(&run, run.scope(), 999, 0),
        Err(E::UnknownKey)
    );
    state.observe_published(&run, d, p).unwrap();
    let mut foreign = start(0, 7115, 2);
    load(&mut foreign, 53127, 0);
    load(&mut foreign, 53129, 2);
    assert_eq!(
        state.plan_pickup(&foreign, foreign.scope(), 415, 0),
        Err(E::WrongRun)
    );
    assert_eq!(
        state
            .plan_pickup(&run, run.scope(), 415, 0)
            .unwrap()
            .gold_after,
        18
    );
    let other = start(1, 7114, 3);
    assert_eq!(
        NativeFixedTutorialGold::for_run(&other),
        Err(E::UnsupportedTutorial)
    );
}

#[test]
fn gold_limit_failure_does_not_consume_plan_and_revisit_requires_current_proof() {
    let mut run = start(0, 7115, 1);
    let mut state = NativeFixedTutorialGold::for_run(&run).unwrap();
    load(&mut run, 53127, 0);
    load(&mut run, 53129, 2);
    let (d, p) = evidence(&run, 415);
    state.observe_published(&run, d, p).unwrap();
    for bad in [
        i32::MAX as u64 - 17,
        i32::MAX as u64,
        u32::MAX as u64,
        u64::MAX,
    ] {
        assert_eq!(
            state.plan_pickup(&run, run.scope(), 415, bad),
            Err(E::GoldOutOfBounds)
        );
    }
    let max = i32::MAX as u64 - 18;
    assert_eq!(
        state
            .plan_pickup(&run, run.scope(), 415, max)
            .unwrap()
            .gold_after,
        i32::MAX as u32
    );
    load(&mut run, 53130, 3);
    let (d, p) = evidence(&run, 421);
    state.observe_published(&run, d, p).unwrap();
    let old = run.scope();
    load(&mut run, 53129, 2);
    assert_eq!(
        state.plan_pickup(&run, run.scope(), 421, 0),
        Err(E::WrongRoom)
    );
    load(&mut run, 53130, 3);
    assert_eq!(state.plan_pickup(&run, old, 421, 0), Err(E::Stale));
    assert_eq!(state.plan_pickup(&run, run.scope(), 421, 0), Err(E::Stale));
}

#[test]
fn returned_run_cannot_create_another_gold_pickup_plan() {
    let mut run = start(0, 7115, 1);
    let mut gold = NativeFixedTutorialGold::for_run(&run).unwrap();
    let mut store = SyntheticTutorialCompletionStore::pending(&run).unwrap();
    load(&mut run, 53127, 0);
    load(&mut run, 53130, 3);
    let candidate = run
        .observe_settlement(run.scope(), 53130, &[416, 417, 418, 419, 420])
        .unwrap();
    let (d, p) = evidence(&run, 421);
    gold.observe_published(&run, d, p).unwrap();
    run.plan_synthetic_return(store.commit(candidate).unwrap())
        .unwrap();
    assert_eq!(
        gold.plan_pickup(&run, run.scope(), 421, 0),
        Err(E::WrongRoom)
    );
}
