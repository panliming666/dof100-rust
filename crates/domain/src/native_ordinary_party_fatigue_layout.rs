//! Semantic fatigue layout for already-observed ordinary party members.
//! Fixed fd72 GameServer.AutomaticCards.cs 9e1a61fee03572fe1111353fe679c2215c3c4fe2,
//! CardMembers and BuildCardLayout: eight display positions in existing order.
//! No identities, members, card, resource use, eligibility or encoding is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedPartyFatigueLayout {
    /// Empty positions are None; a known value of u16::MAX remains Some.
    pub slots: [Option<u16>; 8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartyFatigueObservationError {
    NoObservedMembers,
    OutsideOrdinaryMemberCount,
    UnknownObservedFatigue,
}

/// Describe pre-existing ordinary member order (1..=4) only. Unknown
/// observed member fatigue is not an empty position or a default value.
pub fn observed_party_fatigue_layout(
    ordered_fatigue: &[Option<u16>],
) -> Result<ObservedPartyFatigueLayout, PartyFatigueObservationError> {
    use PartyFatigueObservationError as Error;
    if ordered_fatigue.is_empty() {
        return Err(Error::NoObservedMembers);
    }
    if ordered_fatigue.len() > 4 {
        return Err(Error::OutsideOrdinaryMemberCount);
    }
    if ordered_fatigue.iter().any(Option::is_none) {
        return Err(Error::UnknownObservedFatigue);
    }
    let mut slots = [None; 8];
    slots[..ordered_fatigue.len()].copy_from_slice(ordered_fatigue);
    Ok(ObservedPartyFatigueLayout { slots })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_normal_one_through_four_members_preserve_order_and_empty_slots() {
        let values = [Some(154), Some(0), Some(153), Some(10)];
        for count in 1..=4 {
            let view = observed_party_fatigue_layout(&values[..count]).unwrap();
            assert_eq!(&view.slots[..count], &values[..count]);
            assert!(view.slots[count..].iter().all(Option::is_none));
        }
        assert_eq!(
            observed_party_fatigue_layout(&[Some(10), Some(154)])
                .unwrap()
                .slots,
            [Some(10), Some(154), None, None, None, None, None, None]
        );
    }

    #[test]
    fn observed_maximum_is_distinct_from_absence_and_unknown_members() {
        use PartyFatigueObservationError as Error;
        assert_eq!(
            observed_party_fatigue_layout(&[Some(u16::MAX)])
                .unwrap()
                .slots,
            [Some(u16::MAX), None, None, None, None, None, None, None]
        );
        assert_eq!(
            observed_party_fatigue_layout(&[]),
            Err(Error::NoObservedMembers)
        );
        assert_eq!(
            observed_party_fatigue_layout(&[Some(1), None]),
            Err(Error::UnknownObservedFatigue)
        );
        assert_eq!(
            observed_party_fatigue_layout(&[Some(1); 5]),
            Err(Error::OutsideOrdinaryMemberCount)
        );
        assert_eq!(
            observed_party_fatigue_layout(&[Some(1); 8]),
            Err(Error::OutsideOrdinaryMemberCount)
        );
    }
}
