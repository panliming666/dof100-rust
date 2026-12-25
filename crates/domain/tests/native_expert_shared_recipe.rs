use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_expert_shared_recipe::{
        EXPERT_RECIPE_2600141, Expert2600141Error as E, Expert2600141Observation,
        ExpertPlainObservedRow, preview_expert_2600141,
    },
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind as K,
        SharedMaterialRow, SharedMaterialScope,
    },
};
use std::num::NonZeroU64;

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn actor(role: u64, generation: u64) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: SharedMaterialScope {
            realm: NativeRealmKey::new(nz(1)),
            owner: AccountId::new(1).unwrap(),
            revision: 8,
        },
        role: CharacterId::new(role).unwrap(),
        role_revision: 31,
        selection_generation: nz(generation),
    }
}

fn balances(scope: SharedMaterialScope, dark_cube: u32) -> SharedMaterialBalances {
    SharedMaterialBalances::restore_complete(
        scope,
        &K::ALL.map(|kind| SharedMaterialRow {
            item: kind.item(),
            quantity: u64::from(if kind == K::Cube3033 { dark_cube } else { 7 }),
        }),
    )
    .unwrap()
}

const ROWS: [ExpertPlainObservedRow; 2] = [
    ExpertPlainObservedRow {
        slot: 233,
        item: 2610030,
        quantity: 3,
        locked: false,
        plain_metadata_verified: true,
    },
    ExpertPlainObservedRow {
        slot: 234,
        item: 2610034,
        quantity: 7,
        locked: false,
        plain_metadata_verified: true,
    },
];
const RECIPES: [u32; 2] = [EXPERT_RECIPE_2600141, 10015129];

fn observed<'a>(actor: SharedMaterialActorScope) -> Expert2600141Observation<'a> {
    Expert2600141Observation {
        actor,
        current_owner_verified: true,
        town_phase: true,
        character_level: 63,
        expert_job: 1,
        expert_rank: 1,
        expert_exp: 0,
        machine_rank: 1,
        durability: 300,
        learned_recipes: &RECIPES,
        ordinary_bag_complete: true,
        ordinary_rows: &ROWS,
        fixed_plain_rows_verified: true,
        fixed_lock_evidence_complete: true,
        dark_cube_unlocked: true,
        gold: 1000,
    }
}

fn request() -> [u8; 8] {
    let mut body = [0; 8];
    body[..4].copy_from_slice(&EXPERT_RECIPE_2600141.to_le_bytes());
    body[4..6].copy_from_slice(&1u16.to_le_bytes());
    body[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
    body
}

#[test]
fn source_tested_recipe_exact_shared_cost_and_ordinary_expected_counts() {
    let a = actor(2, 7);
    let actual = balances(a.account, 100);
    let preview = preview_expert_2600141(&actual, a, observed(a), &request()).unwrap();
    assert_eq!(preview.actor(), a);
    assert_eq!(preview.dark_cube_cost(), (K::Cube3033, 363, 10));
    assert_eq!(
        (
            preview.dark_cube_before(),
            preview.dark_cube_expected_after()
        ),
        (100, 90)
    );
    assert_eq!(preview.ordinary_input_change(), (233, 2610030, 3, 2));
    assert_eq!(preview.ordinary_product_change(), (234, 2610034, 7, 8));
    assert_eq!(preview.allowed_expert_gain(), (0, 1));
    assert_eq!(preview.unchanged_rank_and_durability(), (1, 300));
    assert_eq!(preview.unchanged_gold(), 1000);
    // Read-only preview, one existing account pool, no write or credit.
    assert_eq!(actual, balances(a.account, 100));

    let sibling = actor(3, 8);
    let second = preview_expert_2600141(&actual, sibling, observed(sibling), &request()).unwrap();
    assert_eq!(second.dark_cube_before(), 100);
    assert_eq!(second.actor(), sibling);
    assert_eq!(actual.scope().revision, 8);
}

#[test]
fn fixed_legal_balance_required_and_misplaced_or_unknown_rows_rejected() {
    let a = actor(2, 7);
    let enough = balances(a.account, 10);
    let result = preview_expert_2600141(&enough, a, observed(a), &request()).unwrap();
    assert_eq!(result.dark_cube_expected_after(), 0);
    for amount in [0, 9] {
        let pool = balances(a.account, amount);
        assert_eq!(
            preview_expert_2600141(&pool, a, observed(a), &request()),
            Err(E::InsufficientDarkCube)
        );
    }
    let misplaced = ExpertPlainObservedRow {
        slot: 10,
        item: 3033,
        quantity: 100,
        locked: false,
        plain_metadata_verified: true,
    };
    let bad = [ROWS[0], ROWS[1], misplaced];
    let mut o = observed(a);
    o.ordinary_rows = &bad;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::UnsupportedOrdinaryLayout)
    );
    let duplicate = [ROWS[0], ROWS[0]];
    o.ordinary_rows = &duplicate;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::UnsupportedOrdinaryLayout)
    );
    let not_observed = [
        ROWS[0],
        ExpertPlainObservedRow {
            quantity: 8,
            ..ROWS[1]
        },
    ];
    o.ordinary_rows = &not_observed;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::UnsupportedOrdinaryLayout)
    );
    o = observed(a);
    o.fixed_plain_rows_verified = false;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::UnknownObservation)
    );
    o = observed(a);
    o.fixed_lock_evidence_complete = false;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::UnknownObservation)
    );
    o = observed(a);
    o.dark_cube_unlocked = false;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::Locked)
    );
    let locked = [
        ExpertPlainObservedRow {
            locked: true,
            ..ROWS[0]
        },
        ROWS[1],
    ];
    o = observed(a);
    o.ordinary_rows = &locked;
    assert_eq!(
        preview_expert_2600141(&enough, a, o, &request()),
        Err(E::Locked)
    );
}

#[test]
fn unsupported_role_request_and_stale_account_never_offer_a_cost_preview() {
    let a = actor(2, 7);
    let pool = balances(a.account, 100);
    let mut wrong = observed(a);
    wrong.actor = actor(3, 8);
    assert_eq!(
        preview_expert_2600141(&pool, a, wrong, &request()),
        Err(E::WrongScope)
    );
    let stale = balances(
        SharedMaterialScope {
            revision: 9,
            ..a.account
        },
        100,
    );
    assert_eq!(
        preview_expert_2600141(&stale, a, observed(a), &request()),
        Err(E::WrongScope)
    );
    let foreign = balances(
        SharedMaterialScope {
            owner: AccountId::new(2).unwrap(),
            ..a.account
        },
        100,
    );
    assert_eq!(
        preview_expert_2600141(&foreign, a, observed(a), &request()),
        Err(E::WrongScope)
    );
    wrong = observed(a);
    wrong.learned_recipes = &[];
    assert_eq!(
        preview_expert_2600141(&pool, a, wrong, &request()),
        Err(E::UnsupportedRole)
    );
    wrong = observed(a);
    wrong.expert_rank = 2;
    assert_eq!(
        preview_expert_2600141(&pool, a, wrong, &request()),
        Err(E::UnsupportedRole)
    );
    wrong = observed(a);
    wrong.town_phase = false;
    assert_eq!(
        preview_expert_2600141(&pool, a, wrong, &request()),
        Err(E::UnsupportedRole)
    );
    let mut body = request();
    body[4] = 2;
    assert_eq!(
        preview_expert_2600141(&pool, a, observed(a), &body),
        Err(E::UnsupportedRequest)
    );
    body = request();
    body[6] = 0;
    assert_eq!(
        preview_expert_2600141(&pool, a, observed(a), &body),
        Err(E::UnsupportedRequest)
    );
    body = request();
    body[0] ^= 1;
    assert_eq!(
        preview_expert_2600141(&pool, a, observed(a), &body),
        Err(E::UnsupportedRequest)
    );
    assert_eq!(
        preview_expert_2600141(&pool, a, observed(a), &[0]),
        Err(E::UnsupportedRequest)
    );
    assert_eq!(pool, balances(a.account, 100));
}
