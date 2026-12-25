use dof100_domain::native_extractor_metadata::{
    OriginalExtractorRate, original_extractor_rate, original_extractor_rates,
    original_extractor_recipe, original_extractor_recipes, original_extractor_tool,
    original_extractor_tools,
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
fn all_three_source_tables_are_complete_and_ordered() {
    let tools: Vec<_> = original_extractor_tools().collect();
    let rates: Vec<_> = original_extractor_rates().collect();
    let recipes = original_extractor_recipes();
    assert_eq!((tools.len(), rates.len(), recipes.len()), (18, 108, 18));
    assert!(tools.windows(2).all(|p| p[0].template < p[1].template));
    assert!(
        rates
            .windows(2)
            .all(|p| (p[0].tool, p[0].rarity) < (p[1].tool, p[1].rarity))
    );
    assert!(recipes.windows(2).all(|p| p[0].recipe < p[1].recipe));
    assert_eq!(
        fingerprint(tools.iter().flat_map(|r| [
            r.template,
            r.profession,
            r.min_level,
            r.rank,
            r.min_exp_raw,
            r.max_exp_raw
        ])),
        0xb54f53c4725865ea
    );
    assert_eq!(
        fingerprint(
            rates
                .iter()
                .flat_map(|r| [r.tool, r.rarity, r.product, r.scale_per_10000])
        ),
        0xf4827d1e428caf19
    );
    assert_eq!(
        fingerprint(recipes.iter().flat_map(|r| {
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
        0xda0ab5f85ce556ee
    );
    for tool in tools {
        assert_eq!(original_extractor_tool(tool.template), Some(tool));
        let matching: Vec<_> = recipes
            .iter()
            .filter(|r| r.product == tool.template)
            .collect();
        assert_eq!(matching.len(), 1);
        assert_eq!(matching[0].profession, tool.profession);
        assert_eq!(matching[0].rank, tool.rank);
        for rarity in [0, 1, 2, 3, 5, 6] {
            assert!(original_extractor_rate(tool.template, rarity).is_some());
        }
        for rarity in [4, 7, 8, u32::MAX] {
            assert_eq!(original_extractor_rate(tool.template, rarity), None);
        }
    }
    for rate in rates {
        assert_eq!(original_extractor_rate(rate.tool, rate.rarity), Some(rate));
    }
    for &recipe in recipes {
        assert_eq!(original_extractor_recipe(recipe.recipe), Some(recipe));
    }
}

#[test]
fn original_decimal_scale_keeps_precise_value_and_rarity_specific_product() {
    for (tool, rarity, product, scale_per_10000) in [
        (2600482, 0, 3227, 110),
        (2600483, 1, 3227, 345),
        (2600485, 0, 3227, 375),
        (2600550, 3, 3227, 2600),
        (2600550, 6, 3227, 1950),
        (2600547, 5, 2610024, 1500),
        (2600474, 0, 2610042, 100),
        (2600474, 3, 2610048, 100),
        (2600474, 6, 3262, 650),
    ] {
        assert_eq!(
            original_extractor_rate(tool, rarity),
            Some(OriginalExtractorRate {
                tool,
                rarity,
                product,
                scale_per_10000
            })
        );
    }
}

#[test]
fn recipe_inputs_keep_original_order_and_exact_tool_identity() {
    let r = original_extractor_recipe(2600620).unwrap();
    assert_eq!(
        (r.profession, r.rank, r.product, r.count),
        (4, 11, 2600549, 1)
    );
    assert_eq!(r.inputs, &[(2600478, 1), (3035, 200), (3037, 800)]);
    let r = original_extractor_recipe(2600512).unwrap();
    assert_eq!(
        (r.profession, r.rank, r.product, r.count),
        (1, 1, 2600482, 1)
    );
    assert_eq!(r.inputs, &[(3167, 10), (3037, 300)]);
}

#[test]
fn unknown_or_outside_scope_is_not_a_default_tool_rate_or_recipe() {
    for item in [0, 2600487, 2600141, u32::MAX] {
        assert_eq!(original_extractor_tool(item), None);
        assert_eq!(original_extractor_rate(item, 0), None);
        assert_eq!(original_extractor_recipe(item), None);
    }
    assert_eq!(original_extractor_rate(2600482, 4), None);
    assert_eq!(original_extractor_rate(2600482, 7), None);
}
