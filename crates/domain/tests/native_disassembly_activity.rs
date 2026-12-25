use dof100_domain::{
    NativeRealmKey,
    content_stage::ContentStage,
    native_disassembly_activity::{
        ActivitySnapshotCompleteness as C, DISASSEMBLY_BATTLE_PASS_EVENT as PASS,
        DISASSEMBLY_JOURNEY_EVENT as JOURNEY, DisassemblyActivityError as E,
        DisassemblyActivityObservation as Observation, DisassemblyActivityStamp as Stamp,
        OriginalActivitySwitch as Switch, prove_closed_disassembly_activities as prove,
    },
};
use std::num::NonZeroU64;

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}

fn stamp() -> Stamp {
    Stamp {
        realm: realm(1),
        stage: ContentStage::Level100,
        revision: 17,
    }
}

fn flags(pass: bool, journey: bool) -> [Switch; 3] {
    [
        Switch {
            id: PASS,
            enabled: pass,
        },
        Switch {
            id: JOURNEY,
            enabled: journey,
        },
        Switch {
            id: 427,
            enabled: true,
        },
    ]
}

fn observation(master: bool, switches: &[Switch]) -> Observation<'_> {
    Observation {
        stamp: stamp(),
        completeness: C::VerifiedComplete,
        master_enabled: master,
        switches,
    }
}

#[test]
fn original_master_and_explicit_flags_truth_table_only_both_effectively_off() {
    for master in [false, true] {
        for pass in [false, true] {
            for journey in [false, true] {
                let switches = flags(pass, journey);
                let actual = observation(master, &switches);
                let result = prove(actual, stamp());
                if master && (pass || journey) {
                    assert_eq!(result, Err(E::ActiveEffectsUnsupported));
                } else {
                    let witness = result.unwrap();
                    assert_eq!(witness.stamp(), stamp());
                    witness.revalidate(actual, stamp()).unwrap();
                }
            }
        }
    }
}

#[test]
fn unknown_partial_invalid_or_wrong_realm_and_version_never_infer_off() {
    let switches = flags(false, false);
    let actual = observation(false, &switches);
    assert_eq!(
        prove(
            Observation {
                completeness: C::Unknown,
                ..actual
            },
            stamp()
        ),
        Err(E::UnknownConfig)
    );
    for missing in [&switches[0..1], &switches[1..2], &[]] {
        assert_eq!(
            prove(observation(false, missing), stamp()),
            Err(E::MissingRequiredSwitch)
        );
    }
    let duplicate = [switches[0], switches[1], switches[0]];
    assert_eq!(
        prove(observation(false, &duplicate), stamp()),
        Err(E::InvalidConfig)
    );
    let zero = [
        switches[0],
        switches[1],
        Switch {
            id: 0,
            enabled: false,
        },
    ];
    assert_eq!(
        prove(observation(false, &zero), stamp()),
        Err(E::InvalidConfig)
    );
    let excessive: Vec<_> = (1..=257).map(|id| Switch { id, enabled: false }).collect();
    assert_eq!(
        prove(observation(false, &excessive), stamp()),
        Err(E::InvalidConfig)
    );
    assert_eq!(
        prove(
            actual,
            Stamp {
                realm: realm(2),
                ..stamp()
            }
        ),
        Err(E::WrongRealm)
    );
    assert_eq!(
        prove(
            actual,
            Stamp {
                revision: 18,
                ..stamp()
            }
        ),
        Err(E::StaleRevision)
    );
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
    ] {
        assert_eq!(
            prove(actual, Stamp { stage, ..stamp() }),
            Err(E::UnsupportedStage)
        );
        assert_eq!(
            prove(
                Observation {
                    stamp: Stamp { stage, ..stamp() },
                    ..actual
                },
                Stamp { stage, ..stamp() }
            ),
            Err(E::UnsupportedStage)
        );
    }
    let overflow = Stamp {
        revision: (i64::MAX as u64) + 1,
        ..stamp()
    };
    assert_eq!(
        prove(
            Observation {
                stamp: overflow,
                ..actual
            },
            overflow
        ),
        Err(E::InvalidConfig)
    );
}

#[test]
fn revalidation_binds_full_snapshot_not_just_off_value_or_stale_revision() {
    let switches = flags(false, false);
    let initial = observation(false, &switches);
    let witness = prove(initial, stamp()).unwrap();
    let reordered = [switches[2], switches[1], switches[0]];
    witness
        .revalidate(observation(false, &reordered), stamp())
        .unwrap();

    let changed = flags(true, false);
    assert_eq!(
        witness.revalidate(observation(false, &changed), stamp()),
        Err(E::ChangedSnapshot)
    );
    assert_eq!(
        witness.revalidate(observation(true, &switches), stamp()),
        Err(E::ChangedSnapshot)
    );
    let unrelated = [
        switches[0],
        switches[1],
        Switch {
            id: 427,
            enabled: false,
        },
    ];
    assert_eq!(
        witness.revalidate(observation(false, &unrelated), stamp()),
        Err(E::ChangedSnapshot)
    );
    let newer = Stamp {
        revision: 18,
        ..stamp()
    };
    let now = Observation {
        stamp: newer,
        ..initial
    };
    assert_eq!(witness.revalidate(now, stamp()), Err(E::StaleRevision));
    assert_eq!(witness.revalidate(now, newer), Err(E::ChangedSnapshot));
    assert_eq!(
        witness.revalidate(observation(true, &changed), stamp()),
        Err(E::ActiveEffectsUnsupported)
    );
}
