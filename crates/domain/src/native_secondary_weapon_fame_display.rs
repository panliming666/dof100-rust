//! Read-only secondary-weapon contribution arithmetic.
//! Fixed fd72 GrowthDungeons.Fame.cs (offhand contribution) and
//! CharStore.Vagabond.cs (separate worn offhand slot).
//! The original eligibility/item power determination happens elsewhere;
//! this module does not classify items, inspect characters, change equipment,
//! compute total fame, authorize wearing or provide access decisions.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedSecondaryWeapon {
    /// The independently observed worn state has no secondary weapon.
    KnownAbsent,
    /// A real source-confirmed worn secondary weapon with observed item power.
    SourceConfirmed { item_power: Option<i32> },
    /// The caller has not established the original source observation.
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SecondaryWeaponContributionDisplay {
    pub observed_power: i32,
    pub contribution_only: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecondaryWeaponDisplayError {
    UnknownObservation,
    MissingPower,
    InvalidPower,
    Overflow,
}

/// The source applies a local 10% secondary-weapon contribution rounded
/// by adding five before dividing by ten. Zero power is source-missing
/// metadata, not proof of a zero-contribution weapon. Only a separately
/// confirmed absent secondary weapon can display no contribution.
pub fn observe_secondary_weapon_contribution(
    observed: ObservedSecondaryWeapon,
) -> Result<Option<SecondaryWeaponContributionDisplay>, SecondaryWeaponDisplayError> {
    use SecondaryWeaponDisplayError::*;
    let power = match observed {
        ObservedSecondaryWeapon::KnownAbsent => return Ok(None),
        ObservedSecondaryWeapon::Unknown => return Err(UnknownObservation),
        ObservedSecondaryWeapon::SourceConfirmed { item_power } => {
            item_power.ok_or(MissingPower)?
        }
    };
    if power == 0 {
        return Err(MissingPower);
    }
    if power < 0 {
        return Err(InvalidPower);
    }
    let rounded = power.checked_add(5).ok_or(Overflow)? / 10;
    Ok(Some(SecondaryWeaponContributionDisplay {
        observed_power: power,
        contribution_only: rounded,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(power: i32) -> ObservedSecondaryWeapon {
        ObservedSecondaryWeapon::SourceConfirmed {
            item_power: Some(power),
        }
    }

    #[test]
    fn source_rounding_at_each_tenth_boundary() {
        for (power, expected) in [
            (1, 0),
            (4, 0),
            (5, 1),
            (9, 1),
            (10, 1),
            (14, 1),
            (15, 2),
            (94, 9),
            (95, 10),
            (100, 10),
            (105, 11),
        ] {
            assert_eq!(
                observe_secondary_weapon_contribution(source(power)),
                Ok(Some(SecondaryWeaponContributionDisplay {
                    observed_power: power,
                    contribution_only: expected,
                }))
            );
        }
    }

    #[test]
    fn source_missing_power_is_not_same_as_observed_absence() {
        assert_eq!(
            observe_secondary_weapon_contribution(ObservedSecondaryWeapon::KnownAbsent),
            Ok(None)
        );
        assert_eq!(
            observe_secondary_weapon_contribution(ObservedSecondaryWeapon::Unknown),
            Err(SecondaryWeaponDisplayError::UnknownObservation)
        );
        assert_eq!(
            observe_secondary_weapon_contribution(ObservedSecondaryWeapon::SourceConfirmed {
                item_power: None
            }),
            Err(SecondaryWeaponDisplayError::MissingPower)
        );
        assert_eq!(
            observe_secondary_weapon_contribution(source(0)),
            Err(SecondaryWeaponDisplayError::MissingPower)
        );
    }

    #[test]
    fn invalid_or_overflowing_metadata_does_not_create_display() {
        assert_eq!(
            observe_secondary_weapon_contribution(source(-1)),
            Err(SecondaryWeaponDisplayError::InvalidPower)
        );
        assert_eq!(
            observe_secondary_weapon_contribution(source(i32::MAX)),
            Err(SecondaryWeaponDisplayError::Overflow)
        );
    }
}
