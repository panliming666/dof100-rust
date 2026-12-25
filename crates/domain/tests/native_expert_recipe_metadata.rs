use dof100_domain::{
    native_expert_recipe_metadata::{
        OriginalExpertRecipeMetadata, original_expert_recipe_catalog,
        original_expert_recipe_metadata,
    },
    native_expert_shared_recipe::EXPERT_RECIPE_2600141,
    native_extractor_metadata::original_extractor_recipes,
};

fn fingerprint(words: impl IntoIterator<Item = u32>) -> u64 {
    words
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn original_ordinary_recipe_closed_catalogue_and_fingerprint() {
    let rows = original_expert_recipe_catalog();
    assert_eq!(rows.len(), 117);
    assert!(rows.windows(2).all(|p| p[0].recipe < p[1].recipe));
    assert_eq!(
        fingerprint(rows.iter().flat_map(|r| {
            [
                r.recipe,
                r.profession,
                r.rank,
                r.product,
                r.count,
                r.inputs.len() as u32,
            ]
            .into_iter()
            .chain(r.inputs.iter().flat_map(|&(item, count)| [item, count]))
        })),
        0x7656ec071996440b
    );
    let mut profession_counts = [0; 5];
    let mut output_counts = [0; 2];
    for &row in rows {
        profession_counts[row.profession as usize] += 1;
        match row.count {
            1 => output_counts[0] += 1,
            10 => output_counts[1] += 1,
            _ => panic!("unexpected original count"),
        }
        assert_eq!(original_expert_recipe_metadata(row.recipe), Some(row));
        assert_ne!(row.recipe, EXPERT_RECIPE_2600141);
        assert!(
            !original_extractor_recipes()
                .iter()
                .any(|r| r.recipe == row.recipe)
        );
    }
    assert_eq!(profession_counts, [0, 4, 66, 0, 47]);
    assert_eq!(output_counts, [105, 12]);
}

#[test]
fn actual_source_recipe_cost_order_and_product_quantities() {
    let expected = [
        OriginalExpertRecipeMetadata {
            recipe: 2600142,
            profession: 1,
            rank: 1,
            product: 2610035,
            count: 1,
            inputs: &[(3034, 10), (2610030, 1)],
        },
        OriginalExpertRecipeMetadata {
            recipe: 2600082,
            profession: 2,
            rank: 7,
            product: 2600028,
            count: 1,
            inputs: &[(2610024, 20), (2610038, 3), (10015515, 2), (3262, 3)],
        },
        OriginalExpertRecipeMetadata {
            recipe: 2600401,
            profession: 2,
            rank: 9,
            product: 3033,
            count: 10,
            inputs: &[(3035, 10), (3302, 1)],
        },
        OriginalExpertRecipeMetadata {
            recipe: 10320419,
            profession: 2,
            rank: 11,
            product: 10320043,
            count: 1,
            inputs: &[(2610024, 25), (3037, 100), (2610027, 20), (3167, 20)],
        },
        OriginalExpertRecipeMetadata {
            recipe: 10015715,
            profession: 4,
            rank: 11,
            product: 10015717,
            count: 1,
            inputs: &[(2610048, 15), (2610047, 1), (3262, 5)],
        },
    ];
    for row in expected {
        assert_eq!(original_expert_recipe_metadata(row.recipe), Some(row));
    }
}

#[test]
fn unrelated_special_auto_and_previous_recipes_never_gain_default_formula() {
    for recipe in [
        0,
        1,
        2600141,
        2600512,
        2600653,
        2600639,
        2600652,
        10002594,
        10002595,
        10002596,
        10015129,
        10159564,
        10015151,
        u32::MAX,
    ] {
        assert_eq!(original_expert_recipe_metadata(recipe), None);
    }
}
