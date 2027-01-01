//! A069 fixed fd72 detached fragment-shop amount comparison.
//! GameServer.MayShops.cs defines nine ordinary broken-jar price rows.
//! Compare an independently observed quantity and total only. Never check
//! qualification, balance, daily/weekly limits, actual purchase or rewards.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedFragmentAmountComparison {
    UnknownObservation,
    Different,
    MatchesSourceArithmetic,
}

/// Product is an already observed descriptive source label. No price quote,
/// cost instruction, grant, or writable state is returned. Product stock,
/// role and capacity checks are deliberately outside this observation.
pub fn compare_observed_fragment_amount(
    product: u32,
    quantity: Option<u32>,
    observed_total: Option<i64>,
) -> ObservedFragmentAmountComparison {
    use ObservedFragmentAmountComparison::*;
    let unit: i32 = match product {
        490026302 | 490026294 | 490026295 => 5,
        490026291 => 20,
        490026296 | 490026292 => 40,
        490026293 => 50,
        490026300 => 500,
        490026301 => 80,
        _ => return UnknownObservation,
    };
    let (Some(quantity), Some(total)) = (quantity, observed_total) else {
        return UnknownObservation;
    };
    // Original arithmetic guard is qty > 0 && qty <= int.MaxValue / Cost.
    // It is not an exchange authorization and no other source checks run.
    if quantity == 0 || quantity > (i32::MAX / unit) as u32 || total < 0 {
        return UnknownObservation;
    }
    if total == i64::from(unit) * i64::from(quantity) {
        MatchesSourceArithmetic
    } else {
        Different
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObservedFragmentAmountComparison::*;

    #[test]
    fn source_nine_fragment_descriptors_single_and_multiple_amounts() {
        // Independently written synthetic numerical observations only.
        for (product, one, two) in [
            (490026302, 5, 10),
            (490026291, 20, 40),
            (490026294, 5, 10),
            (490026295, 5, 10),
            (490026296, 40, 80),
            (490026293, 50, 100),
            (490026292, 40, 80),
            (490026300, 500, 1000),
            (490026301, 80, 160),
        ] {
            assert_eq!(
                compare_observed_fragment_amount(product, Some(1), Some(one)),
                MatchesSourceArithmetic
            );
            assert_eq!(
                compare_observed_fragment_amount(product, Some(2), Some(two)),
                MatchesSourceArithmetic
            );
            assert_eq!(
                compare_observed_fragment_amount(product, Some(2), Some(one)),
                Different
            );
        }
    }

    #[test]
    fn source_signed_integer_arithmetic_edge_and_unknown_are_distinct() {
        // Largest numerical multiplication representable for each unit, not
        // a purchasable amount; the actual offer limits are not modeled.
        for (product, unit) in [
            (490026302, 5),
            (490026291, 20),
            (490026296, 40),
            (490026293, 50),
            (490026300, 500),
            (490026301, 80),
        ] {
            let amount = (i32::MAX / unit) as u32;
            let total = i64::from(amount) * i64::from(unit);
            assert_eq!(
                compare_observed_fragment_amount(product, Some(amount), Some(total)),
                MatchesSourceArithmetic
            );
            assert_eq!(
                compare_observed_fragment_amount(
                    product,
                    Some(amount + 1),
                    Some(total + i64::from(unit))
                ),
                UnknownObservation
            );
            assert_eq!(
                compare_observed_fragment_amount(product, Some(u32::MAX), Some(total)),
                UnknownObservation
            );
        }
        for (product, quantity, total) in [
            (490026240, Some(1), Some(30)), // original unrelated Panda shop
            (0, Some(1), Some(5)),
            (490026302, Some(0), Some(0)),
            (490026302, Some(1), Some(-1)),
            (490026302, None, Some(5)),
            (490026302, Some(1), None),
        ] {
            assert_eq!(
                compare_observed_fragment_amount(product, quantity, total),
                UnknownObservation
            );
        }
    }
}
