use dof100_domain::{
    native_early_quest_catch_up::{
        NativeEarlyCatchUpError as E, NativeEarlyCatchUpFacts as Facts,
        native_early_catch_up_definition, observe_no_native_early_catch_up,
    },
    native_level_progression::{OriginalLevelXp, experience_for_level},
};

fn xp_at_level(level: u8) -> OriginalLevelXp {
    OriginalLevelXp::restore(level, experience_for_level(level).unwrap()).unwrap()
}

fn facts<'a>(xp: OriginalLevelXp, accepted: &'a [u16], completed: &'a [u16]) -> Facts<'a> {
    Facts {
        job: Some(9),
        raw_grow: Some(0),
        ordinary_campaign: Some(true),
        progression_after_base: Some(xp),
        accepted: Some(accepted),
        completed: Some(completed),
    }
}

#[test]
fn complete_source_catalog_has_two_exact_successor_edges() {
    let first = native_early_catch_up_definition(3145).unwrap();
    let next = native_early_catch_up_definition(4873).unwrap();
    assert_eq!(
        (
            first.finished,
            first.potential_successor,
            first.successor_floor
        ),
        (3145, 4873, 1)
    );
    assert_eq!(
        (
            next.finished,
            next.potential_successor,
            next.successor_floor
        ),
        (4873, 3146, 3)
    );
    assert_eq!(native_early_catch_up_definition(3146), None);
    assert_eq!(native_early_catch_up_definition(0), None);
}

#[test]
fn no_increase_when_actual_post_base_level_already_meets_sole_source_floor() {
    let cases: [(u16, u16, u8, &[u16]); 2] =
        [(3145, 4873, 1, &[3145]), (4873, 3146, 3, &[3145, 4873])];
    for (finished, successor, floor, completed) in cases {
        for level in floor..=100 {
            let xp = xp_at_level(level);
            let next = [successor];
            for accepted in [&[][..], next.as_slice()] {
                let observed =
                    observe_no_native_early_catch_up(finished, facts(xp, accepted, completed))
                        .unwrap();
                assert_eq!(observed.progression_after_base(), xp);
                assert_eq!(observed.definition().potential_successor, successor);
                assert_eq!(observed.definition().successor_floor, floor);
            }
        }
    }
    // From actual tutorial1248 and original base quest source amounts, these
    // are lower-bound test fixtures only, not claimed actual gameplay totals.
    let bounds: [(u16, u8, u64, &[u16]); 2] =
        [(3145, 3, 2916, &[3145]), (4873, 4, 3534, &[3145, 4873])];
    for (finished, level, exp, completed) in bounds {
        let xp = OriginalLevelXp::restore(level, exp).unwrap();
        assert_eq!(
            observe_no_native_early_catch_up(finished, facts(xp, &[], completed))
                .unwrap()
                .progression_after_base(),
            xp
        );
    }
}

#[test]
fn possible_positive_catch_up_remains_unresolved_not_an_award() {
    for level in [1, 2] {
        assert_eq!(
            observe_no_native_early_catch_up(4873, facts(xp_at_level(level), &[], &[3145, 4873]),),
            Err(E::SuccessorEligibilityUnresolved)
        );
    }
}

#[test]
fn rejects_unknown_or_incomplete_and_other_role_contexts() {
    let known = facts(xp_at_level(3), &[], &[3145, 4873]);
    let observe = |facts| observe_no_native_early_catch_up(4873, facts);
    for missing in [
        Facts { job: None, ..known },
        Facts {
            raw_grow: None,
            ..known
        },
        Facts {
            ordinary_campaign: None,
            ..known
        },
        Facts {
            progression_after_base: None,
            ..known
        },
        Facts {
            accepted: None,
            ..known
        },
        Facts {
            completed: None,
            ..known
        },
    ] {
        assert_eq!(observe(missing), Err(E::UnknownObservation));
    }
    for unsupported in [
        Facts {
            job: Some(10),
            ..known
        },
        Facts {
            raw_grow: Some(1),
            ..known
        },
        Facts {
            ordinary_campaign: Some(false),
            ..known
        },
    ] {
        assert_eq!(observe(unsupported), Err(E::UnsupportedScope));
    }
    for malformed in [
        Facts {
            completed: Some(&[]),
            ..known
        },
        Facts {
            completed: Some(&[4873]),
            ..known
        },
        Facts {
            completed: Some(&[3145, 3145]),
            ..known
        },
        Facts {
            completed: Some(&[3145, 4873, 3146]),
            ..known
        },
        Facts {
            accepted: Some(&[4873]),
            ..known
        },
        Facts {
            accepted: Some(&[3146, 3146]),
            ..known
        },
        Facts {
            accepted: Some(&[10100]),
            ..known
        },
    ] {
        assert_eq!(observe(malformed), Err(E::UnsupportedLedger));
    }
    assert_eq!(
        observe_no_native_early_catch_up(3146, known),
        Err(E::UnknownQuest)
    );
}
