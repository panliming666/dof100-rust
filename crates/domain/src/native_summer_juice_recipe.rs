//! Fixed fd72 SummerDrink03 recipe arithmetic, detached from any game operation.
//! This describes material quantities only; it does not establish possession,
//! activity eligibility, authorization, consumption, or creation of any item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummerJuiceRequirements {
    pub recipe: i32,
    pub cups: u16,
    /// Source output template label only; never a generated inventory item.
    pub product_label: u32,
    /// Required amounts, in original source order: apple (490008889),
    /// strawberry (490008888), melon (490008890).
    pub fruit_counts: [u32; 3],
}

/// Fixed original recipe/count/failed numeric fields. No role, state, clock,
/// activity flag, inventory, writer, random draw, or transport is involved.
pub fn observe_summer_juice_requirements(
    recipe: i32,
    count: i32,
    failed: i32,
) -> Option<SummerJuiceRequirements> {
    if !(1..=1000).contains(&count) || failed != 0 {
        return None;
    }
    let product_label = match recipe {
        30 => 490008891,
        21 => 490008892,
        120 => 490008893,
        3 => 490008894,
        12 => 490008895,
        102 => 490008896,
        300 => 490008897,
        210 => 490008898,
        201 => 490008899,
        111 => 490008900,
        _ => return None,
    };
    let count = u32::try_from(count).ok()?;
    let portions = [
        u32::try_from(recipe % 10).ok()?,
        u32::try_from(recipe / 10 % 10).ok()?,
        u32::try_from(recipe / 100).ok()?,
    ];
    Some(SummerJuiceRequirements {
        recipe,
        cups: u16::try_from(count).ok()?,
        product_label,
        fruit_counts: portions.map(|portion| portion * count),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_fd72_original_ten_summer_recipes() {
        let expected = [
            (30, 490008891, [0, 3, 0]),
            (21, 490008892, [1, 2, 0]),
            (120, 490008893, [0, 2, 1]),
            (3, 490008894, [3, 0, 0]),
            (12, 490008895, [2, 1, 0]),
            (102, 490008896, [2, 0, 1]),
            (300, 490008897, [0, 0, 3]),
            (210, 490008898, [0, 1, 2]),
            (201, 490008899, [1, 0, 2]),
            (111, 490008900, [1, 1, 1]),
        ];
        for (recipe, product_label, fruit_counts) in expected {
            assert_eq!(
                observe_summer_juice_requirements(recipe, 1, 0),
                Some(SummerJuiceRequirements {
                    recipe,
                    cups: 1,
                    product_label,
                    fruit_counts,
                }),
            );
            let maximum = observe_summer_juice_requirements(recipe, 1000, 0).unwrap();
            assert_eq!(maximum.cups, 1000);
            assert_eq!(maximum.product_label, product_label);
            assert_eq!(maximum.fruit_counts, fruit_counts.map(|n| n * 1000));
            assert_eq!(maximum.fruit_counts.iter().sum::<u32>(), 3000);
        }
    }

    #[test]
    fn fixed_fd72_summer_recipe_numeric_boundaries() {
        for recipe in [
            i32::MIN,
            -1,
            0,
            1,
            2,
            4,
            11,
            13,
            22,
            301,
            330,
            1000,
            i32::MAX,
        ] {
            assert_eq!(observe_summer_juice_requirements(recipe, 1, 0), None);
        }
        for count in [i32::MIN, -1, 0, 1001, i32::MAX] {
            assert_eq!(observe_summer_juice_requirements(30, count, 0), None);
        }
        for failed in [i32::MIN, -1, 1, i32::MAX] {
            assert_eq!(observe_summer_juice_requirements(30, 1, failed), None);
        }
        assert_eq!(
            observe_summer_juice_requirements(30, 1, 0)
                .unwrap()
                .fruit_counts,
            [0, 3, 0],
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedFirstJuiceFruitStack {
    pub slot: u16,
    pub item_label: u32,
    pub quantity: u32,
    /// None means the existing slot lock was not independently observed.
    pub locked: Option<bool>,
}

/// Missing strawberry portions for verified first recipe30, one cup.
/// Input describes independently observed complete current strawberry
/// stacks from the ordinary unexpanded bag; zero is not permission.
pub fn observe_first_juice_missing_strawberries(
    observed_strawberries: &[ObservedFirstJuiceFruitStack],
) -> Option<u32> {
    let mut slots = std::collections::BTreeSet::new();
    let mut missing = observe_summer_juice_requirements(30, 1, 0)?.fruit_counts[1];
    for stack in observed_strawberries {
        if stack.item_label != 490008888
            || !(1..=1000).contains(&stack.quantity)
            || !((3..=8).contains(&stack.slot) || (65..=96).contains(&stack.slot))
            || !slots.insert(stack.slot)
        {
            return None;
        }
        if !stack.locked? {
            missing = missing.saturating_sub(stack.quantity);
        }
    }
    Some(missing)
}

#[cfg(test)]
mod first_juice_material_tests {
    use super::*;

    #[test]
    fn first_recipe_observed_strawberry_quantity_boundaries() {
        let held = ObservedFirstJuiceFruitStack {
            slot: 65,
            item_label: 490008888,
            quantity: 10,
            locked: Some(false),
        };
        assert_eq!(observe_first_juice_missing_strawberries(&[held]), Some(0));
        assert_eq!(observe_first_juice_missing_strawberries(&[]), Some(3));
        let two = ObservedFirstJuiceFruitStack {
            quantity: 2,
            ..held
        };
        assert_eq!(observe_first_juice_missing_strawberries(&[two]), Some(1));
        let one = ObservedFirstJuiceFruitStack {
            slot: 3,
            quantity: 1,
            ..held
        };
        assert_eq!(
            observe_first_juice_missing_strawberries(&[two, one]),
            Some(0)
        );
        let locked = ObservedFirstJuiceFruitStack {
            locked: Some(true),
            ..one
        };
        assert_eq!(
            observe_first_juice_missing_strawberries(&[two, locked]),
            Some(1)
        );
        assert_eq!(
            observe_first_juice_missing_strawberries(&[held, held]),
            None
        );
        for invalid in [
            ObservedFirstJuiceFruitStack {
                locked: None,
                ..held
            },
            ObservedFirstJuiceFruitStack { slot: 121, ..held },
            ObservedFirstJuiceFruitStack {
                quantity: 0,
                ..held
            },
            ObservedFirstJuiceFruitStack {
                quantity: 1001,
                ..held
            },
            ObservedFirstJuiceFruitStack {
                item_label: 490008889,
                ..held
            },
        ] {
            assert_eq!(observe_first_juice_missing_strawberries(&[invalid]), None);
        }
    }
}
