use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope,
    },
    native_shared_npc_materials::{
        MeetingCandidate, NpcLedgerObservation, NpcMeetingObservation, plan_meeting,
    },
    native_shared_resume3763::*,
};
use std::num::NonZeroU64;

type K = SharedMaterialKind;

fn account(revision: u64) -> SharedMaterialScope {
    SharedMaterialScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        revision,
    }
}
fn actor(id: u64, pool_revision: u64) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: account(pool_revision),
        role: CharacterId::new(id).unwrap(),
        role_revision: 10,
        selection_generation: NonZeroU64::new(11).unwrap(),
    }
}
fn pool(revision: u64, quantities: [u32; 4]) -> SharedMaterialBalances {
    let all = K::ALL.map(|kind| {
        let count = match kind {
            K::Cube3033 => quantities[0],
            K::Cube3034 => quantities[1],
            K::Cube3035 => quantities[2],
            K::Cube3036 => quantities[3],
            K::ColorlessCube => 99,
            _ => 0,
        };
        SharedMaterialRow {
            item: kind.item(),
            quantity: u64::from(count),
        }
    });
    SharedMaterialBalances::restore_complete(account(revision), &all).unwrap()
}
fn proof<'a>(
    actor: SharedMaterialActorScope,
    active: &'a [u16],
    done: &'a [u16],
    met: bool,
    gold: u32,
) -> ParentResumeObservation<'a> {
    ParentResumeObservation {
        ledger: NpcLedgerObservation {
            actor,
            current_owner_and_original_eligible: true,
            level: 81,
            raw_accepted: active,
            raw_completed: done,
            met,
            lock_evidence_complete: true,
            locked: &[],
        },
        complete_raw_ledger: true,
        town_phase: true,
        parent_requirements_confirmed: true,
        canonical_material_authority_confirmed: true,
        role_gold: gold,
    }
}

#[test]
fn sibling_refill_requires_a_new_pool_version_and_never_inherits_dialogue() {
    // All snapshots below are hypothetical trusted observations for this
    // original high-level source contract, NOT generated real characters.
    let before = pool(1, [203, 203, 203, 199]);
    let a_old = actor(3, 1);
    let a_before = proof(a_old, &[3729, 3763], &[3710, 3762], false, 100);
    assert_eq!(
        plan_meeting(
            &before,
            a_old,
            a_before.ledger,
            3763,
            NpcMeetingObservation {
                actor: a_old,
                town_phase: true,
                town: 14,
                area: 0,
                destination_npc: 79,
                original_trigger_confirmed: true
            }
        ),
        Ok(MeetingCandidate::MayRecordMeeting)
    );
    // Model the externally persisted role-only met observation separately.
    let a_met = proof(a_old, &[3729, 3763], &[3710, 3762], true, 100);
    assert_eq!(
        plan_resume(&before, a_old, a_met),
        Ok(ResumeCandidate::ObjectiveIncomplete { remaining: 1 })
    );
    // External sibling contribution observed with a newer account revision:
    // this module cannot mint/credit the pool or copy dialogue to a sibling.
    let refill = pool(2, [203, 203, 203, 203]);
    let a = actor(3, 2);
    let b = actor(4, 2);
    assert_eq!(
        plan_resume(&refill, a_old, a_met),
        Err(ResumeError::WrongScope)
    );
    let b_not_met = proof(b, &[3729, 3763], &[3710, 3762], false, 200);
    assert_eq!(
        plan_resume(&refill, b, b_not_met),
        Ok(ResumeCandidate::ObjectiveIncomplete { remaining: 512 })
    );
    let current_a = proof(a, &[3729, 3763], &[3710, 3762], true, 100);
    let ResumeCandidate::Child(candidate) = plan_resume(&refill, a, current_a).unwrap() else {
        panic!("expected child-only proposal");
    };
    assert_eq!(candidate.actor(), a);
    assert_eq!(candidate.before_pool(), &refill);
    assert_eq!(candidate.after_pool().scope().revision, 3);
    for kind in [K::Cube3033, K::Cube3034, K::Cube3035, K::Cube3036] {
        assert_eq!(refill.quantity(kind), 203);
        assert_eq!(candidate.after_pool().quantity(kind), 3);
    }
    assert_eq!(candidate.after_pool().quantity(K::ColorlessCube), 99);
    assert_eq!(candidate.role_gold_before(), 100);
    assert_eq!(candidate.role_gold_after(), 6868);
    assert_eq!(candidate.accepted_candidate(), [3729]);
    assert_eq!(candidate.completed_candidate(), [3710, 3762, 3763]);
    assert_eq!(candidate.clear_child_dialogue_on_commit(), 3763);
    assert!(candidate.parent_ready_after_commit());
    assert_eq!(current_a.ledger.raw_accepted, &[3729, 3763]);
}

#[test]
fn completed_final_child_has_no_new_debit_and_parent_reward_is_distinct() {
    // Separately supplied hypothetical post-commit raw observation; no
    // candidate here is treated as a successful stored child receipt.
    let observed = pool(3, [3, 3, 3, 3]);
    let a = actor(3, 3);
    let done = proof(a, &[3729], &[3710, 3762, 3763], false, 6868);
    assert_eq!(
        plan_resume(&observed, a, done),
        Ok(ResumeCandidate::NoPendingEventChild { parent_ready: true })
    );
    assert_eq!(observed.quantity(K::Cube3033), 3);
    assert_eq!(done.ledger.raw_accepted, [3729]);
    // 3762 is not this event step, so no guessed later transition.
    let earlier = proof(a, &[3729, 3762], &[3710], false, 6868);
    assert_eq!(
        plan_resume(&observed, a, earlier),
        Ok(ResumeCandidate::NoPendingEventChild {
            parent_ready: false
        })
    );
}

#[test]
fn invalid_authority_or_true_planning_failure_is_no_candidate_or_change() {
    let current = pool(2, [203, 203, 203, 203]);
    let a = actor(3, 2);
    let before = current.clone();
    let full = proof(a, &[3729, 3763], &[3710, 3762], true, 100);
    assert_eq!(
        plan_resume(
            &current,
            a,
            ParentResumeObservation {
                role_gold: i32::MAX as u32,
                ..full
            }
        ),
        Err(ResumeError::Overflow)
    );
    assert_eq!(
        plan_resume(
            &current,
            a,
            ParentResumeObservation {
                canonical_material_authority_confirmed: false,
                ..full
            }
        ),
        Err(ResumeError::UnknownMaterialAuthority)
    );
    assert_eq!(
        plan_resume(
            &current,
            a,
            ParentResumeObservation {
                parent_requirements_confirmed: false,
                ..full
            }
        ),
        Err(ResumeError::Ineligible)
    );
    assert_eq!(
        plan_resume(
            &current,
            a,
            ParentResumeObservation {
                town_phase: false,
                ..full
            }
        ),
        Err(ResumeError::Ineligible)
    );
    assert_eq!(
        plan_resume(
            &current,
            a,
            ParentResumeObservation {
                complete_raw_ledger: false,
                ..full
            }
        ),
        Err(ResumeError::InvalidLedger)
    );
    let locked = NpcLedgerObservation {
        locked: &[K::Cube3036],
        ..full.ledger
    };
    assert_eq!(
        plan_resume(
            &current,
            a,
            ParentResumeObservation {
                ledger: locked,
                ..full
            }
        ),
        Err(ResumeError::Locked)
    );
    let out_of_order = proof(a, &[3729, 3763], &[3710, 3763], true, 100);
    assert_eq!(
        plan_resume(&current, a, out_of_order),
        Err(ResumeError::InvalidLedger)
    );
    assert_eq!(current, before);
    assert_eq!(full.ledger.raw_completed, [3710, 3762]);
}
