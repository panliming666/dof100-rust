//! fd72 main-sort restoration follows the successful ACK20, before quest561.
//! Personal cargo and talisman sorting deliberately have no restoration hook.
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};

pub fn after_ack<E: From<StoreError>>(
    main: bool,
    packet: &EntryPacket,
    selected: impl FnOnce() -> Result<CharacterRecord, StoreError>,
    emit: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    if !main || packet.class != 1 || packet.opcode != 20 || packet.body.first() != Some(&1) {
        return Ok(());
    }
    crate::bag_protection_replay::replay(&selected()?.state_json, emit)
}
