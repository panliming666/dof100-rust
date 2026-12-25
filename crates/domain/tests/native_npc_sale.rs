use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::ContentStage,
    native_npc_sale::{
        NATIVE_SALE_GEAR, NATIVE_SALE_GOLD_MAX, NATIVE_SALE_MATERIAL, NpcSaleBagRow as Row,
        NpcSaleError as E, NpcSaleObservation as Observation, NpcSaleScope as Scope,
        preflight_native_npc_sale as preflight,
    },
    native_starter_equipment::starter_equipment_metadata,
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
        role_revision: 3,
    }
}

fn gear() -> Row {
    Row {
        slot: 9,
        item: NATIVE_SALE_GEAR,
        count: 1,
        local_instance: Some(nz(1)),
        metadata_complete: true,
        locked: false,
        fused: false,
        protected: false,
        durability: Some(20),
    }
}

fn material() -> Row {
    Row {
        slot: 121,
        item: NATIVE_SALE_MATERIAL,
        count: 5,
        local_instance: None,
        metadata_complete: true,
        locked: false,
        fused: false,
        protected: false,
        durability: None,
    }
}

fn observation(rows: &[Row], gold: u32) -> Observation<'_> {
    Observation {
        scope: scope(),
        original_rules_verified: true,
        complete_bag: true,
        complete_locks: true,
        gold: Some(gold),
        town: 38,
        area: 0,
        ready: true,
        no_active_run: true,
        rows,
    }
}

fn body(lines: &[(u16, u32)], checksum_plus_one: bool) -> Vec<u8> {
    let mut bytes = vec![1, 0, 0, 0, 2, 0, 0, 0, lines.len() as u8];
    for &(slot, amount) in lines {
        bytes.push(0);
        bytes.extend_from_slice(&slot.to_le_bytes());
        bytes.extend_from_slice(&amount.to_le_bytes());
        let check = u32::from(slot)
            .wrapping_add(amount)
            .wrapping_mul(2)
            .wrapping_add(u32::from(checksum_plus_one));
        bytes.extend_from_slice(&check.to_le_bytes());
    }
    bytes
}

#[test]
fn exact_actual_single_gear_and_bulk_material_quotes_preserve_original_observations() {
    let metadata = starter_equipment_metadata(NATIVE_SALE_GEAR).unwrap();
    assert_eq!((metadata.sell_price, metadata.max_durability), (115, 45));
    let row = gear();
    let bag = [row];
    let quote = preflight(observation(&bag, 100_000), scope(), &body(&[(9, 1)], false)).unwrap();
    assert_eq!(quote.scope(), scope());
    assert_eq!(
        (
            quote.gold_before(),
            quote.total(),
            quote.gold_after_candidate()
        ),
        (100_000, 115, 100_115)
    );
    assert_eq!(quote.lines().len(), 1);
    assert_eq!(quote.lines()[0].row, row);
    assert_eq!(
        (
            quote.lines()[0].quantity,
            quote.lines()[0].unit_price,
            quote.lines()[0].remaining
        ),
        (1, 115, 0)
    );
    assert!(quote.lines()[0].remove_equipment_metadata);
    assert_eq!(bag[0].durability, Some(20));
    let stack = material();
    let bag = [stack];
    let quote = preflight(
        observation(&bag, 100_000),
        scope(),
        &body(&[(121, 3)], false),
    )
    .unwrap();
    assert_eq!((quote.total(), quote.gold_after_candidate()), (6, 100_006));
    assert_eq!(quote.lines()[0].row, stack);
    assert_eq!(
        (quote.lines()[0].quantity, quote.lines()[0].remaining),
        (3, 2)
    );
    assert!(!quote.lines()[0].remove_equipment_metadata);
    assert_eq!(bag[0].count, 5);
}

#[test]
fn old_ambiguous_gear_count_and_mixed_batch_fail_without_partial_quote() {
    let old_gear = Row { count: 2, ..gear() };
    let bag = [old_gear, material()];
    let observed = observation(&bag, 100_000);
    for lines in [
        &[(9, 1)][..],
        &[(121, 3), (9, 1)][..],
        &[(9, 1), (121, 3)][..],
    ] {
        assert_eq!(
            preflight(observed, scope(), &body(lines, false)),
            Err(E::InvalidQuantity)
        );
    }
    assert_eq!(bag[0].count, 2);
    assert_eq!(bag[0].durability, Some(20));
    assert_eq!(bag[1].count, 5);
    let good = [gear(), material()];
    for lines in [[(121, 3), (9, 1)], [(9, 1), (121, 3)]] {
        let quote = preflight(observation(&good, 100_000), scope(), &body(&lines, false)).unwrap();
        assert_eq!(quote.total(), 121);
        assert_eq!(quote.lines().len(), 2);
        assert_eq!(quote.lines()[0].row.slot, lines[0].0);
        assert_eq!(quote.lines()[1].row.slot, lines[1].0);
    }
}

#[test]
fn exact_signed_gold_cap_quantity_and_whole_batch_overflow() {
    let bag = [gear(), material()];
    let max = NATIVE_SALE_GOLD_MAX;
    let exact = preflight(
        observation(&bag, max - 121),
        scope(),
        &body(&[(121, 3), (9, 1)], false),
    )
    .unwrap();
    assert_eq!(exact.gold_after_candidate(), max);
    for lines in [[(121, 3), (9, 1)], [(9, 1), (121, 3)]] {
        assert_eq!(
            preflight(observation(&bag, max - 120), scope(), &body(&lines, false)),
            Err(E::GoldOverflow)
        );
    }
    assert_eq!(
        preflight(observation(&bag, max + 1), scope(), &body(&[(9, 1)], false)),
        Err(E::GoldOverflow)
    );
    assert_eq!(
        preflight(observation(&bag, 0), scope(), &body(&[(121, 6)], false)),
        Err(E::InvalidQuantity)
    );
    let huge = [Row {
        count: i32::MAX as u32,
        ..material()
    }];
    assert_eq!(
        preflight(
            observation(&huge, 0),
            scope(),
            &body(&[(121, i32::MAX as u32)], false)
        ),
        Err(E::GoldOverflow)
    );
}

#[test]
fn exact_original_request_checksum_duplicate_and_protected_metadata_rejection() {
    let bag = [gear(), material()];
    let actual = observation(&bag, 100_000);
    // Source original checksum accepts the normal value or exactly +1.
    assert!(preflight(actual, scope(), &body(&[(9, 1)], true)).is_ok());
    for at in [0, 4, 8, 9, 10, 12, 16] {
        let mut bad = body(&[(9, 1)], false);
        bad[at] ^= 0x80;
        assert!(preflight(actual, scope(), &bad).is_err());
    }
    assert_eq!(
        preflight(actual, scope(), &body(&[], false)),
        Err(E::InvalidRequest)
    );
    assert_eq!(
        preflight(actual, scope(), &body(&[(9, 1), (9, 1)], false)),
        Err(E::InvalidRequest)
    );
    assert_eq!(
        preflight(actual, scope(), &body(&[(9, 0)], false)),
        Err(E::InvalidRequest)
    );
    assert_eq!(
        preflight(actual, scope(), &body(&[(121, 3)], false)[..19]),
        Err(E::InvalidRequest)
    );
    let bads = [
        Row {
            locked: true,
            ..gear()
        },
        Row {
            fused: true,
            ..gear()
        },
        Row {
            protected: true,
            ..gear()
        },
        Row {
            metadata_complete: false,
            ..gear()
        },
        Row {
            local_instance: None,
            ..gear()
        },
        Row {
            item: 100050921,
            ..gear()
        },
        Row {
            durability: Some(46),
            ..gear()
        },
    ];
    for (bad, error) in bads.into_iter().zip([
        E::Locked,
        E::UnsupportedRow,
        E::UnsupportedRow,
        E::UnknownState,
        E::InvalidInstance,
        E::UnsupportedRow,
        E::UnsupportedRow,
    ]) {
        assert_eq!(
            preflight(
                observation(&[bad, material()], 100_000),
                scope(),
                &body(&[(121, 3), (9, 1)], false)
            ),
            Err(error)
        );
    }
    for (slot, item) in [(363, 3033), (177, 10165055), (121, 3033)] {
        let protected = Row {
            slot,
            item,
            protected: true,
            ..material()
        };
        assert_eq!(
            preflight(
                observation(&[protected], 100_000),
                scope(),
                &body(&[(slot, 1)], false)
            ),
            Err(E::UnsupportedRow)
        );
    }
    assert_eq!(
        preflight(
            observation(&[gear(), gear()], 100_000),
            scope(),
            &body(&[(9, 1)], false)
        ),
        Err(E::InvalidBag)
    );
}

#[test]
fn current_scope_and_complete_original_state_required() {
    let bag = [gear(), material()];
    let actual = observation(&bag, 100_000);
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
            role_revision: 4,
            ..scope()
        },
    ] {
        assert_eq!(
            preflight(actual, wrong, &body(&[(9, 1)], false)),
            Err(E::WrongScope)
        );
    }
    let other_stage = Scope {
        stage: ContentStage::Level95,
        ..scope()
    };
    assert_eq!(
        preflight(
            Observation {
                scope: other_stage,
                ..actual
            },
            other_stage,
            &body(&[(9, 1)], false)
        ),
        Err(E::UnsupportedStage)
    );
    for partial in [
        Observation {
            original_rules_verified: false,
            ..actual
        },
        Observation {
            complete_bag: false,
            ..actual
        },
        Observation {
            complete_locks: false,
            ..actual
        },
        Observation {
            gold: None,
            ..actual
        },
    ] {
        assert_eq!(
            preflight(partial, scope(), &body(&[(9, 1)], false)),
            Err(E::UnknownState)
        );
    }
    for wrong in [
        Observation { town: 40, ..actual },
        Observation { area: 1, ..actual },
        Observation {
            ready: false,
            ..actual
        },
        Observation {
            no_active_run: false,
            ..actual
        },
    ] {
        assert_eq!(
            preflight(wrong, scope(), &body(&[(9, 1)], false)),
            Err(E::WrongGate)
        );
    }
}
