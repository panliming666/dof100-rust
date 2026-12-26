//! Non-authoritative comparison arithmetic and pure display text utilities.
//! No role, equipment lookup, actual damage, state, storage or message integration.

pub mod display_text;

/// Deliberately finite diagnostic input domain, not an original gameplay cap.
/// It admits exact integer equivalents of the original decimal arithmetic.
pub const COMPONENT_LIMIT: i32 = 1_000_000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AttributeInput {
    pub base_tenths: i32,
    pub flat: i32,
    pub percent: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AttackInput {
    pub flat: i32,
    pub percent: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ComparisonInput {
    pub strength: AttributeInput,
    pub intelligence: AttributeInput,
    pub physical: AttackInput,
    pub magical: AttackInput,
    pub independent: AttackInput,
    /// Caller-supplied synthetic comparison marker, never equipment authority.
    pub has_weapon: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparisonScores {
    pub physical: Option<i64>,
    pub magical: Option<i64>,
    pub independent_strength: Option<i64>,
    pub independent_intelligence: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonError {
    UnsupportedMagnitude,
    ArithmeticOverflow,
}

fn bounded(value: i32) -> Result<i128, ComparisonError> {
    if !(-COMPONENT_LIMIT..=COMPONENT_LIMIT).contains(&value) {
        return Err(ComparisonError::UnsupportedMagnitude);
    }
    Ok(i128::from(value))
}

fn multiplier(percent: i32) -> Result<i128, ComparisonError> {
    bounded(percent)?
        .checked_add(100)
        .ok_or(ComparisonError::ArithmeticOverflow)
}

fn attribute_milli(input: AttributeInput) -> Result<i128, ComparisonError> {
    use ComparisonError::ArithmeticOverflow;
    let flat_tenths = bounded(input.flat)?
        .checked_mul(10)
        .ok_or(ArithmeticOverflow)?;
    let base = bounded(input.base_tenths)?
        .checked_add(flat_tenths)
        .ok_or(ArithmeticOverflow)?;
    base.checked_mul(multiplier(input.percent)?)
        .ok_or(ArithmeticOverflow)
}

fn attack_centi(input: AttackInput) -> Result<i128, ComparisonError> {
    bounded(input.flat)?
        .checked_mul(multiplier(input.percent)?)
        .ok_or(ComparisonError::ArithmeticOverflow)
}

fn score(
    attr_milli: i128,
    attack_centi: i128,
    has_weapon: bool,
) -> Result<Option<i64>, ComparisonError> {
    if !has_weapon || attack_centi <= 0 {
        return Ok(None);
    }
    use ComparisonError::ArithmeticOverflow;
    let numerator = attr_milli
        .checked_add(250_000)
        .and_then(|attribute_factor| attribute_factor.checked_mul(attack_centi))
        .ok_or(ArithmeticOverflow)?;
    // (1 + attribute/250) * attack, with milli/cents retained until
    // the final signed integer division (truncation toward zero).
    let truncated = numerator / 25_000_000;
    let value = i64::try_from(truncated).map_err(|_| ArithmeticOverflow)?;
    Ok(Some(value))
}

/// Compare four prospective numeric scalars only. This does not calculate
/// a hit, use real equipment, or apply a value to any character.
/// The finite signed input range is validated even if all outputs are absent.
pub fn comparison_scores(input: ComparisonInput) -> Result<ComparisonScores, ComparisonError> {
    let strength = attribute_milli(input.strength)?;
    let intelligence = attribute_milli(input.intelligence)?;
    let physical = attack_centi(input.physical)?;
    let magical = attack_centi(input.magical)?;
    let independent = attack_centi(input.independent)?;
    Ok(ComparisonScores {
        physical: score(strength, physical, input.has_weapon)?,
        magical: score(intelligence, magical, input.has_weapon)?,
        independent_strength: score(strength, independent, input.has_weapon)?,
        independent_intelligence: score(intelligence, independent, input.has_weapon)?,
    })
}

/// Finite synthetic list bound for this diagnostics calculation, not a
/// gameplay or equipment limit.
pub const COMPARISON_FACTOR_LIMIT: usize = 64;
const DECIMAL_COEFFICIENT_MAX: i128 = (1_i128 << 96) - 1;
const DECIMAL_SCALE_MAX: u8 = 28;

/// Exact signed decimal value: coefficient / 10^scale, without trailing
/// fractional zeros. This restricted value is not a generic Decimal type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExactComparisonFactor {
    pub coefficient: i128,
    pub scale: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompoundComparisonError {
    TooManyFactors,
    UnrepresentableDecimal,
    ArithmeticOverflow,
}

const COMPARISON_ONE: ExactComparisonFactor = ExactComparisonFactor {
    coefficient: 1,
    scale: 0,
};

fn normalize_product(
    mut left: i128,
    mut right: i128,
    mut scale: u8,
) -> Result<ExactComparisonFactor, CompoundComparisonError> {
    use CompoundComparisonError::{ArithmeticOverflow, UnrepresentableDecimal};
    if left == 0 || right == 0 {
        return Ok(ExactComparisonFactor {
            coefficient: 0,
            scale: 0,
        });
    }

    // Cancel decimal trailing-zero factors before multiplying. Cross
    // cancellation also handles products whose operands separately have
    // no trailing zero, without risking an avoidable wide overflow.
    while scale > 0 {
        if left % 10 == 0 {
            left /= 10;
        } else if right % 10 == 0 {
            right /= 10;
        } else if left % 2 == 0 && right % 5 == 0 {
            left /= 2;
            right /= 5;
        } else if left % 5 == 0 && right % 2 == 0 {
            left /= 5;
            right /= 2;
        } else {
            break;
        }
        scale -= 1;
    }
    if scale > DECIMAL_SCALE_MAX {
        return Err(UnrepresentableDecimal);
    }
    let coefficient = left.checked_mul(right).ok_or(ArithmeticOverflow)?;
    if !(-DECIMAL_COEFFICIENT_MAX..=DECIMAL_COEFFICIENT_MAX).contains(&coefficient) {
        return Err(UnrepresentableDecimal);
    }
    Ok(ExactComparisonFactor { coefficient, scale })
}

/// Compound explicitly supplied, synthetic percentage observations, in
/// their original order. Disabled effects return exactly one without
/// examining the list. Enabled effects require every intermediate result
/// to fit the exact signed .NET Decimal coefficient/scale domain; this
/// intentionally rejects cases that would require Decimal rounding.
/// No skill state, actual combat effects or authority is represented.
pub fn compound_comparison_percentages(
    include_effects: bool,
    observed_percentages: &[i32],
) -> Result<ExactComparisonFactor, CompoundComparisonError> {
    use CompoundComparisonError as E;
    if !include_effects {
        return Ok(COMPARISON_ONE);
    }
    if observed_percentages.len() > COMPARISON_FACTOR_LIMIT {
        return Err(E::TooManyFactors);
    }
    let mut current = COMPARISON_ONE;
    for &percent in observed_percentages {
        let factor = i128::from(percent)
            .checked_add(100)
            .ok_or(E::ArithmeticOverflow)?;
        let scale = current.scale.checked_add(2).ok_or(E::ArithmeticOverflow)?;
        current = normalize_product(current.coefficient, factor, scale)?;
    }
    Ok(current)
}
