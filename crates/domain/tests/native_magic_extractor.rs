use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::ContentStage,
    native_magic_extractor::{
        MAGIC_EXTRACTOR, MagicExtractorBagRow as Row, MagicExtractorError as E,
        MagicExtractorObservation as Observation, MagicExtractorProfession as Profession,
        MagicExtractorScope as Scope, SOURCE_SHOULDER, magic_extractor_tool_position as position,
        preflight_magic_extractor as preflight,
    },
};
use std::num::NonZeroU64;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn scope() -> Scope {
    Scope {
        realm: NativeRealmKey::new(nz(1)),
        stage: ContentStage::Level100,
        owner: AccountId::new(1).unwrap(),
        role: CharacterId::new(1).unwrap(),
        role_revision: 14,
    }
}

fn row(slot: u16, item: u32, id: u64) -> Row {
    Row {
        slot,
        item,
        count: 1,
        local_instance: Some(nz(id)),
        metadata_complete: true,
        locked: false,
        fused: false,
        no_disassembly: false,
        rental: false,
    }
}

fn rows(tool_slot: u16) -> [Row; 2] {
    [
        row(9, SOURCE_SHOULDER, 1),
        row(tool_slot, MAGIC_EXTRACTOR, 2),
    ]
}

fn observation(rows: &[Row], stage: Option<u8>) -> Observation<'_> {
    Observation {
        scope: scope(),
        complete_bag: true,
        complete_locks: true,
        original_rules_verified: true,
        expansion_stage: stage,
        profession: Profession {
            character_level: 63,
            job: 1,
            rank: 1,
            verified_current: true,
        },
        town: 40,
        area: 1,
        ready: true,
        no_active_run: true,
        confirmed_area_report: true,
        rows,
    }
}

fn request(slot: u16) -> [u8; 10] {
    let mut out = [0, 0, 0, 11, 0, 0, 0, 1, 9, 0];
    out[1..3].copy_from_slice(&slot.to_le_bytes());
    out
}

#[test]
fn actual_original_shortcut_tool_and_exact_product_description_without_mutation() {
    // Source fixture actual C# native imported test role, not a Rust role
    // obtained by playing through the profession quest or a real asset write.
    let bag = rows(3);
    let old = bag;
    let trusted = observation(&bag, Some(0));
    assert_eq!(request(3), [0, 3, 0, 11, 0, 0, 0, 1, 9, 0]);
    let result = preflight(trusted, scope(), &request(3)).unwrap();
    assert_eq!(result.scope(), scope());
    assert_eq!(result.tool(), bag[1]);
    assert_eq!(result.gear(), bag[0]);
    assert_eq!(result.observed_product(), (3227, 1));
    assert_eq!(result.observed_raw_expert_exp_range(), (0, 1));
    assert!(!result.tool_consumed());
    assert_eq!(result.gold_fee(), 0);
    assert_eq!(result.tool_durability_spent(), 0);
    assert_eq!(bag, old);
}

#[test]
fn source_shortcuts_and_unlocked_consumable_tab_boundaries_no_wrong_slot10() {
    for stage in 0..=3 {
        let end = 96 + 8 * u16::from(stage);
        for slot in 0..=121 {
            let expected = (3..=8).contains(&slot) || (65..=end).contains(&slot);
            assert_eq!(position(slot, Some(stage)).unwrap(), expected);
            if expected {
                let bag = rows(slot);
                assert!(preflight(observation(&bag, Some(stage)), scope(), &request(slot)).is_ok());
            }
        }
        let old_misplaced = rows(10);
        assert_eq!(
            preflight(
                observation(&old_misplaced, Some(stage)),
                scope(),
                &request(10)
            ),
            Err(E::IllegalToolPosition)
        );
        let locked_end = rows(end + 1);
        assert_eq!(
            preflight(
                observation(&locked_end, Some(stage)),
                scope(),
                &request(end + 1)
            ),
            Err(E::IllegalToolPosition)
        );
    }
    assert_eq!(position(3, None), Err(E::UnknownState));
    assert_eq!(position(3, Some(4)), Err(E::InvalidExpansion));
}

#[test]
fn complete_owned_bag_locks_and_profession_are_required() {
    let bag = rows(3);
    let actual = observation(&bag, Some(0));
    for unknown in [
        Observation {
            complete_bag: false,
            ..actual
        },
        Observation {
            complete_locks: false,
            ..actual
        },
        Observation {
            original_rules_verified: false,
            ..actual
        },
        Observation {
            profession: Profession {
                verified_current: false,
                ..actual.profession
            },
            ..actual
        },
        Observation {
            expansion_stage: None,
            ..actual
        },
    ] {
        assert_eq!(
            preflight(unknown, scope(), &request(3)),
            Err(E::UnknownState)
        );
    }
    for profession in [
        Profession {
            job: 0,
            ..actual.profession
        },
        Profession {
            job: 2,
            ..actual.profession
        },
        Profession {
            rank: 0,
            ..actual.profession
        },
        Profession {
            character_level: 0,
            ..actual.profession
        },
        Profession {
            rank: 12,
            ..actual.profession
        },
    ] {
        assert_eq!(
            preflight(
                Observation {
                    profession,
                    ..actual
                },
                scope(),
                &request(3)
            ),
            Err(E::WrongProfession)
        );
    }
    for gate in [
        Observation { town: 38, ..actual },
        Observation { area: 0, ..actual },
        Observation {
            ready: false,
            ..actual
        },
        Observation {
            no_active_run: false,
            ..actual
        },
        Observation {
            confirmed_area_report: false,
            ..actual
        },
    ] {
        assert_eq!(preflight(gate, scope(), &request(3)), Err(E::WrongGate));
    }
    for wrong in [
        Scope {
            realm: NativeRealmKey::new(nz(2)),
            ..scope()
        },
        Scope {
            owner: AccountId::new(2).unwrap(),
            ..scope()
        },
        Scope {
            role: CharacterId::new(2).unwrap(),
            ..scope()
        },
        Scope {
            role_revision: 15,
            ..scope()
        },
    ] {
        assert_eq!(preflight(actual, wrong, &request(3)), Err(E::WrongScope));
    }
    let lower = Scope {
        stage: ContentStage::Level95,
        ..scope()
    };
    assert_eq!(
        preflight(
            Observation {
                scope: lower,
                ..actual
            },
            lower,
            &request(3)
        ),
        Err(E::UnsupportedStage)
    );
}

#[test]
fn wrong_inputs_unknown_metadata_and_malformed_exact_request_do_not_prepare() {
    let base = rows(3);
    let template = observation(&base, Some(0));
    let mut unknown_gear = base;
    unknown_gear[0].item = 100050921;
    assert_eq!(
        preflight(observation(&unknown_gear, Some(0)), scope(), &request(3)),
        Err(E::UnsupportedGear)
    );
    let mut unknown_tool = base;
    unknown_tool[1].item = 2600483;
    assert_eq!(
        preflight(observation(&unknown_tool, Some(0)), scope(), &request(3)),
        Err(E::UnsupportedTool)
    );
    for index in 0..2 {
        let mut locked = base;
        locked[index].locked = true;
        assert_eq!(
            preflight(observation(&locked, Some(0)), scope(), &request(3)),
            Err(E::Locked)
        );
        let mut unknown = base;
        unknown[index].metadata_complete = false;
        assert_eq!(
            preflight(observation(&unknown, Some(0)), scope(), &request(3)),
            Err(E::UnknownState)
        );
        let mut missing_id = base;
        missing_id[index].local_instance = None;
        assert_eq!(
            preflight(observation(&missing_id, Some(0)), scope(), &request(3)),
            Err(E::InvalidInstance)
        );
    }
    for bad in [
        Row {
            fused: true,
            ..base[0]
        },
        Row {
            no_disassembly: true,
            ..base[0]
        },
        Row {
            rental: true,
            ..base[0]
        },
        Row {
            count: 2,
            ..base[0]
        },
    ] {
        assert_eq!(
            preflight(observation(&[bad, base[1]], Some(0)), scope(), &request(3)),
            Err(E::UnsupportedGear)
        );
    }
    assert_eq!(
        preflight(observation(&[base[0]], Some(0)), scope(), &request(3)),
        Err(E::MissingTool)
    );
    assert_eq!(
        preflight(observation(&[base[1]], Some(0)), scope(), &request(3)),
        Err(E::MissingGear)
    );
    assert_eq!(
        preflight(
            observation(&[base[0], base[1], row(3, MAGIC_EXTRACTOR, 3)], Some(0)),
            scope(),
            &request(3)
        ),
        Err(E::InvalidBag)
    );
    assert_eq!(
        preflight(
            observation(
                &[
                    base[0],
                    Row {
                        local_instance: base[0].local_instance,
                        ..base[1]
                    }
                ],
                Some(0)
            ),
            scope(),
            &request(3)
        ),
        Err(E::InvalidBag)
    );
    for bad in [
        request(u16::MAX),
        request(9),
        [1, 3, 0, 11, 0, 0, 0, 1, 9, 0],
        [0, 3, 0, 10, 0, 0, 0, 1, 9, 0],
        [0, 3, 0, 11, 0, 0, 0, 2, 9, 0],
        [0, 3, 0, 11, 0, 0, 0, 1, 10, 0],
    ] {
        assert_eq!(preflight(template, scope(), &bad), Err(E::InvalidRequest));
    }
    assert_eq!(
        preflight(template, scope(), &request(3)[..9]),
        Err(E::InvalidRequest)
    );
}
