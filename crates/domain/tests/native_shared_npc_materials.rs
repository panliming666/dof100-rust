use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope,
    },
    native_shared_npc_materials::*,
};
use std::num::NonZeroU64;

type K = SharedMaterialKind;

fn account() -> SharedMaterialScope {
    SharedMaterialScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        revision: 3,
    }
}
fn actor() -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: account(),
        role: CharacterId::new(4).unwrap(),
        role_revision: 5,
        selection_generation: NonZeroU64::new(6).unwrap(),
    }
}
fn pool(rows: &[(K, u32)]) -> SharedMaterialBalances {
    let all = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: rows
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |(_, n)| u64::from(*n)),
    });
    SharedMaterialBalances::restore_complete(account(), &all).unwrap()
}
fn proof<'a>(
    level: u8,
    accepted: &'a [u16],
    completed: &'a [u16],
    met: bool,
) -> NpcLedgerObservation<'a> {
    NpcLedgerObservation {
        actor: actor(),
        current_owner_and_original_eligible: true,
        level,
        raw_accepted: accepted,
        raw_completed: completed,
        met,
        lock_evidence_complete: true,
        locked: &[],
    }
}
fn scene(quest: u16) -> NpcMeetingObservation {
    let d = definition(quest).unwrap();
    NpcMeetingObservation {
        actor: actor(),
        town_phase: true,
        town: d.town,
        area: d.area,
        destination_npc: d.npc,
        original_trigger_confirmed: true,
    }
}

#[test]
fn native_3622_meeting_and_sum_remaining_are_independent() {
    let p = pool(&[(K::ColorlessCube, 300)]);
    let a = proof(75, &[3622], &[3616], false);
    let initial = inspect(&p, actor(), a, 3622).unwrap();
    assert_eq!(
        (
            initial.definition.npc,
            initial.definition.town,
            initial.definition.area
        ),
        (126, 11, 0)
    );
    assert_eq!(initial.definition.requirements, &[(K::ColorlessCube, 500)]);
    assert_eq!(initial.definition.completion, CompletionPath::RegularHandIn);
    assert_eq!(initial.remaining, 712);
    assert_eq!(
        plan_meeting(&p, actor(), a, 3622, scene(3622)),
        Ok(MeetingCandidate::MayRecordMeeting)
    );
    assert!(!a.met);
    let ready = NpcLedgerObservation { met: true, ..a };
    assert_eq!(inspect(&p, actor(), ready, 3622).unwrap().remaining, 200);
    assert_eq!(
        plan_meeting(&p, actor(), ready, 3622, scene(3622)),
        Ok(MeetingCandidate::AlreadyRecorded)
    );
    let sufficient = pool(&[(K::ColorlessCube, 500)]);
    assert_eq!(
        inspect(&sufficient, actor(), a, 3622).unwrap().remaining,
        512
    );
    assert!(
        inspect(&sufficient, actor(), ready, 3622)
            .unwrap()
            .objective_ready
    );
    assert_eq!(p.quantity(K::ColorlessCube), 300);
}

#[test]
fn native_3763_requires_current_child_and_preserves_original_sum_cap() {
    let empty = pool(&[]);
    let ledger = proof(81, &[3729, 3763], &[3762], false);
    let first = inspect(&empty, actor(), ledger, 3763).unwrap();
    assert_eq!(
        first.definition.completion,
        CompletionPath::NativeEventStep {
            parent: 3729,
            previous_step: 3762
        }
    );
    assert_eq!(
        (
            first.definition.npc,
            first.definition.town,
            first.definition.area
        ),
        (79, 14, 0)
    );
    assert_eq!(
        first.definition.requirements,
        &[
            (K::Cube3033, 200),
            (K::Cube3034, 200),
            (K::Cube3035, 200),
            (K::Cube3036, 200)
        ]
    );
    assert_eq!(first.remaining, 1023);
    let met = NpcLedgerObservation {
        met: true,
        ..ledger
    };
    assert_eq!(inspect(&empty, actor(), met, 3763).unwrap().remaining, 511);
    let almost = pool(&[
        (K::Cube3033, 200),
        (K::Cube3034, 199),
        (K::Cube3035, 190),
        (K::Cube3036, 200),
    ]);
    assert_eq!(inspect(&almost, actor(), met, 3763).unwrap().remaining, 11);
    assert_eq!(
        plan_meeting(&empty, actor(), ledger, 3763, scene(3763)),
        Ok(MeetingCandidate::MayRecordMeeting)
    );
    let full = pool(&[
        (K::Cube3033, 200),
        (K::Cube3034, 200),
        (K::Cube3035, 200),
        (K::Cube3036, 200),
    ]);
    assert!(
        !inspect(&full, actor(), ledger, 3763)
            .unwrap()
            .objective_ready
    );
    assert!(inspect(&full, actor(), met, 3763).unwrap().objective_ready);
    for bad in [
        NpcLedgerObservation {
            raw_accepted: &[3763],
            ..ledger
        },
        NpcLedgerObservation {
            raw_accepted: &[3729],
            ..ledger
        },
        NpcLedgerObservation {
            raw_completed: &[],
            ..ledger
        },
        NpcLedgerObservation {
            raw_completed: &[3762, 3729],
            ..ledger
        },
        NpcLedgerObservation {
            raw_completed: &[3762, 3763],
            ..ledger
        },
    ] {
        assert_eq!(
            inspect(&full, actor(), bad, 3763),
            Err(NpcMaterialError::Ineligible)
        );
    }
}

#[test]
fn original_context_scope_and_lock_evidence_fail_closed() {
    let p = pool(&[(K::ColorlessCube, 500)]);
    let a = proof(75, &[3622], &[3616], false);
    let exact = scene(3622);
    for bad in [
        NpcMeetingObservation {
            town_phase: false,
            ..exact
        },
        NpcMeetingObservation { town: 14, ..exact },
        NpcMeetingObservation { area: 1, ..exact },
        NpcMeetingObservation {
            destination_npc: 79,
            ..exact
        },
    ] {
        assert_eq!(
            plan_meeting(&p, actor(), a, 3622, bad),
            Err(NpcMaterialError::WrongContext)
        );
    }
    assert_eq!(
        plan_meeting(
            &p,
            actor(),
            a,
            3622,
            NpcMeetingObservation {
                original_trigger_confirmed: false,
                ..exact
            }
        ),
        Err(NpcMaterialError::TriggerNotConfirmed)
    );
    assert_eq!(
        plan_meeting(
            &p,
            actor(),
            NpcLedgerObservation { level: 74, ..a },
            3622,
            exact
        ),
        Err(NpcMaterialError::Ineligible)
    );
    assert_eq!(
        plan_meeting(
            &p,
            actor(),
            NpcLedgerObservation {
                raw_completed: &[3621],
                ..a
            },
            3622,
            exact
        ),
        Err(NpcMaterialError::Ineligible)
    );
    let locked = NpcLedgerObservation {
        locked: &[K::ColorlessCube],
        ..a
    };
    assert_eq!(inspect(&p, actor(), locked, 3622).unwrap().remaining, 1012);
    assert_eq!(
        inspect(
            &p,
            actor(),
            NpcLedgerObservation {
                lock_evidence_complete: false,
                ..a
            },
            3622
        ),
        Err(NpcMaterialError::UnknownLocks)
    );
    let mut foreign = actor();
    foreign.account.owner = AccountId::new(9).unwrap();
    assert_eq!(
        inspect(
            &p,
            actor(),
            NpcLedgerObservation {
                actor: foreign,
                ..a
            },
            3622
        ),
        Err(NpcMaterialError::WrongAccount)
    );
    foreign = actor();
    foreign.account.revision += 1;
    assert_eq!(
        inspect(
            &p,
            actor(),
            NpcLedgerObservation {
                actor: foreign,
                ..a
            },
            3622
        ),
        Err(NpcMaterialError::StaleObservation)
    );
    foreign = actor();
    foreign.role_revision += 1;
    assert_eq!(
        plan_meeting(
            &p,
            actor(),
            a,
            3622,
            NpcMeetingObservation {
                actor: foreign,
                ..exact
            }
        ),
        Err(NpcMaterialError::StaleObservation)
    );
    assert_eq!(
        inspect(&p, actor(), a, 649),
        Err(NpcMaterialError::UnsupportedQuest)
    );
}
