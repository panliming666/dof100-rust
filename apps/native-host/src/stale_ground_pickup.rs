//! fd72's rejection after a published ground instance was found. The source
//! outer owner and special-mode guards run first. Unknown keys and valid
//! pickups remain the responsibility of their existing handlers.
use crate::{room_loading::RoomRuntime, store::CharacterRecord, town_entry::EntryPacket};

pub fn rejected(
    runtime: &RoomRuntime,
    selected: Option<&CharacterRecord>,
    account: Option<&str>,
    body: &[u8],
) -> Option<EntryPacket> {
    let key = u32::from_le_bytes(body.get(..4)?.try_into().ok()?);
    let drop = runtime.ground_drops.get(&key)?;
    if runtime.phase == "Dungeon"
        && selected.is_some_and(|row| Some(row.account_id.as_str()) == account)
        && drop.map == runtime.map_id
    {
        return None;
    }
    Some(EntryPacket {
        class: 1,
        opcode: 43,
        body: vec![0, 22, 0],
        compressed: false,
    })
}
