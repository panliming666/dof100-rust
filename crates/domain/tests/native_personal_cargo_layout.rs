// Independent original four-template fixture; keep production sort helpers private.
const NATIVE_SORT_MERGE_MATERIALS: [u32; 4] = [2680313, 2680314, 2680328, 2680329];
use dof100_domain::native_personal_cargo_layout::*;
use std::collections::BTreeMap;

use SyntheticCargoPosition as P;

fn row(template: u32, quantity: u64) -> P {
    P::PlainTriple(SyntheticPlainMaterial { template, quantity })
}

fn totals(positions: &[P]) -> BTreeMap<u32, u64> {
    let mut result = BTreeMap::new();
    for position in positions {
        if let P::PlainTriple(item) = position {
            *result.entry(item.template).or_default() += item.quantity;
        }
    }
    result
}

#[test]
fn original_personal_sort_quantity_and_stable_source_order_comparison() {
    let item = 2680313;
    // Source test quantity vectors: 6+24 ->30; a cap1000 remainder vector.
    let initial = [
        P::ExplicitEmpty,
        row(item, 6),
        P::ExplicitEmpty,
        row(item, 24),
    ];
    let comparison = compare_synthetic_personal_cargo(&initial, 0).unwrap();
    assert_eq!(comparison.before, initial);
    assert_eq!(
        comparison.ordered,
        [
            row(item, 30),
            P::ExplicitEmpty,
            P::ExplicitEmpty,
            P::ExplicitEmpty
        ]
    );
    assert!(comparison.has_difference);
    assert_eq!(totals(&comparison.before), totals(&comparison.ordered));
    let partial = [row(item, 998), row(item, 5), P::ExplicitEmpty];
    let comparison = compare_synthetic_personal_cargo(&partial, 0).unwrap();
    assert_eq!(
        comparison.ordered,
        [row(item, 1000), row(item, 3), P::ExplicitEmpty]
    );
    assert_eq!(totals(&comparison.before), totals(&comparison.ordered));
}

#[test]
fn only_four_templates_multiple_groups_holes_and_no_difference() {
    let mut initial = vec![P::ExplicitEmpty];
    for template in NATIVE_SORT_MERGE_MATERIALS.into_iter().rev() {
        initial.extend([row(template, 999), row(template, 2), P::ExplicitEmpty]);
    }
    let comparison = compare_synthetic_personal_cargo(&initial, 0).unwrap();
    assert_eq!(comparison.before, initial);
    assert_eq!(totals(&comparison.before), totals(&comparison.ordered));
    let expected: Vec<_> = NATIVE_SORT_MERGE_MATERIALS
        .into_iter()
        .flat_map(|template| [row(template, 1000), row(template, 1)])
        .collect();
    assert_eq!(&comparison.ordered[..8], expected.as_slice());
    assert!(
        comparison.ordered[8..]
            .iter()
            .all(|p| *p == P::ExplicitEmpty)
    );
    let again = compare_synthetic_personal_cargo(&comparison.ordered, 0).unwrap();
    assert!(!again.has_difference);
    assert_eq!(again.before, again.ordered);
}

#[test]
fn incomplete_protected_locked_unknown_or_invalid_quantities_fail_closed() {
    let valid = row(2680313, 5);
    for other in [
        P::Unknown,
        P::Locked,
        P::Protected,
        row(2680313, 0),
        row(2680313, 1001),
        row(2680313, u64::MAX),
        row(101011020, 1),
        row(3037, 1),
    ] {
        let input = [valid, other, row(2680313, 8)];
        assert_eq!(compare_synthetic_personal_cargo(&input, 0), None);
    }
    assert_eq!(compare_synthetic_personal_cargo(&[valid], 1), None);
    assert_eq!(compare_synthetic_personal_cargo(&[], 0), None);
}
