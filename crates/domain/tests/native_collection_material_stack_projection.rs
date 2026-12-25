//! Original quest156 ordinary material observations. No quest eligibility,
//! account material authority, inventory movement, reward, or mutation.
use dof100_domain::{
    AccountId, CharacterId, ItemId, NativeBagError, NativeBagState, NativeStack,
    native_collection_quests::{
        CollectionBag, CollectionProjectionScope, CollectionStack, collection_remaining, definition,
    },
    roger_material_stack_limit,
};
use std::num::NonZeroU64;

const QUEST: u16 = 156;

fn stack(slot: u16, template: u64, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: ItemId::new(template).unwrap(),
        quantity,
    }
}

fn observe(stacks: Vec<NativeStack>, locked: &[u16]) -> NativeBagState {
    NativeBagState::restore(
        0,
        stacks,
        locked.iter().copied(),
        [],
        NonZeroU64::MIN,
    )
    .unwrap()
}

// Compose the actual legal physical stack observation with the original
// collection remaining-mask function. Fixed shared crystal objectives are
// deliberately excluded (no role mirror and no fictional account balance).
fn remaining(bag: &NativeBagState) -> u32 {
    let stacks: Vec<_> = bag
        .stacks()
        .iter()
        .map(|row| CollectionStack {
            slot: row.slot,
            item: row.item,
            quantity: row.quantity,
            locked: bag.locked_slots().any(|slot| slot == row.slot),
        })
        .collect();
    collection_remaining(
        QUEST,
        CollectionBag {
            account: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            revision: 3,
            gold: 0,
            stacks: &stacks,
        },
        CollectionProjectionScope {
            // Source test explicitly selects only the ordinary collection
            // evaluator; no permission or actual accepted quest is inferred.
            collection_owner_verified: true,
            prerequisites_met: false,
        },
    )
    .unwrap()
}

#[test]
fn original_ordinary_material_requirements_and_legal_split_are_invariant() {
    assert_eq!(
        definition(QUEST).unwrap().requirements,
        &[(3034, 1000), (3035, 1000), (3155, 100), (3150, 100)]
    );
    for material in [3155, 3150] {
        assert_eq!(roger_material_stack_limit(material), Some(i32::MAX as u64));
    }
    let before = observe(vec![stack(121, 3155, 100), stack(122, 3150, 100)], &[]);
    let split = observe(
        vec![
            stack(121, 3155, 40),
            stack(130, 3155, 60),
            stack(122, 3150, 20),
            stack(132, 3150, 80),
        ],
        &[],
    );
    let rearranged = observe(
        vec![
            stack(151, 3150, 80),
            stack(128, 3155, 40),
            stack(121, 3150, 20),
            stack(150, 3155, 60),
        ],
        &[],
    );
    for observed in [&before, &split, &rearranged] {
        let immutable_snapshot = (*observed).clone();
        // The first two fixed shared objectives are still missing; the
        // legal ordinary material rows satisfy exactly the last two bits.
        assert_eq!(remaining(observed), 0b0011);
        assert_eq!(observed, &immutable_snapshot);
    }
}

#[test]
fn locking_part_of_a_split_changes_only_the_matching_objective() {
    let rows = vec![
        stack(121, 3155, 40),
        stack(130, 3155, 60),
        stack(122, 3150, 20),
        stack(132, 3150, 80),
        stack(152, 3155, 1000),
        // The unrelated legal ordinary production material cannot help.
        stack(151, 3151, 1000),
    ];
    let extra_locked = observe(rows.clone(), &[152]);
    assert_eq!(remaining(&extra_locked), 0b0011);
    let partial_3155_locked = observe(rows.clone(), &[152, 130]);
    assert_eq!(remaining(&partial_3155_locked), 0b0111);
    let partial_3150_locked = observe(rows.clone(), &[152, 132]);
    assert_eq!(remaining(&partial_3150_locked), 0b1011);
    let both_locked = observe(rows, &[152, 130, 132]);
    assert_eq!(remaining(&both_locked), 0b1111);
}

#[test]
fn one_short_is_missing_even_when_multiple_physical_stacks_are_present() {
    let one_short = observe(
        vec![
            stack(121, 3155, 40),
            stack(130, 3155, 59),
            stack(122, 3150, 20),
            stack(132, 3150, 80),
        ],
        &[],
    );
    assert_eq!(remaining(&one_short), 0b0111);
    let other_short = observe(
        vec![
            stack(121, 3155, 40),
            stack(130, 3155, 60),
            stack(122, 3150, 20),
            stack(132, 3150, 79),
        ],
        &[],
    );
    assert_eq!(remaining(&other_short), 0b1011);
}

#[test]
fn incompatible_or_duplicate_native_slots_are_not_projection_inputs() {
    for (rows, expected) in [
        (vec![stack(65, 3155, 100)], NativeBagError::InvalidSlot),
        (vec![stack(153, 3150, 100)], NativeBagError::InvalidSlot),
        (
            vec![stack(121, 3155, 60), stack(121, 3155, 40)],
            NativeBagError::DuplicateSlot,
        ),
    ] {
        assert_eq!(
            NativeBagState::restore(0, rows, [], [], NonZeroU64::MIN),
            Err(expected)
        );
    }
}
