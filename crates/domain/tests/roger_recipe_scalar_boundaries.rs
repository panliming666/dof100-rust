//! Read-only numeric regression for exact original Roger recipe fields.
//! No production plan, inventory, role, payment, service, request, or persistence.
use dof100_domain::RogerRecipe;

const EXPECTED: [(u32, u32, u16, u32, u32); 31] = [
    (5057, 3030, 1, 50, 3134),
    (5058, 3030, 1, 200, 3135),
    (5059, 3030, 1, 1000, 3136),
    (5060, 3030, 1, 1400, 3137),
    (5061, 3028, 1, 50, 3138),
    (5062, 3028, 1, 200, 3139),
    (5063, 3028, 1, 1000, 3140),
    (5064, 3028, 1, 1400, 3141),
    (5065, 3142, 1, 50, 3143),
    (5066, 3142, 1, 200, 3144),
    (5067, 3142, 1, 1000, 3145),
    (5068, 3142, 1, 1400, 3146),
    (5069, 3027, 1, 50, 3147),
    (5070, 3027, 1, 200, 3148),
    (5071, 3027, 1, 1000, 3149),
    (5072, 3027, 1, 1400, 3150),
    (5073, 3151, 1, 50, 3152),
    (5074, 3151, 1, 200, 3153),
    (5075, 3151, 1, 1000, 3154),
    (5076, 3151, 1, 1400, 3155),
    (5077, 3156, 1, 50, 3157),
    (5078, 3156, 1, 200, 3158),
    (5079, 3156, 1, 1000, 3159),
    (5080, 3156, 1, 1400, 3160),
    (5081, 3021, 1, 1000, 3168),
    (5082, 3022, 1, 1000, 3169),
    (5083, 3023, 1, 1000, 3172),
    (5084, 3020, 1, 1000, 3173),
    (5085, 3019, 1, 1000, 3174),
    (5101, 3228, 10, 1500, 3241),
    (5102, 3241, 10, 2500, 3240),
];

const QUANTITIES: [u16; 3] = [32767, 32768, 65535];
// Independent scalar references, kept literal across the signed-16 boundary.
const UNIT_REQUIREMENT_TOTALS: [(u16, [u32; 3]); 2] =
    [(1, [32767, 32768, 65535]), (10, [327670, 327680, 655350])];
const UNIT_VALUE_TOTALS: [(u32, [u32; 3]); 6] = [
    (50, [1638350, 1638400, 3276750]),
    (200, [6553400, 6553600, 13107000]),
    (1000, [32767000, 32768000, 65535000]),
    (1400, [45873800, 45875200, 91749000]),
    (1500, [49150500, 49152000, 98302500]),
    (2500, [81917500, 81920000, 163837500]),
];

#[test]
fn all_31_original_recipe_fields_cross_three_unsigned_scalar_boundaries() {
    let mut comparisons = 0;
    for (id, ingredient, required, unit_value, output) in EXPECTED {
        let row = RogerRecipe::lookup(id).expect("original recipe metadata missing");
        assert_eq!(
            (row.id, row.ingredient, row.required, row.gold, row.output),
            (id, ingredient, required, unit_value, output)
        );
        let expected_required = UNIT_REQUIREMENT_TOTALS
            .iter()
            .find(|entry| entry.0 == required)
            .unwrap()
            .1;
        let expected_value = UNIT_VALUE_TOTALS
            .iter()
            .find(|entry| entry.0 == unit_value)
            .unwrap()
            .1;
        for (index, quantity) in QUANTITIES.into_iter().enumerate() {
            // Arithmetic on source numbers only; no payment or production API.
            let required_scalar = u32::from(row.required).checked_mul(u32::from(quantity));
            let value_scalar = row.gold.checked_mul(u32::from(quantity));
            assert_eq!(
                required_scalar,
                Some(expected_required[index]),
                "recipe {id}, unsigned quantity {quantity}"
            );
            assert_eq!(
                value_scalar,
                Some(expected_value[index]),
                "recipe {id}, unsigned quantity {quantity}"
            );
            assert!(i32::try_from(expected_required[index]).is_ok());
            assert!(i32::try_from(expected_value[index]).is_ok());
            comparisons += 1;
        }
    }
    assert_eq!(comparisons, 93);
}
