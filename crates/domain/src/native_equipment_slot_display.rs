//! Original equipment display index mapping, read-only.
//! C# CharStore.cs 471481ee ActorSlotForEquipSlot and
//! CharStore.Vagabond.cs b579c218 OffHandSlot=25.

const DISPLAY_SLOTS: [u8; 15] = [12, 15, 14, 18, 16, 17, 13, 22, 23, 25, 19, 20, 21, 11, 24];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EquipmentSlotDisplay {
    pub observed_internal: u8,
    pub display_index: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EquipmentSlotDisplayError {
    UnknownInternal,
    UnsupportedInternal,
}

/// Source one-way display lookup for a supplied observed internal
/// equipment slot. Unknown inputs are rejected; the original generic
/// passthrough branch is not used. This is not a request decoder,
/// equipment classification, permission, actual wear or state change.
pub fn observe_equipment_display_slot(
    raw_internal: Option<i32>,
) -> Result<EquipmentSlotDisplay, EquipmentSlotDisplayError> {
    let raw = raw_internal.ok_or(EquipmentSlotDisplayError::UnknownInternal)?;
    if !(11..=25).contains(&raw) {
        return Err(EquipmentSlotDisplayError::UnsupportedInternal);
    }
    let observed_internal = raw as u8;
    Ok(EquipmentSlotDisplay {
        observed_internal,
        display_index: DISPLAY_SLOTS[usize::from(observed_internal - 11)],
    })
}
