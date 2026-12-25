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
