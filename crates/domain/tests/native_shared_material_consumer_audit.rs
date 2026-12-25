//! Source-scoped migration inventory: these are existing role-only consumers,
//! not the new shared-account transaction or an assertion of migrated state.
use dof100_domain::{
    native_collection_quests::definitions,
    roger_production::{ROGER_MATERIAL_IDS, ROGER_RECIPE_IDS, RogerRecipe},
    seria_shop::{COLORLESS_ITEM, SeriaOffer, SeriaPrice, SeriaTab},
};

const SHARED: [u32; 12] = [
    3033, 3034, 3035, 3036, 3037, 3262, 10100115, 10100116, 10099773, 10099774, 10099775,
    10158124,
];

#[test]
fn existing_ordinary_collection_catalog_has_72_shared_material_consumers() {
    let rows = definitions();
    assert_eq!(rows.len(), 397);
    let mut counts = [0; 12];
    let mut affected = 0;
    for row in rows {
        let mut has_shared_cost = false;
        for &(item, quantity) in row.requirements {
            if let Some(index) = SHARED.iter().position(|&shared| shared == item) {
                assert!(quantity > 0);
                counts[index] += 1;
                has_shared_cost = true;
            }
        }
        affected += usize::from(has_shared_cost);
    }
    assert_eq!(affected, 72);
    assert_eq!(counts, [3, 63, 63, 2, 6, 1, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn only_four_original_seria_products_touch_shared_materials() {
    let mut touched = Vec::new();
    for item in SeriaOffer::ITEMS {
        let offer = SeriaOffer::lookup(item).unwrap();
        if SHARED.contains(&offer.item) || matches!(offer.price, SeriaPrice::Colorless(_)) {
            touched.push(item);
            assert_eq!(offer.price, SeriaPrice::Colorless(5));
            assert_eq!(offer.tab, SeriaTab::FixedCube(363 + (item - 3033) as u16));
        }
    }
    assert_eq!(COLORLESS_ITEM, 3037);
    assert_eq!(touched, [3033, 3034, 3035, 3036]);
}

#[test]
fn all_31_existing_roger_material_recipes_are_outside_the_shared_whitelist() {
    assert_eq!(ROGER_MATERIAL_IDS.len(), 43);
    assert!(ROGER_MATERIAL_IDS.iter().all(|id| !SHARED.contains(id)));
    for id in ROGER_RECIPE_IDS {
        let recipe = RogerRecipe::lookup(id).unwrap();
        assert!(!SHARED.contains(&recipe.ingredient));
        assert!(!SHARED.contains(&recipe.output));
    }
}
