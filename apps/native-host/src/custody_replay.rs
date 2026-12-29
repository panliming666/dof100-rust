//! fd72 custody call sites restore protection immediately after main13.
//! General-main rejection resyncs bypass the original helper and do not replay.
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
#[derive(Clone, Copy)]
pub enum Route {
    Main,
    Storage,
}
pub fn after_main<E: From<StoreError>>(
    route: Route,
    accepted: bool,
    packet: &EntryPacket,
    selected: impl FnOnce() -> Result<CharacterRecord, StoreError>,
    emit: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    if packet.class != 0
        || packet.opcode != 13
        || packet.compressed
        || packet.body.first() != Some(&0)
        || matches!(route, Route::Main) && !accepted
    {
        return Ok(());
    }
    crate::bag_protection_replay::replay(&selected()?.state_json, emit)
}
