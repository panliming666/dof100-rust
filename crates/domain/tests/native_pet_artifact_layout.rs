use dof100_domain::native_pet_artifact_layout::*;

const RED_A: u32 = 2747155;
const RED_B: u32 = 2747156;
const BLUE: u32 = 2747170;

fn layout(bag: &[(usize, u32)], worn: [Option<u32>; 3]) -> SyntheticArtifactLayout {
    let mut positions = [None; 56];
    for &(index, item) in bag {
        positions[index] = Some(item);
    }
    SyntheticArtifactLayout {
        bag: positions,
        worn,
    }
}

fn equip(slot: u16, template: u32, target: WornTarget) -> SyntheticLayoutQuery {
    SyntheticLayoutQuery::BagToWorn {
        bag_slot: slot,
        template,
        target,
    }
}

fn explicit(slot: u16, expected: Option<u32>) -> WornTarget {
    WornTarget::Explicit { slot, expected }
}

fn unequip(slot: u16, template: u32, target: EmptyBagTarget) -> SyntheticLayoutQuery {
    SyntheticLayoutQuery::WornToEmptyBag {
        worn_slot: slot,
        template,
        target,
    }
}

#[test]
fn source_fixture_seven_layout_observations_without_state_mutation() {
    use ArtifactLayoutSlot::{Bag, Worn};
    let initial = layout(&[(0, RED_A), (1, RED_B), (2, BLUE)], [None; 3]);
    let before = initial.clone();
    let first =
        describe_artifact_layout_difference(&initial, equip(160, RED_A, explicit(27, None)))
            .unwrap();
    assert_eq!(
        first,
        ArtifactLayoutDifference {
            source: Bag(160),
            destination: Worn(27),
            source_before: Some(RED_A),
            destination_before: None,
            source_after: None,
            destination_after: Some(RED_A),
        }
    );
    assert_eq!(initial, before);
    let first_layout = layout(&[(1, RED_B), (2, BLUE)], [Some(RED_A), None, None]);
    assert_eq!(
        describe_artifact_layout_difference(
            &first_layout,
            equip(162, BLUE, explicit(27, Some(RED_A)))
        ),
        None
    );
    assert_eq!(
        describe_artifact_layout_difference(&first_layout, equip(161, RED_B, explicit(28, None))),
        None
    );
    let swap = describe_artifact_layout_difference(
        &first_layout,
        equip(161, RED_B, WornTarget::ExistingSameColor),
    )
    .unwrap();
    assert_eq!(
        swap,
        ArtifactLayoutDifference {
            source: Bag(161),
            destination: Worn(27),
            source_before: Some(RED_B),
            destination_before: Some(RED_A),
            source_after: Some(RED_A),
            destination_after: Some(RED_B),
        }
    );
    let swapped = layout(&[(1, RED_A), (2, BLUE)], [Some(RED_B), None, None]);
    let blue = describe_artifact_layout_difference(&swapped, equip(162, BLUE, explicit(28, None)))
        .unwrap();
    assert_eq!(
        (
            blue.source,
            blue.destination,
            blue.source_after,
            blue.destination_after
        ),
        (Bag(162), Worn(28), None, Some(BLUE))
    );
    let with_blue = layout(&[(1, RED_A)], [Some(RED_B), Some(BLUE), None]);
    let red_out = describe_artifact_layout_difference(
        &with_blue,
        unequip(27, RED_B, EmptyBagTarget::FirstEmpty),
    )
    .unwrap();
    assert_eq!(
        (
            red_out.source,
            red_out.destination,
            red_out.source_after,
            red_out.destination_after
        ),
        (Worn(27), Bag(160), None, Some(RED_B))
    );
    let final_layout = layout(&[(0, RED_B), (1, RED_A)], [None, Some(BLUE), None]);
    assert_eq!(
        describe_artifact_layout_difference(
            &final_layout,
            unequip(27, RED_B, EmptyBagTarget::FirstEmpty)
        ),
        None
    );
}

#[test]
fn closed_layout_rejects_unknown_duplicate_color_and_wrong_positions() {
    let unknown = layout(&[(0, RED_A), (1, 0)], [None; 3]);
    let query = equip(160, RED_A, explicit(27, None));
    assert_eq!(describe_artifact_layout_difference(&unknown, query), None);
    let duplicate = layout(&[(0, BLUE)], [Some(RED_A), Some(RED_B), None]);
    assert_eq!(
        describe_artifact_layout_difference(&duplicate, equip(160, BLUE, explicit(29, None))),
        None
    );
    let same_template = layout(&[(0, RED_A)], [Some(RED_A), None, None]);
    assert_eq!(
        describe_artifact_layout_difference(
            &same_template,
            equip(160, RED_A, WornTarget::ExistingSameColor)
        ),
        None
    );
    let initial = layout(&[(0, RED_A)], [None; 3]);
    for invalid in [
        equip(159, RED_A, explicit(27, None)),
        equip(216, RED_A, explicit(27, None)),
        equip(160, BLUE, explicit(27, None)),
        equip(160, RED_A, explicit(26, None)),
        equip(160, RED_A, explicit(30, None)),
        equip(160, RED_A, explicit(1027, None)),
        equip(160, RED_A, explicit(27, Some(RED_B))),
        equip(160, RED_A, WornTarget::ExistingSameColor),
    ] {
        assert_eq!(describe_artifact_layout_difference(&initial, invalid), None);
    }
}

#[test]
fn explicit_same_color_and_empty_bag_boundaries_are_not_default_color_slots() {
    let hypothetical = layout(&[(0, RED_B)], [None, None, Some(RED_A)]);
    let swap = describe_artifact_layout_difference(
        &hypothetical,
        equip(160, RED_B, explicit(29, Some(RED_A))),
    )
    .unwrap();
    assert_eq!(swap.destination, ArtifactLayoutSlot::Worn(29));
    assert_eq!(swap.source_after, Some(RED_A));
    let out = describe_artifact_layout_difference(
        &hypothetical,
        unequip(29, RED_A, EmptyBagTarget::Explicit(215)),
    )
    .unwrap();
    assert_eq!(out.destination, ArtifactLayoutSlot::Bag(215));
    assert_eq!(
        describe_artifact_layout_difference(
            &hypothetical,
            unequip(29, RED_A, EmptyBagTarget::Explicit(160))
        ),
        None
    );
    let mut full = hypothetical.clone();
    full.bag = [Some(RED_B); 56];
    assert_eq!(
        describe_artifact_layout_difference(&full, unequip(29, RED_A, EmptyBagTarget::FirstEmpty)),
        None
    );
    full.bag[55] = None;
    let last =
        describe_artifact_layout_difference(&full, unequip(29, RED_A, EmptyBagTarget::FirstEmpty))
            .unwrap();
    assert_eq!(last.destination, ArtifactLayoutSlot::Bag(215));
}
