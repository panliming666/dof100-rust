use dof100_diagnostics::{
    AttackInput, AttributeInput, COMPONENT_LIMIT, ComparisonError, ComparisonInput, ComparisonScores,
    comparison_scores,
};

fn attribute(base_tenths: i32, flat: i32, percent: i32) -> AttributeInput {
    AttributeInput {
        base_tenths,
        flat,
        percent,
    }
}

fn attack(flat: i32, percent: i32) -> AttackInput {
    AttackInput { flat, percent }
}

fn sample() -> ComparisonInput {
    ComparisonInput {
        strength: attribute(2500, 100, 20),
        intelligence: attribute(1500, 50, 10),
        physical: attack(1000, 10),
        magical: attack(800, 25),
        independent: attack(500, 0),
        has_weapon: true,
    }
}

#[test]
fn independently_calculated_four_comparison_scalars() {
    assert_eq!(
        comparison_scores(sample()),
        Ok(ComparisonScores {
            physical: Some(2948),
            magical: Some(1880),
            independent_strength: Some(1340),
            independent_intelligence: Some(940),
        })
    );
}

#[test]
fn fractional_values_are_truncated_only_at_final_signed_score() {
    let input = ComparisonInput {
        strength: attribute(1234, 0, 1),
        physical: attack(100, 3),
        has_weapon: true,
        ..ComparisonInput::default()
    };
    // (1+124.634/250)*103 = 154.349208.
    assert_eq!(comparison_scores(input).unwrap().physical, Some(154));
    let input = ComparisonInput {
        strength: attribute(-2549, 0, 0),
        physical: attack(101, 0),
        ..input
    };
    // (1-254.9/250)*101 = -1.9796; truncate toward zero.
    assert_eq!(comparison_scores(input).unwrap().physical, Some(-1));
}

#[test]
fn no_weapon_and_nonpositive_attack_are_distinct_absences() {
    assert_eq!(
        comparison_scores(ComparisonInput {
            has_weapon: false,
            ..sample()
        }),
        Ok(ComparisonScores {
            physical: None,
            magical: None,
            independent_strength: None,
            independent_intelligence: None,
        })
    );
    assert_eq!(
        comparison_scores(ComparisonInput {
            physical: attack(1000, -100),
            independent: attack(-1, 0),
            ..sample()
        }),
        Ok(ComparisonScores {
            physical: None,
            magical: Some(1880),
            independent_strength: None,
            independent_intelligence: None,
        })
    );
}

#[test]
fn accepted_numeric_boundary_and_out_of_range_inputs() {
    let max = COMPONENT_LIMIT;
    let value = attribute(max, max, max);
    let power = attack(max, max);
    let input = ComparisonInput {
        strength: value,
        intelligence: value,
        physical: power,
        magical: power,
        independent: power,
        has_weapon: true,
    };
    let expected = Some(440_088_014_401_000_000);
    assert_eq!(
        comparison_scores(input),
        Ok(ComparisonScores {
            physical: expected,
            magical: expected,
            independent_strength: expected,
            independent_intelligence: expected,
        })
    );
    for invalid in [max + 1, -max - 1, i32::MAX, i32::MIN] {
        for candidate in [
            ComparisonInput {
                strength: attribute(invalid, 0, 0),
                ..sample()
            },
            ComparisonInput {
                magical: attack(1, invalid),
                ..sample()
            },
            ComparisonInput {
                independent: attack(invalid, 0),
                has_weapon: false,
                ..sample()
            },
        ] {
            assert_eq!(
                comparison_scores(candidate),
                Err(ComparisonError::UnsupportedMagnitude)
            );
        }
    }
}
