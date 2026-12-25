use dof100_server::native_early_c31_parts::{EarlyC31PartKind, PreparedEarlyC31Parts};

#[test]
fn original_c31_parts_match_source_and_actual_first_replay_order() {
    let first =
        PreparedEarlyC31Parts::from_observed_active_3145(true, &[3145], &[], false).unwrap();
    assert_eq!(first.kind(), EarlyC31PartKind::IncompleteFirstAcceptance);
    let rows: Vec<_> = first
        .parts()
        .iter()
        .map(|p| (p.key().class, p.key().opcode, p.body()))
        .collect();
    assert_eq!(
        rows,
        [
            (1, 31, &[1, 0x49, 0x0c, 1, 0, 0, 0, 0][..]),
            (0, 345, &[0; 20][..]),
            (0, 561, &[1, 0, 0, 0, 0x49, 0x0c, 1, 0, 0, 0][..]),
        ]
    );
    let replay =
        PreparedEarlyC31Parts::from_observed_active_3145(false, &[3145], &[], false).unwrap();
    assert_eq!(replay.kind(), EarlyC31PartKind::ActiveReplayAckOnly);
    assert_eq!(replay.parts(), &first.parts()[..1]);
}

#[test]
fn unrelated_or_unknown_ledger_never_prepares_first_acceptance() {
    for (accepted, completed, ready) in [
        (&[][..], &[][..], false),
        (&[4873][..], &[][..], false),
        (&[3145, 4873][..], &[][..], false),
        (&[3145][..], &[3145][..], false),
        (&[3145][..], &[][..], true),
    ] {
        assert!(
            PreparedEarlyC31Parts::from_observed_active_3145(true, accepted, completed, ready)
                .is_err()
        );
    }
    let reject = PreparedEarlyC31Parts::from_observed_known_rejection().unwrap();
    assert_eq!(reject.kind(), EarlyC31PartKind::KnownRejection);
    assert_eq!(reject.parts()[0].body(), &[0, 20, 0]);
}
