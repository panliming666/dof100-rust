use dof100_domain::native_aeterna_recipe_metadata::{
    OriginalAeternaProductMetadata, original_aeterna_recipe_catalog,
    original_aeterna_recipe_metadata,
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
fn original_recipe_inputs_and_products_have_complete_ordered_source_fingerprint() {
    let rows = original_aeterna_recipe_catalog();
    assert_eq!(rows.len(), 91);
    assert!(rows.windows(2).all(|p| p[0].id < p[1].id));
    let mut words = Vec::new();
    let mut counts = [0; 2];
    let mut great_counts = [0; 2];
    for row in rows {
        assert_eq!(original_aeterna_recipe_metadata(row.id), Some(row));
        // The fixed source key and record Id are identical, retained twice in the checked source fingerprint.
        words.extend([
            row.id,
            row.id,
            row.level_raw,
            row.limit_raw,
            row.seconds_raw,
            row.ingredients.len() as u32,
        ]);
        for &(item, count) in row.ingredients {
            words.extend([item, count]);
        }
        words.push(row.products.len() as u32);
        for product in row.products {
            words.extend([
                product.line,
                product.item,
                product.count,
                product.weight_raw,
                product.great_raw,
            ]);
            great_counts[product.great_raw as usize] += 1;
        }
        counts[0] += row.ingredients.len();
        counts[1] += row.products.len();
    }
    assert_eq!(counts, [347, 652]);
    assert_eq!(great_counts, [354, 298]);
    assert_eq!(fingerprint(words), 0x39e452d18cc1d20b);
}

#[test]
fn original_product_lines_keep_source_order_and_raw_values() {
    let r = original_aeterna_recipe_metadata(2).unwrap();
    assert_eq!((r.level_raw, r.limit_raw, r.seconds_raw), (50, 40, 7200));
    assert_eq!(
        r.ingredients,
        &[
            (490019290, 1),
            (490019291, 1),
            (490019296, 1),
            (490019298, 500)
        ]
    );
    assert_eq!(r.products.len(), 400);
    assert_eq!(
        r.products[0],
        OriginalAeternaProductMetadata {
            line: 2,
            item: 100051012,
            count: 1,
            weight_raw: 4750,
            great_raw: 0
        }
    );
    assert_eq!(
        r.products[1],
        OriginalAeternaProductMetadata {
            line: 1,
            item: 100051011,
            count: 1,
            weight_raw: 4750,
            great_raw: 0
        }
    );
    assert_eq!(
        r.products[399],
        OriginalAeternaProductMetadata {
            line: 400,
            item: 100290605,
            count: 1,
            weight_raw: 250,
            great_raw: 1
        }
    );
}

#[test]
fn zero_limit_and_nonuniform_product_metadata_are_retained() {
    let r = original_aeterna_recipe_metadata(1).unwrap();
    assert_eq!((r.level_raw, r.limit_raw, r.seconds_raw), (50, 0, 3600));
    assert_eq!(r.ingredients.len(), 8);
    assert_eq!(
        r.products,
        &[OriginalAeternaProductMetadata {
            line: 1,
            item: 10319954,
            count: 1,
            weight_raw: 1000000,
            great_raw: 0
        }]
    );
    let r = original_aeterna_recipe_metadata(115).unwrap();
    assert_eq!((r.level_raw, r.limit_raw, r.seconds_raw), (35, 0, 10));
    assert_eq!(r.ingredients, &[(490019274, 15), (490019297, 15)]);
    assert_eq!(
        r.products,
        &[
            OriginalAeternaProductMetadata {
                line: 1,
                item: 490019564,
                count: 5,
                weight_raw: 800000,
                great_raw: 0
            },
            OriginalAeternaProductMetadata {
                line: 2,
                item: 490019564,
                count: 10,
                weight_raw: 200000,
                great_raw: 1
            }
        ]
    );
}

#[test]
fn absent_original_recipe_ids_do_not_yield_default_recipe() {
    for id in [0, 10, 20, 51, 60, 79, 80, 99, 116, u32::MAX] {
        assert_eq!(original_aeterna_recipe_metadata(id), None);
    }
}
