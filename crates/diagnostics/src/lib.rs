//! Non-authoritative comparison arithmetic for pre-aggregated synthetic inputs.
//! No role, equipment lookup, actual damage, state, storage or message integration.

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
