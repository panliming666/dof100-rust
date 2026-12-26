use dof100_domain::native_medal_metadata::{
    MEDAL_GEM_ATTRIBUTE_LIMIT, MEDAL_GEM_OBSERVATION_LIMIT, ObservedMedalGem,
    ObservedMedalGemFameSubtotal, PreclassifiedMedalAttributes, observed_medal_gem_fame_subtotal,
};

use PreclassifiedMedalAttributes::{Compatible, Incompatible, Unknown};

fn gem(
    occupancy_marker: i32,
    attributes: PreclassifiedMedalAttributes<'_>,
) -> ObservedMedalGem<'_> {
    ObservedMedalGem {
        occupancy_marker,
        attributes,
    }
}

fn result(subtotal: u32, missing: bool) -> Option<ObservedMedalGemFameSubtotal> {
    Some(ObservedMedalGemFameSubtotal { subtotal, missing })
}

#[test]
fn empty_markers_ignore_classification_and_preserve_initial_missing() {
    let observations = [
        gem(0, Unknown),
        gem(-1, Incompatible),
        gem(i32::MIN, Unknown),
    ];
    assert_eq!(
        observed_medal_gem_fame_subtotal(&observations, false),
        result(0, false)
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&observations, true),
        result(0, true)
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&[], false),
        result(0, false)
    );
}

#[test]
fn rejected_overlap_does_not_pollute_later_accepted_attributes() {
    let observations = [
        gem(1, Compatible(&["A", "B"])),
        gem(2, Compatible(&["B", "C"])),
        gem(3, Compatible(&["C"])),
        gem(4, Compatible(&["a"])),
        gem(5, Incompatible),
        gem(6, Unknown),
        gem(7, Compatible(&["D"])),
        gem(8, Compatible(&["A"])),
    ];
    assert_eq!(
        observed_medal_gem_fame_subtotal(&observations, false),
        result(80, true)
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&observations, true),
        result(80, true)
    );
}

#[test]
fn duplicates_within_one_accepted_entry_and_empty_compatible_entries() {
    let observations = [
        gem(1, Compatible(&["X", "X"])),
        gem(2, Compatible(&[])),
        gem(3, Compatible(&[])),
    ];
    assert_eq!(
        observed_medal_gem_fame_subtotal(&observations, false),
        result(60, false)
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&observations, true),
        result(60, true)
    );
    let duplicate = [observations[0], gem(4, Compatible(&["X"]))];
    assert_eq!(
        observed_medal_gem_fame_subtotal(&duplicate, false),
        result(20, true)
    );
}

#[test]
fn finite_tool_bounds_do_not_infer_gameplay_socket_limits() {
    let blank = gem(1, Compatible(&[]));
    assert_eq!(
        observed_medal_gem_fame_subtotal(&[blank; MEDAL_GEM_OBSERVATION_LIMIT], false),
        result(1280, false)
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&[blank; MEDAL_GEM_OBSERVATION_LIMIT + 1], false),
        None
    );
    let exact = ["A"; MEDAL_GEM_ATTRIBUTE_LIMIT];
    let too_many = ["A"; MEDAL_GEM_ATTRIBUTE_LIMIT + 1];
    assert_eq!(
        observed_medal_gem_fame_subtotal(&[gem(1, Compatible(&exact))], false),
        result(20, false)
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&[gem(1, Compatible(&too_many))], false),
        None
    );
    assert_eq!(
        observed_medal_gem_fame_subtotal(&[gem(0, Compatible(&too_many))], false),
        result(0, false)
    );
}
