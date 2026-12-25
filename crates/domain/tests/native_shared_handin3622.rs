use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_level_progression::{OriginalLevelXp, experience_for_level},
    native_shared_handin3622::*,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope,
    },
    native_shared_npc_materials::NpcLedgerObservation,
};
use std::num::NonZeroU64;

type K = SharedMaterialKind;

fn account(rev: u64) -> SharedMaterialScope {
    SharedMaterialScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        revision: rev,
    }
}
fn actor(role: u64, rev: u64) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: account(rev),
        role: CharacterId::new(role).unwrap(),
        role_revision: 10,
        selection_generation: NonZeroU64::new(11).unwrap(),
    }
}
fn pool(rev: u64, colorless: u32) -> SharedMaterialBalances {
    let all = K::ALL.map(|k| SharedMaterialRow {
        item: k.item(),
        quantity: if k == K::ColorlessCube {
            u64::from(colorless)
        } else if k == K::Cube3033 {
            77
        } else {
            0
        },
    });
    SharedMaterialBalances::restore_complete(account(rev), &all).unwrap()
}
fn proof<'a>(
    actor: SharedMaterialActorScope,
    active: &'a [u16],
    done: &'a [u16],
    met: bool,
    xp: OriginalLevelXp,
) -> HandInObservation<'a> {
    HandInObservation {
        ledger: NpcLedgerObservation {
            actor,
            current_owner_and_original_eligible: true,
            level: xp.level(),
            raw_accepted: active,
            raw_completed: done,
            met,
            lock_evidence_complete: true,
            locked: &[],
        },
        complete_raw_ledger: true,
        town_phase: true,
        original_hand_in_confirmed: true,
        canonical_material_authority_confirmed: true,
        quest_drug_active: Some(false),
        growth_contract_active: Some(false),
        progression: xp,
        role_gold: 100,
    }
}
fn original_level75() -> OriginalLevelXp {
    OriginalLevelXp::restore(75, experience_for_level(75).unwrap()).unwrap()
}

#[test]
fn actual_source_fixed_reward_and_material_after_shared_refill() {
    // These are abstract trusted metadata observations; no high-level role
    // or actual NPC meeting, inventory or shared credit is constructed.
    let xp = original_level75();
    let short = pool(1, 499);
    let old = actor(3, 1);
    let old_met = proof(old, &[3622], &[3621], true, xp);
    assert_eq!(
        plan(&short, old, old_met),
        Ok(HandInProposal::ObjectiveIncomplete { remaining: 1 })
    );
    let full = pool(2, 505);
    let a = actor(3, 2);
    let b = actor(4, 2);
    assert_eq!(plan(&full, old, old_met), Err(HandInError::WrongScope));
    assert_eq!(
        plan(&full, b, proof(b, &[3622], &[3621], false, xp)),
        Ok(HandInProposal::ObjectiveIncomplete { remaining: 512 })
    );
    let current = proof(a, &[3622], &[3621], true, xp);
    let HandInProposal::Candidate(candidate) = plan(&full, a, current).unwrap() else {
        panic!("expected complete pure candidate");
    };
    assert_eq!(candidate.actor(), a);
    assert_eq!(candidate.before_pool(), &full);
    assert_eq!(candidate.after_pool().scope().revision, 3);
    assert_eq!(candidate.after_pool().quantity(K::ColorlessCube), 5);
    assert_eq!(candidate.after_pool().quantity(K::Cube3033), 77);
    assert_eq!(full.quantity(K::ColorlessCube), 505);
    assert_eq!(candidate.role_gold_before(), 100);
    assert_eq!(candidate.role_gold_after(), 6148);
    assert_eq!(candidate.progression().after.level(), 75);
    assert_eq!(
        candidate.progression().after.total_exp(),
        xp.total_exp() + 2023832
    );
    assert_eq!(candidate.progression().applied_character_exp, 2023832);
    assert_eq!(candidate.accepted_candidate(), []);
    assert_eq!(candidate.completed_candidate(), [3621, 3622]);
    assert_eq!(candidate.clear_dialogue_on_commit(), 3622);
    assert_eq!(candidate.pending_hand_in_pass_fact(), (13, 1));
    assert_eq!(SUCCESSOR, 3623);
    assert_eq!(current.ledger.raw_accepted, [3622]);
    assert_eq!(current.progression, xp);
}

#[test]
fn known_completed_observation_cannot_plan_another_debit() {
    let xp = original_level75();
    let p = pool(3, 5);
    let a = actor(3, 3);
    // Hypothetical independently observed stored result, not publication
    // of prior pure candidate. The actual C34 response belongs to its owner.
    let done = proof(a, &[], &[3621, 3622], false, xp);
    assert_eq!(plan(&p, a, done), Ok(HandInProposal::AlreadyCompleted));
    assert_eq!(p.quantity(K::ColorlessCube), 5);
    assert_eq!(p.scope().revision, 3);
}

#[test]
fn known_real_source_branches_are_excluded_when_not_complete() {
    let p = pool(2, 505);
    let a = actor(3, 2);
    let xp = original_level75();
    let base = proof(a, &[3622], &[3621], true, xp);
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                quest_drug_active: None,
                ..base
            }
        ),
        Err(HandInError::UnsupportedRewardContext)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                quest_drug_active: Some(true),
                ..base
            }
        ),
        Err(HandInError::UnsupportedRewardContext)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                growth_contract_active: Some(true),
                ..base
            }
        ),
        Err(HandInError::UnsupportedRewardContext)
    );
    let almost = OriginalLevelXp::restore(75, experience_for_level(76).unwrap() - 1).unwrap();
    assert_eq!(
        plan(&p, a, proof(a, &[3622], &[3621], true, almost)),
        Err(HandInError::LevelTransitionDeferred)
    );
    let cap = OriginalLevelXp::restore(100, experience_for_level(100).unwrap()).unwrap();
    assert_eq!(
        plan(&p, a, proof(a, &[3622], &[3621], true, cap)),
        Err(HandInError::UnsupportedRewardContext)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                role_gold: i32::MAX as u32,
                ..base
            }
        ),
        Err(HandInError::Overflow)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                town_phase: false,
                ..base
            }
        ),
        Err(HandInError::Ineligible)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                original_hand_in_confirmed: false,
                ..base
            }
        ),
        Err(HandInError::Ineligible)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                canonical_material_authority_confirmed: false,
                ..base
            }
        ),
        Err(HandInError::UnknownMaterialAuthority)
    );
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                complete_raw_ledger: false,
                ..base
            }
        ),
        Err(HandInError::InvalidLedger)
    );
    let locked = NpcLedgerObservation {
        locked: &[K::ColorlessCube],
        ..base.ledger
    };
    assert_eq!(
        plan(
            &p,
            a,
            HandInObservation {
                ledger: locked,
                ..base
            }
        ),
        Err(HandInError::Locked)
    );
    assert_eq!(p.quantity(K::ColorlessCube), 505);
    assert_eq!(base.ledger.raw_accepted, [3622]);
}
