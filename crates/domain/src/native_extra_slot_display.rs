//! Read-only extra equipment slot display bits, not equipment permission.
//! C# CharStore.cs 471481ee (raw ex_equip_slot_stat), CharStore.GmPanelRole.cs
//! 32b845b8 (panel mask), Packets.cs 95d9ca89 (original display byte).

pub const AUXILIARY_BIT: u8 = 1;
pub const MAGIC_STONE_BIT: u8 = 2;
pub const EARRING_BIT: u8 = 16;
pub const EXTRA_SLOT_DISPLAY_MASK: u8 = AUXILIARY_BIT | MAGIC_STONE_BIT | EARRING_BIT;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExtraSlotDisplay {
    /// Original observed in-range byte, including unrelated bits.
    pub raw: u8,
    /// Exactly the original three-slot display projection.
    pub panel_mask: u8,
    pub auxiliary_flag: bool,
    pub magic_stone_flag: bool,
    pub earring_flag: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtraSlotDisplayError {
    UnknownRaw,
    OutsideDisplayWidth,
}

/// Convert only a known source raw value. No negative/out-of-width legacy
/// input is truncated into a plausible display. Other raw bits are retained
/// without interpretation. The flags do not establish permission to equip,
/// ownership, quest completion, or a slot unlock.
pub fn observed_extra_slot_display(
    raw: Option<i32>,
) -> Result<ExtraSlotDisplay, ExtraSlotDisplayError> {
    let raw = raw.ok_or(ExtraSlotDisplayError::UnknownRaw)?;
    let raw = u8::try_from(raw).map_err(|_| ExtraSlotDisplayError::OutsideDisplayWidth)?;
    let panel_mask = raw & EXTRA_SLOT_DISPLAY_MASK;
    Ok(ExtraSlotDisplay {
        raw,
        panel_mask,
        auxiliary_flag: panel_mask & AUXILIARY_BIT != 0,
        magic_stone_flag: panel_mask & MAGIC_STONE_BIT != 0,
        earring_flag: panel_mask & EARRING_BIT != 0,
    })
}

// C# dev 2eeba68f QuestCatalog.cs f342e5f2 L66-71 and
// AwakeningProfiles.cs c549c49d L42. This is only a final list display filter:
// it does not add completed ids, alter requirements, or unlock any slot.
pub fn observed_slot_quest_display(
    raw: Option<i32>,
    observed_completed: &[u32],
    already_visible: &[u32],
) -> Result<Vec<u32>, ExtraSlotDisplayError> {
    let slot = observed_extra_slot_display(raw)?;
    let chains = [
        ([674, 649], slot.auxiliary_flag),
        ([675, 650], slot.magic_stone_flag),
        ([2635, 2636], slot.earring_flag),
    ];
    Ok(already_visible
        .iter()
        .copied()
        .filter(|quest| {
            !chains.iter().any(|(chain, enabled)| {
                chain.contains(quest) && (*enabled || observed_completed.contains(&chain[1]))
            })
        })
        .collect())
}

#[cfg(test)]
mod slot_quest_display_tests {
    use super::*;

    #[test]
    fn observed_slot_or_terminal_suppresses_only_same_chain_labels() {
        let visible = [1, 674, 649, 675, 650, 2635, 2636, 1];
        assert_eq!(
            observed_slot_quest_display(Some(1 | 16), &[650], &visible).unwrap(),
            [1, 1]
        );
        assert_eq!(
            observed_slot_quest_display(Some(2), &[], &visible).unwrap(),
            [1, 674, 649, 2635, 2636, 1]
        );
        assert_eq!(
            observed_slot_quest_display(Some(0), &[649], &visible).unwrap(),
            [1, 675, 650, 2635, 2636, 1]
        );
        // A preliminary completed step is not a terminal; unrelated bits are
        // not interpreted. Existing order and duplicate unrelated labels stay.
        assert_eq!(
            observed_slot_quest_display(Some(4 | 8), &[674, 675, 2635], &visible).unwrap(),
            visible
        );
    }

    #[test]
    fn unknown_raw_and_unseen_labels_do_not_create_state() {
        assert_eq!(
            observed_slot_quest_display(None, &[], &[649]),
            Err(ExtraSlotDisplayError::UnknownRaw)
        );
        assert_eq!(
            observed_slot_quest_display(Some(-1), &[], &[649]),
            Err(ExtraSlotDisplayError::OutsideDisplayWidth)
        );
        assert_eq!(
            observed_slot_quest_display(Some(256), &[], &[649]),
            Err(ExtraSlotDisplayError::OutsideDisplayWidth)
        );
        assert!(
            observed_slot_quest_display(Some(19), &[649, 650, 2636], &[])
                .unwrap()
                .is_empty()
        );
    }
}
