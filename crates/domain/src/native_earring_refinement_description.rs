//! Pure source earring refinement description, fixed CN100 fd72.
//! GameServer.EarringMaterials.cs (0a92ffd61db5daf21a21c5304d93f1f460c083d1)
//! and GameServer.Terranium.cs (51c1152d6abfb78709e8ad5ddce76f616e2781df).
//! Not a current quote, eligibility check, material debit or exchange.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EarringRefinementDescription {
    pub refined_deficit: u32,
    pub observed_raw_count_used_in_description: u32,
    pub raw_deficit: u32,
    pub gold_alternative: u32,
    pub ore_alternative: u32,
}

/// Newly derive neither an inventory nor its completeness: callers provide
/// already observed nonnegative counts from the same legitimate inventory.
/// This describes only the original deficit arithmetic. No holding, wallet
/// balance, quest, location, price confirmation or daily limit is examined.
/// None means there is no remaining refinement deficit (or invalid counts).
pub fn observe_earring_refinement_description(
    observed_refined_count: i64,
    observed_raw_count: i64,
) -> Option<EarringRefinementDescription> {
    if observed_refined_count < 0 || observed_raw_count < 0 {
        return None;
    }
    let refined_deficit = 5 - observed_refined_count.min(5) as u32;
    if refined_deficit == 0 {
        return None;
    }
    let raw_required = 10 * refined_deficit;
    let held = observed_raw_count.min(i64::from(raw_required)) as u32;
    let raw_deficit = raw_required - held;
    Some(EarringRefinementDescription {
        refined_deficit,
        observed_raw_count_used_in_description: held,
        raw_deficit,
        gold_alternative: raw_deficit * 8332,
        ore_alternative: raw_deficit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_source_deficit_alternative_labels() {
        assert_eq!(
            observe_earring_refinement_description(0, 0),
            Some(EarringRefinementDescription {
                refined_deficit: 5,
                observed_raw_count_used_in_description: 0,
                raw_deficit: 50,
                gold_alternative: 416600,
                ore_alternative: 50,
            })
        );
        assert_eq!(
            observe_earring_refinement_description(3, 13),
            Some(EarringRefinementDescription {
                refined_deficit: 2,
                observed_raw_count_used_in_description: 13,
                raw_deficit: 7,
                gold_alternative: 58324,
                ore_alternative: 7,
            })
        );
    }

    #[test]
    fn exact_held_raw_clamp_and_no_duplicate_deficit() {
        assert_eq!(
            observe_earring_refinement_description(4, i64::MAX),
            Some(EarringRefinementDescription {
                refined_deficit: 1,
                observed_raw_count_used_in_description: 10,
                raw_deficit: 0,
                gold_alternative: 0,
                ore_alternative: 0,
            })
        );
        assert_eq!(observe_earring_refinement_description(5, 0), None);
        assert_eq!(observe_earring_refinement_description(i64::MAX, 0), None);
        assert_eq!(observe_earring_refinement_description(-1, 0), None);
        assert_eq!(observe_earring_refinement_description(0, -1), None);
    }
}
