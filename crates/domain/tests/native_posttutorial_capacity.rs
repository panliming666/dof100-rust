use dof100_domain::native_posttutorial_rewards::{
    EquipmentHeadroom, EquipmentHeadroomObservation as Observation, assess_3145_equipment_headroom,
};

fn observation() -> Observation<'static> {
    Observation {
        job: 9,
        growth: 0,
        expansion_stage: Some(0),
        complete_main_bag: true,
        complete_bag_locks: true,
        occupied_slots: &[],
        locked_slots: &[],
    }
}

#[test]
fn original_equipment_tab_has_32_plus_three_eight_slot_expansions() {
    for (stage, last, count) in [(0, 40, 32), (1, 48, 40), (2, 56, 48), (3, 64, 56)] {
        let plan = assess_3145_equipment_headroom(Observation {
            expansion_stage: Some(stage),
            ..observation()
        })
        .unwrap();
        assert_eq!(
            plan,
            EquipmentHeadroom {
                equipment_first: 9,
                equipment_last: last,
                unlocked_empty: count,
                required_six: 6,
            }
        );
        assert!(plan.fits_six_equipment());
    }
}

#[test]
fn six_independent_gear_copies_require_six_unlocked_empty_positions() {
    let slots: Vec<_> = (9..=34).collect();
    let exact = Observation {
        occupied_slots: &slots,
        // Locked occupied positions and unrelated tabs do not consume extra room.
        locked_slots: &[9, 34, 65, 367],
        ..observation()
    };
    let headroom = assess_3145_equipment_headroom(exact).unwrap();
    assert_eq!(headroom.unlocked_empty, 6);
    assert!(headroom.fits_six_equipment());
    let short = assess_3145_equipment_headroom(Observation {
        locked_slots: &[9, 34, 35, 65, 367],
        ..exact
    })
    .unwrap();
    assert_eq!(short.unlocked_empty, 5);
    assert!(!short.fits_six_equipment());
    assert_eq!(slots, (9..=34).collect::<Vec<_>>());
}

#[test]
fn quickbar_and_locked_or_unexpanded_slots_cannot_reserve_equipment_room() {
    let full: Vec<_> = (9..=40).collect();
    let base = Observation {
        occupied_slots: &full,
        ..observation()
    };
    let no_room = assess_3145_equipment_headroom(base).unwrap();
    assert_eq!(no_room.unlocked_empty, 0);
    assert!(!no_room.fits_six_equipment());
    let expanded = Observation {
        expansion_stage: Some(1),
        locked_slots: &[3, 4, 41, 42],
        ..base
    };
    let room = assess_3145_equipment_headroom(expanded).unwrap();
    assert_eq!(room.unlocked_empty, 6);
    assert!(room.fits_six_equipment());
    let short = assess_3145_equipment_headroom(Observation {
        locked_slots: &[3, 4, 41, 42, 43],
        ..expanded
    })
    .unwrap();
    assert_eq!(short.unlocked_empty, 5);
    assert!(!short.fits_six_equipment());
}

#[test]
fn unknown_or_duplicate_authoritative_observation_is_not_an_empty_bag() {
    let known = observation();
    for invalid in [
        Observation {
            expansion_stage: None,
            ..known
        },
        Observation {
            expansion_stage: Some(4),
            ..known
        },
        Observation {
            complete_main_bag: false,
            ..known
        },
        Observation {
            complete_bag_locks: false,
            ..known
        },
        Observation {
            occupied_slots: &[9, 9],
            ..known
        },
        Observation {
            locked_slots: &[9, 9],
            ..known
        },
        Observation {
            job: 10,
            ..known
        },
        Observation {
            growth: 1,
            ..known
        },
    ] {
        assert_eq!(assess_3145_equipment_headroom(invalid), None);
    }
}
