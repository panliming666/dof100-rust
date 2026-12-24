use dof100_domain::{
    AccountId, CharacterId,
    raid_admission::{RaidMemberId, RaidMode, RaidPhase, RaidRunStatus},
    sirocco_solo_progress::{
        SiroccoSoloError as E, SiroccoSoloProgress, SiroccoSoloScope, TrustedSiroccoSoloAdmission,
        TrustedSiroccoSoloClear,
    },
};
use std::num::NonZeroU64;

fn scope(mode: RaidMode) -> SiroccoSoloScope {
    SiroccoSoloScope {
        run: NonZeroU64::MIN,
        member: RaidMemberId {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(1).unwrap(),
        },
        mode,
    }
}
fn admission(mode: RaidMode) -> TrustedSiroccoSoloAdmission {
    TrustedSiroccoSoloAdmission {
        scope: scope(mode),
        paid_ticket: 10316916,
        paid_verified: true,
        started_unix_seconds: 100,
    }
}
fn start(mode: RaidMode) -> SiroccoSoloProgress {
    SiroccoSoloProgress::from_synthetic_trusted_admission(admission(mode)).unwrap()
}
fn settle_map(state: &mut SiroccoSoloProgress, map: u32, now: i64) {
    let selected = state
        .select_trusted(state.scope(), state.view().revision, map, now)
        .unwrap();
    let proof = TrustedSiroccoSoloClear {
        scope: state.scope(),
        selected,
        settlement_verified: true,
    };
    state
        .settle_trusted(state.view().revision, proof, now)
        .unwrap();
}

#[test]
fn guide_left_route_early_second_phase_only_true_coffin_completes() {
    let mut state = start(RaidMode::SiroccoGuide);
    let base = 100000387;
    let phase2 = 100000403;
    assert_eq!(state.view().due_unix_seconds, 2500);
    assert_eq!(state.view().remaining_seconds, 2400);
    assert_eq!(state.available_maps(), [base]);
    settle_map(&mut state, base, 101);
    assert_eq!(
        state.available_maps(),
        (base + 4..=base + 7).collect::<Vec<_>>()
    );
    settle_map(&mut state, base + 7, 102);
    assert!(state.available_maps().contains(&(base + 10)));
    assert!(state.available_maps().contains(&(base + 11)));
    settle_map(&mut state, base + 8, 103);
    assert!(!state.available_maps().contains(&(base + 9)));
    assert!(!state.available_maps().contains(&(base + 11)));
    settle_map(&mut state, base + 10, 104);
    assert!(state.available_maps().contains(&(base + 12)));
    assert!(state.available_maps().contains(&(base + 14)));
    settle_map(&mut state, base + 14, 105);
    assert_eq!(state.view().phase, RaidPhase::Rest);
    assert_eq!(state.view().first_exit, Some(base + 14));
    assert_eq!(state.view().due_unix_seconds, 405);
    assert_eq!(state.view().remaining_seconds, 300);
    assert_eq!(state.available_maps(), [phase2]);
    settle_map(&mut state, phase2, 110);
    assert_eq!(state.view().phase, RaidPhase::Second);
    assert_eq!(state.view().due_unix_seconds, 2510);
    assert_eq!(state.available_maps(), [phase2 + 4, phase2 + 6]);
    settle_map(&mut state, phase2 + 6, 111);
    assert_eq!(
        state.available_maps(),
        [phase2 + 4, phase2 + 11, phase2 + 12]
    );
    settle_map(&mut state, phase2 + 11, 112);
    assert!(state.available_maps().contains(&(phase2 + 13)));
    assert!(!state.available_maps().contains(&(phase2 + 8)));
    settle_map(&mut state, phase2 + 13, 113);
    assert_eq!(state.view().status, RaidRunStatus::Active);
    assert!(!state.completed_at(phase2 + 13));
    assert!(state.available_maps().contains(&(phase2 + 8)));
    settle_map(&mut state, phase2 + 8, 114);
    assert!(state.completed_at(phase2 + 8));
    assert!(!state.completed_at(phase2 + 13));
    assert_eq!(state.view().remaining_seconds, 0);
    assert_eq!(state.view().last_exit, Some(phase2 + 8));
    assert!(state.available_maps().is_empty());
}

#[test]
fn squad_right_route_waited_break_uses_actual_observed_time_and_mode_isolation() {
    let mut state = start(RaidMode::SiroccoSquad);
    let base = 100000447;
    let phase2 = 100000463;
    assert_eq!(state.available_maps(), [base]);
    assert_eq!(
        state.select_trusted(state.scope(), state.view().revision, 100000387, 100),
        Err(E::MapNotOpen)
    );
    settle_map(&mut state, base, 101);
    settle_map(&mut state, base + 7, 102);
    settle_map(&mut state, base + 11, 103);
    assert!(!state.available_maps().contains(&(base + 10)));
    assert!(state.available_maps().contains(&(base + 15)));
    settle_map(&mut state, base + 15, 104);
    assert_eq!(state.view().phase, RaidPhase::Rest);
    let view = state
        .tick_trusted(state.scope(), state.view().revision, 403)
        .unwrap();
    assert_eq!((view.phase, view.remaining_seconds), (RaidPhase::Rest, 1));
    let view = state
        .tick_trusted(state.scope(), state.view().revision, 409)
        .unwrap();
    assert_eq!(
        (view.phase, view.due_unix_seconds, view.remaining_seconds),
        (RaidPhase::Second, 2809, 2400)
    );
    settle_map(&mut state, phase2, 410);
    settle_map(&mut state, phase2 + 6, 411);
    settle_map(&mut state, phase2 + 11, 412);
    settle_map(&mut state, phase2 + 13, 413);
    settle_map(&mut state, phase2 + 8, 414);
    assert!(state.completed_at(phase2 + 8));
    assert!(!state.completed_at(100000411));
}

#[test]
fn unverified_payment_mode_and_time_rejected_before_run_creation() {
    let e = admission(RaidMode::SiroccoGuide);
    assert_eq!(
        SiroccoSoloProgress::from_synthetic_trusted_admission(TrustedSiroccoSoloAdmission {
            paid_verified: false,
            ..e
        }),
        Err(E::MissingPaidEvidence)
    );
    assert_eq!(
        SiroccoSoloProgress::from_synthetic_trusted_admission(TrustedSiroccoSoloAdmission {
            paid_ticket: 10316036,
            ..e
        }),
        Err(E::MissingPaidEvidence)
    );
    for mode in [
        RaidMode::SiroccoNormal,
        RaidMode::SiroccoHard,
        RaidMode::OzmaGuide,
    ] {
        assert_eq!(
            SiroccoSoloProgress::from_synthetic_trusted_admission(admission(mode)),
            Err(E::UnsupportedMode)
        );
    }
    assert_eq!(
        SiroccoSoloProgress::from_synthetic_trusted_admission(TrustedSiroccoSoloAdmission {
            started_unix_seconds: -1,
            ..e
        }),
        Err(E::InvalidUnixTime)
    );
    assert_eq!(
        SiroccoSoloProgress::from_synthetic_trusted_admission(TrustedSiroccoSoloAdmission {
            started_unix_seconds: i64::from(u32::MAX),
            ..e
        }),
        Err(E::DeadlineOverflow)
    );
}

#[test]
fn wrong_scope_wrong_map_unproved_settlement_and_stale_revision_never_clear() {
    let mut state = start(RaidMode::SiroccoGuide);
    let scope = state.scope();
    let before = state.clone();
    let wrong = SiroccoSoloScope {
        run: NonZeroU64::new(2).unwrap(),
        ..scope
    };
    assert_eq!(
        state.select_trusted(wrong, state.view().revision, 100000387, 100),
        Err(E::ScopeMismatch)
    );
    let wrong = SiroccoSoloScope {
        member: RaidMemberId {
            owner: AccountId::new(2).unwrap(),
            ..scope.member
        },
        ..scope
    };
    assert_eq!(
        state.select_trusted(wrong, state.view().revision, 100000387, 100),
        Err(E::ScopeMismatch)
    );
    assert_eq!(
        state.select_trusted(scope, state.view().revision, 100000401, 100),
        Err(E::MapNotOpen)
    );
    assert_eq!(state, before);
    let selected = state
        .select_trusted(scope, state.view().revision, 100000387, 100)
        .unwrap();
    let v = state.view().revision;
    let proof = TrustedSiroccoSoloClear {
        scope,
        selected,
        settlement_verified: true,
    };
    assert_eq!(
        state.select_trusted(scope, v, 100000387, 100),
        Err(E::SelectionInFlight)
    );
    assert_eq!(
        state.settle_trusted(
            v,
            TrustedSiroccoSoloClear {
                settlement_verified: false,
                ..proof
            },
            100
        ),
        Err(E::MissingSettlementEvidence)
    );
    assert_eq!(
        state.settle_trusted(
            v,
            TrustedSiroccoSoloClear {
                selected: dof100_domain::sirocco_solo_progress::SiroccoSoloSelection {
                    map: 100000401,
                    ..selected
                },
                ..proof
            },
            100
        ),
        Err(E::SelectionMismatch)
    );
    assert_eq!(state.cleared().count(), 0);
    state.settle_trusted(v, proof, 100).unwrap();
    assert_eq!(
        state.settle_trusted(v, proof, 100),
        Err(E::RevisionConflict)
    );
    assert_eq!(
        state.settle_trusted(state.view().revision, proof, 100),
        Err(E::SelectionMismatch)
    );
    assert_eq!(state.cleared().collect::<Vec<_>>(), [100000387]);
    assert_eq!(
        state.select_trusted(scope, state.view().revision, 100000387, 100),
        Err(E::MapNotOpen)
    );
    let next = state
        .select_trusted(scope, state.view().revision, 100000394, 100)
        .unwrap();
    assert_ne!(next.token, selected.token);
    assert_eq!(
        state.settle_trusted(
            state.view().revision,
            TrustedSiroccoSoloClear {
                selected: dof100_domain::sirocco_solo_progress::SiroccoSoloSelection {
                    map: next.map,
                    ..selected
                },
                ..proof
            },
            100
        ),
        Err(E::SelectionMismatch)
    );
    assert_eq!(state.cleared().collect::<Vec<_>>(), [100000387]);
}

#[test]
fn monotonic_clock_and_exact_timeout_never_settle_or_reopen() {
    let mut state = start(RaidMode::SiroccoGuide);
    let scope = state.scope();
    let selected = state
        .select_trusted(scope, state.view().revision, 100000387, 2499)
        .unwrap();
    let proof = TrustedSiroccoSoloClear {
        scope,
        selected,
        settlement_verified: true,
    };
    let before = state.clone();
    assert_eq!(
        state.settle_trusted(state.view().revision, proof, 2498),
        Err(E::ClockReversed)
    );
    assert_eq!(state, before);
    assert_eq!(
        state.settle_trusted(state.view().revision, proof, 2500),
        Err(E::Terminal)
    );
    assert_eq!(state.view().status, RaidRunStatus::Failed);
    assert_eq!(state.view().remaining_seconds, 0);
    assert!(state.view().selected.is_none());
    assert_eq!(state.cleared().count(), 0);
    assert_eq!(
        state.select_trusted(scope, state.view().revision, 100000387, 2499),
        Err(E::ClockReversed)
    );
    assert_eq!(
        state.select_trusted(scope, state.view().revision, 100000387, 2501),
        Err(E::Terminal)
    );
}
