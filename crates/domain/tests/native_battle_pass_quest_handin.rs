use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    battle_pass::{BattlePass, BattlePassContext, MissionCategory, native_quest_handin::*},
    native_shared_materials::{SharedMaterialActorScope, SharedMaterialScope},
};
use std::num::NonZeroU64;

const START: i64 = 21000;

fn actor() -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: SharedMaterialScope {
            realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
            owner: AccountId::new(2).unwrap(),
            revision: 3,
        },
        role: CharacterId::new(4).unwrap(),
        role_revision: 5,
        selection_generation: NonZeroU64::new(6).unwrap(),
    }
}
fn context(day: i64, open: bool) -> BattlePassContext {
    BattlePassContext {
        owner: actor().account.owner,
        unix_seconds: day * 86400,
        activity_open: open,
    }
}
fn witness(kind: QuestTransactionKind) -> QuestTransactionWitness {
    QuestTransactionWitness {
        actor: actor(),
        kind,
        original_candidate_verified: true,
    }
}
fn pass_at(day: i64) -> BattlePass {
    let mut p = BattlePass::new(actor().account.owner);
    p.refresh(context(day, true)).unwrap();
    p
}
fn existing(revision: i64, pass: &BattlePass) -> PassSnapshot<'_> {
    PassSnapshot::Existing { revision, pass }
}

#[test]
fn child_event_and_closed_activity_never_refresh_pass() {
    assert_eq!(QuestTransactionKind::Event3763Child.fact_count(), 0);
    assert_eq!(QuestTransactionKind::Explicit3622HandIn.fact_count(), 1);
    assert_eq!(
        QuestTransactionKind::Explicit3729ParentHandIn.fact_count(),
        1
    );
    assert_eq!(
        plan(
            actor(),
            witness(QuestTransactionKind::Event3763Child),
            context(START + 2, true),
            None,
            PassSnapshot::Unobserved
        ),
        Ok(QuestPassPlan::NoChange(NoPassChange::EventChild))
    );
    assert_eq!(
        plan(
            actor(),
            witness(QuestTransactionKind::Explicit3622HandIn),
            context(START + 2, false),
            None,
            PassSnapshot::Unobserved
        ),
        Ok(QuestPassPlan::NoChange(NoPassChange::ActivityClosed))
    );
    let old = pass_at(START);
    let original = old.clone();
    assert_eq!(
        plan(
            actor(),
            witness(QuestTransactionKind::Event3763Child),
            context(START + 2, true),
            Some(7),
            existing(7, &old)
        ),
        Ok(QuestPassPlan::NoChange(NoPassChange::EventChild))
    );
    assert_eq!(old, original);
}

#[test]
fn explicit_handin_marks_only_current_daily_fact_no_mission_xp_grant() {
    let prior = pass_at(START + 2);
    let initial = prior.clone();
    let mission = prior
        .missions(MissionCategory::Daily)
        .iter()
        .find(|r| r.id == 10)
        .unwrap();
    assert_eq!(
        (mission.count, mission.ready, mission.claimed),
        (0, false, false)
    );
    for kind in [
        QuestTransactionKind::Explicit3622HandIn,
        QuestTransactionKind::Explicit3729ParentHandIn,
    ] {
        let QuestPassPlan::Candidate(candidate) = plan(
            actor(),
            witness(kind),
            context(START + 2, true),
            Some(7),
            existing(7, &prior),
        )
        .unwrap() else {
            panic!("expected source fact candidate");
        };
        assert_eq!(candidate.actor(), actor());
        assert_eq!(candidate.kind(), kind);
        assert_eq!(candidate.before_revision(), Some(7));
        assert_eq!(candidate.after_revision(), 8);
        assert_eq!(candidate.before(), Some(&prior));
        let after = candidate.after();
        assert_eq!(after.experience(), prior.experience());
        let mission = after
            .missions(MissionCategory::Daily)
            .iter()
            .find(|r| r.id == 10)
            .unwrap();
        assert_eq!(
            (mission.count, mission.ready, mission.claimed),
            (1, true, false)
        );
        assert_eq!(
            after.missions(MissionCategory::Weekly),
            prior.missions(MissionCategory::Weekly)
        );
        assert_eq!(
            after.missions(MissionCategory::Seasonal),
            prior.missions(MissionCategory::Seasonal)
        );
        // Pure arithmetic with a hypothetical independently observed pass.
        // A real retry also needs the original unique successful quest check.
        assert_eq!(
            plan(
                actor(),
                witness(kind),
                context(START + 2, true),
                Some(8),
                existing(8, after)
            ),
            Ok(QuestPassPlan::NoChange(NoPassChange::Unchanged))
        );
    }
    // Actual quest failure would discard its candidate; prior never mutated.
    assert_eq!(prior, initial);
}

#[test]
fn refresh_retains_original_phase_and_unknown_or_future_pass_has_no_update() {
    let prior = pass_at(START);
    let complete = prior.clone();
    assert!(
        prior
            .missions(MissionCategory::Daily)
            .iter()
            .all(|r| r.id != 10)
    );
    let w = witness(QuestTransactionKind::Explicit3622HandIn);
    assert_eq!(
        plan(
            actor(),
            w,
            context(START, true),
            Some(9),
            existing(9, &prior)
        ),
        Ok(QuestPassPlan::NoChange(NoPassChange::Unchanged))
    );
    let QuestPassPlan::Candidate(refresh) = plan(
        actor(),
        w,
        context(START + 1, true),
        Some(9),
        existing(9, &prior),
    )
    .unwrap() else {
        panic!("expected actual daily refresh");
    };
    assert_eq!(refresh.after().day(), Some(START + 1));
    assert!(
        refresh
            .after()
            .missions(MissionCategory::Daily)
            .iter()
            .all(|r| r.id != 10)
    );
    assert_eq!(refresh.after_revision(), 10);
    let QuestPassPlan::Candidate(new) = plan(
        actor(),
        w,
        context(START + 2, true),
        None,
        PassSnapshot::KnownAbsent,
    )
    .unwrap() else {
        panic!("new known absent pass");
    };
    assert_eq!(new.before(), None);
    assert_eq!(new.before_revision(), None);
    assert_eq!(new.after_revision(), 1);
    assert_eq!(
        new.after()
            .missions(MissionCategory::Daily)
            .iter()
            .find(|r| r.id == 10)
            .unwrap()
            .count,
        1
    );
    let future = pass_at(START + 2);
    assert_eq!(
        plan(
            actor(),
            w,
            context(START + 1, true),
            Some(9),
            existing(9, &future)
        ),
        Ok(QuestPassPlan::NoChange(NoPassChange::InvalidPeriodOrState))
    );
    assert_eq!(
        plan(
            actor(),
            w,
            context(START, true),
            Some(i64::MAX),
            existing(i64::MAX, &prior)
        ),
        Ok(QuestPassPlan::NoChange(NoPassChange::InvalidPeriodOrState))
    );
    assert_eq!(
        plan(
            actor(),
            w,
            context(START, true),
            None,
            PassSnapshot::Unobserved
        ),
        Err(PassPlanError::UnknownPass)
    );
    assert_eq!(
        plan(
            actor(),
            w,
            context(START, true),
            Some(9),
            PassSnapshot::KnownAbsent
        ),
        Err(PassPlanError::StalePass)
    );
    assert_eq!(prior, complete);
}

#[test]
fn only_current_verified_owner_scope_and_pass_revision_may_plan() {
    let p = pass_at(START + 2);
    let w = witness(QuestTransactionKind::Explicit3622HandIn);
    let mut other = actor();
    other.role_revision += 1;
    assert_eq!(
        plan(
            actor(),
            QuestTransactionWitness { actor: other, ..w },
            context(START + 2, true),
            Some(7),
            existing(7, &p)
        ),
        Err(PassPlanError::WrongScope)
    );
    assert_eq!(
        plan(
            actor(),
            QuestTransactionWitness {
                original_candidate_verified: false,
                ..w
            },
            context(START + 2, true),
            Some(7),
            existing(7, &p)
        ),
        Err(PassPlanError::UnverifiedQuest)
    );
    assert_eq!(
        plan(
            actor(),
            w,
            context(START + 2, true),
            Some(8),
            existing(7, &p)
        ),
        Err(PassPlanError::StalePass)
    );
    let mut foreign_context = context(START + 2, true);
    foreign_context.owner = AccountId::new(9).unwrap();
    assert_eq!(
        plan(actor(), w, foreign_context, Some(7), existing(7, &p)),
        Err(PassPlanError::WrongAccount)
    );
}
