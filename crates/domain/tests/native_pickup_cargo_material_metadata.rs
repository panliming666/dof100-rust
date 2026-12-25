use dof100_domain::native_pickup_cargo_material_metadata::*;
use dof100_domain::{ItemId, NativeBagError, NativeBagState, NativeStack};
use std::num::NonZeroU64;

fn observed(template: u32, slot: u16, quantity: u64) -> OriginalPickupCargoMaterialRowObservation {
    OriginalPickupCargoMaterialRowObservation {
        template,
        slot,
        quantity,
        expansion_extra_slots: 0,
        locked: Some(false),
        original_no_mod_rules_verified: true,
    }
}

#[test]
fn exact_original_two_material_categories_caps_and_runtime_binding() {
    for (template, source) in [
        (3221, OriginalMaterialSource::OrdinaryWorldMaterial),
        (3300, OriginalMaterialSource::OrdinaryStoryFragment),
    ] {
        let meta = OriginalPickupCargoMaterialMetadata::lookup(template).unwrap();
        assert_eq!(meta.template(), template);
        assert_eq!(meta.source(), source);
        assert_eq!(meta.category_bounds(), (121, 176));
        assert_eq!(meta.effective_no_mod_stack_cap(), i32::MAX as u64);
        assert_eq!(
            meta.binding_observation(),
            OriginalRuntimeBindingObservation::Free
        );
    }
    for other in [3030, 3220, 3222, 3299, 3301, 0, u32::MAX] {
        assert_eq!(OriginalPickupCargoMaterialMetadata::lookup(other), None);
    }
}

#[test]
fn expansion_bounds_follow_exact_ordinary_material_tab() {
    use OriginalPickupCargoMaterialObservationError as E;
    for template in [3221, 3300] {
        for (extra, last) in [(0, 152), (8, 160), (16, 168), (24, 176)] {
            let original = OriginalPickupCargoMaterialRowObservation {
                expansion_extra_slots: extra,
                ..observed(template, 121, 1)
            };
            for slot in [121, last] {
                let row = observe_original_pickup_cargo_material_row(
                    OriginalPickupCargoMaterialRowObservation { slot, ..original },
                )
                .unwrap();
                assert_eq!(row.slot(), slot);
                assert_eq!(row.expansion_extra_slots(), extra);
            }
            for slot in [3, 8, 9, 65, 120, last + 1, 177, 363, u16::MAX] {
                assert_eq!(
                    observe_original_pickup_cargo_material_row(
                        OriginalPickupCargoMaterialRowObservation { slot, ..original }
                    ),
                    Err(E::InvalidPhysicalSlot)
                );
            }
        }
        for extra in [1, 7, 25, 32, u16::MAX] {
            assert_eq!(
                observe_original_pickup_cargo_material_row(
                    OriginalPickupCargoMaterialRowObservation {
                        expansion_extra_slots: extra,
                        ..observed(template, 121, 1)
                    }
                ),
                Err(E::InvalidExpansion)
            );
        }
    }
}

#[test]
fn original_pickup_fixture_counts_and_full_effective_cap_are_preserved() {
    use OriginalPickupCargoMaterialObservationError as E;
    // Original isolated C# observed 3221 804→805 and separate 3300×10.
    // These are read-only row quantities, not a grant or cargo decision.
    for (template, quantity) in [
        (3221, 804),
        (3221, 805),
        (3300, 10),
        (3221, i32::MAX as u64),
        (3300, i32::MAX as u64),
    ] {
        let original = observed(template, 121, quantity);
        let preserved = observe_original_pickup_cargo_material_row(original).unwrap();
        assert_eq!(preserved.quantity(), quantity);
        assert!(!preserved.locked());
        let locked =
            observe_original_pickup_cargo_material_row(OriginalPickupCargoMaterialRowObservation {
                locked: Some(true),
                ..original
            })
            .unwrap();
        assert!(locked.locked());
        assert_eq!(locked.quantity(), quantity);
    }
    for template in [3221, 3300] {
        for quantity in [0, i32::MAX as u64 + 1, u64::MAX] {
            assert_eq!(
                observe_original_pickup_cargo_material_row(observed(template, 121, quantity)),
                Err(E::InvalidQuantity)
            );
        }
    }
}

#[test]
fn unknown_lock_rules_and_unrelated_rows_do_not_gain_metadata_or_native_bag_support() {
    use OriginalPickupCargoMaterialObservationError as E;
    let row = observed(3221, 121, 805);
    assert_eq!(
        observe_original_pickup_cargo_material_row(OriginalPickupCargoMaterialRowObservation {
            locked: None,
            ..row
        }),
        Err(E::UnknownLockState)
    );
    assert_eq!(
        observe_original_pickup_cargo_material_row(OriginalPickupCargoMaterialRowObservation {
            original_no_mod_rules_verified: false,
            ..row
        }),
        Err(E::UnverifiedSourceRules)
    );
    assert_eq!(
        observe_original_pickup_cargo_material_row(OriginalPickupCargoMaterialRowObservation {
            template: 3301,
            ..row
        }),
        Err(E::UnknownTemplate)
    );
    // This narrow observation module is deliberately not connected to
    // the current native bag restore or any actual mutation path.
    for template in [3221, 3300] {
        assert_eq!(
            NativeBagState::restore(
                0,
                vec![NativeStack {
                    slot: 121,
                    item: ItemId::new(template).unwrap(),
                    quantity: 1
                }],
                [],
                [],
                NonZeroU64::MIN
            ),
            Err(NativeBagError::UnsupportedItem)
        );
    }
}
