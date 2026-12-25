//! Cross-table original static metadata regression only.
//! No recipe preview, rank/eligibility evaluation, role, item operation or persistence.
use dof100_domain::{
    native_expert_recipe_metadata::{OriginalExpertRecipeMetadata, original_expert_recipe_catalog},
    native_expert_shared_recipe::{
        EXPERT_2600141_INPUT, EXPERT_2600141_PRODUCT, EXPERT_RECIPE_2600141,
    },
    native_extractor_metadata::{
        original_extractor_recipe, original_extractor_recipes, original_extractor_tool,
        original_extractor_tools,
    },
};

fn fingerprint(words: impl IntoIterator<Item = u32>) -> u64 {
    words
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn existing_135_static_records_and_one_explicit_original_oracle_cover_136_raw_recipes() {
    let ordinary = original_expert_recipe_catalog();
    let extractors = original_extractor_recipes();
    assert_eq!((ordinary.len(), extractors.len()), (117, 18));
    let mut rows = ordinary.to_vec();
    rows.extend(extractors.iter().map(|r| OriginalExpertRecipeMetadata {
        recipe: r.recipe,
        profession: r.profession,
        rank: r.rank,
        product: r.product,
        count: r.count,
        inputs: r.inputs,
    }));
    assert_eq!(rows.len(), 135);
    assert!(rows.iter().all(|r| r.recipe != EXPERT_RECIPE_2600141));
    // Source literal from original ExpertJobs.Pvf.cs cb32c271; the three
    // existing public constants are checked, not a generic lookup or preview.
    assert_eq!(
        (
            EXPERT_RECIPE_2600141,
            EXPERT_2600141_INPUT,
            EXPERT_2600141_PRODUCT
        ),
        (2600141, 2610030, 2610034)
    );
    rows.push(OriginalExpertRecipeMetadata {
        recipe: 2600141,
        profession: 1,
        rank: 1,
        product: 2610034,
        count: 1,
        inputs: &[(3033, 10), (2610030, 1)],
    });
    rows.sort_unstable_by_key(|r| r.recipe);
    assert_eq!(rows.len(), 136);
    assert!(rows.windows(2).all(|pair| pair[0].recipe < pair[1].recipe));
    let mut profession_counts = [0; 5];
    let mut pairs = 0;
    for row in &rows {
        profession_counts[row.profession as usize] += 1;
        pairs += row.inputs.len();
    }
    assert_eq!(profession_counts, [0, 11, 72, 0, 53]);
    assert_eq!(pairs, 304);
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
        0x43981bc2774a44fe
    );
}

#[test]
fn original_18_tool_records_and_recipe_source_links_match_without_eligibility() {
    // Exact independent source rows ordered by raw declared rank. These
    // are metadata relationships, not a ladder of allowed operations.
    let groups = [
        (
            1,
            [2600482, 2600483, 2600484, 2600485, 2600486, 2600550],
            [2600512, 2600513, 2600514, 2600515, 2600516, 2600653],
            3167,
        ),
        (
            2,
            [2600463, 2600464, 2600465, 2600466, 2600467, 2600547],
            [2600492, 2600493, 2600494, 2600495, 2600496, 2600576],
            3166,
        ),
        (
            4,
            [2600474, 2600475, 2600476, 2600477, 2600478, 2600549],
            [2600502, 2600503, 2600504, 2600505, 2600506, 2600620],
            3166,
        ),
    ];
    let original_levels = [1, 35, 45, 55, 65, 75];
    let original_ranks = [1, 3, 5, 7, 9, 11];
    let mut raw_roots = 0;
    let mut raw_links = 0;
    for (profession, tools, recipes, first_material) in groups {
        for (i, template) in tools.into_iter().enumerate() {
            let tool = original_extractor_tool(template).expect("source tool");
            let recipe = original_extractor_recipe(recipes[i]).expect("source recipe");
            assert_eq!(
                (tool.template, tool.profession, tool.min_level, tool.rank),
                (template, profession, original_levels[i], original_ranks[i])
            );
            assert_eq!(
                (recipe.product, recipe.profession, recipe.rank, recipe.count),
                (template, profession, original_ranks[i], 1)
            );
            if i == 0 {
                assert_eq!(recipe.inputs[0], (first_material, 10));
                assert!(
                    recipe
                        .inputs
                        .iter()
                        .all(|&(item, _)| original_extractor_tool(item).is_none())
                );
                raw_roots += 1;
            } else {
                assert_eq!(recipe.inputs[0], (tools[i - 1], 1));
                assert!(
                    recipe.inputs[1..]
                        .iter()
                        .all(|&(item, _)| original_extractor_tool(item).is_none())
                );
                raw_links += 1;
            }
        }
    }
    assert_eq!(original_extractor_tools().len(), 18);
    assert_eq!((raw_roots, raw_links), (3, 15));
}
