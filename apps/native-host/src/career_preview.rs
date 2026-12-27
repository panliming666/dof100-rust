//! Original client-owned career practice room. Never call ordinary dungeon
//! admission, kill credit, fatigue debit, reward or retreat paths here.
use crate::{
    entry_static::TownLiteral, room_loading::RoomRuntime, store::StoreError,
    town_entry::EntryPacket,
};
pub const DUNGEON: u32 = 7142;
pub const ROOM: u32 = 76032;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pass,
    Reject,
    Selector,
    Enter,
    Load,
    State,
    Exit,
    Silent,
}

pub fn in_scope(runtime: &RoomRuntime, opcode: u16, body: &[u8]) -> bool {
    (matches!(opcode, 15 | 16) && body.get(..4) == Some(DUNGEON.to_le_bytes().as_slice()))
        || (runtime.dungeon_id == DUNGEON
            && matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon"))
}

pub fn route(
    runtime: &RoomRuntime,
    current: bool,
    party: u32,
    special: bool,
    opcode: u16,
    body: &[u8],
) -> Action {
    if matches!(opcode, 15 | 16) && body.get(..4) == Some(DUNGEON.to_le_bytes().as_slice()) {
        if !current
            || runtime.phase != "Town"
            || party != 0
            || special
            || (if opcode == 15 {
                body.len() != 4
            } else {
                body.get(4) != Some(&0)
            })
        {
            return Action::Reject;
        }
        return if opcode == 15 {
            Action::Selector
        } else {
            Action::Enter
        };
    }
    if runtime.dungeon_id != DUNGEON
        || !matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
    {
        return Action::Pass;
    }
    match opcode {
        3 | 7 | 1715 | 1270 | 469 | 585 | 433 | 1959 => Action::Pass,
        37 if current && runtime.map_id == ROOM => Action::Load,
        191 if current && body.len() >= 2 => Action::State,
        42 => Action::Exit,
        37 | 191 | 38 | 39 | 41 | 46 | 682 => Action::Silent,
        _ => Action::Reject,
    }
}

pub fn enter(runtime: &mut RoomRuntime) {
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    runtime.dungeon_id = DUNGEON;
    runtime.dungeon_difficulty = 0;
    runtime.map_id = ROOM;
    runtime.room = 0;
    runtime.active_dungeon_route = None;
    runtime.siroco_chain_quest = 0;
    runtime.dungeon_entered_at_ticks = 0;
    runtime.ground_drops.clear();
    runtime.entry_pet_serial = 0;
    runtime.material_run_paid = false;
    runtime.pet_fatigue_paid = 0;
    runtime.settlement_started = false;
    runtime.settlement_published = false;
    runtime.op31_sent = false;
    runtime.cards.card_scroll_ready = false;
    runtime.cards.card_layout_ready = false;
    runtime.cards.round = None;
    runtime.player_dead = false;
    runtime.phase = "DungeonSelect".into();
}

pub fn exit(runtime: &mut RoomRuntime) {
    runtime.town = runtime.pre_dungeon_town;
    runtime.area = runtime.pre_dungeon_area;
    runtime.x = runtime.pre_dungeon_x;
    runtime.y = runtime.pre_dungeon_y;
    runtime.dir = runtime.pre_dungeon_dir;
    runtime.phase = "Town".into();
    runtime.dungeon_id = 0;
    runtime.map_id = 0;
    runtime.player_dead = false;
    runtime.room_load = false;
}

pub fn packet(class: u8, opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body: body.into(),
        compressed: false,
    }
}

/// Source transport expands failed C44 to its native 12-byte ACK before
/// writing. Preview never enters HandleUseStackableAsync, so the original
/// _itemUse request context is absent: the nine trailing bytes are zero.
pub fn rejection(opcode: u16) -> EntryPacket {
    let body = if opcode == 44 {
        crate::pet_rename::item_use_rejection(&[])
    } else {
        vec![0, 20, 0]
    };
    packet(1, opcode, body)
}

pub fn selector() -> [EntryPacket; 2] {
    [packet(1, 15, vec![1, 1, 0]), packet(0, 27, vec![0; 47])]
}

pub fn entry_head(id: u16) -> [EntryPacket; 2] {
    let [lo, hi] = id.to_le_bytes();
    [
        packet(0, 9, vec![1, 0, 15, 39, 0, 0, 99, 14, 0, 3, 0]),
        packet(1, 16, vec![1, 3, lo, hi]),
    ]
}

pub fn info() -> EntryPacket {
    let mut body = DUNGEON.to_le_bytes().to_vec();
    body.extend([0, 0, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 12, 0, 0, 0]);
    body.extend(u32::MAX.to_le_bytes());
    body.extend([0; 14]);
    packet(0, 28, body)
}

/// Original Random.Shared.Next() is uniform over [0, Int32.MaxValue).
pub fn random_seed() -> Result<u32, StoreError> {
    loop {
        let mut draw = [0; 4];
        getrandom::fill(&mut draw).map_err(|_| StoreError::Unavailable)?;
        let seed = u32::from_le_bytes(draw) & 0x7fff_ffff;
        if seed < i32::MAX as u32 {
            return Ok(seed);
        }
    }
}

pub fn start_map(seed: u32) -> EntryPacket {
    let mut body = vec![0, 0, 0];
    body.extend(seed.to_le_bytes());
    body.extend([2, 0, 1, 0, 0, 0, 1]);
    body.extend(ROOM.to_le_bytes());
    body.extend([0, 0, 0, 0, 255]);
    packet(0, 29, body)
}

pub fn town_marker() -> EntryPacket {
    packet(0, 120, TownLiteral::N120.body())
}

pub fn actor_state(id: u16, body: &[u8]) -> EntryPacket {
    let [lo, hi] = id.to_le_bytes();
    packet(0, 170, vec![lo, hi, body[0], body[1]])
}

/// Send boundaries matter: a failed initial C37 ACK leaves DungeonSelect,
/// while a failed N30 after the ACK leaves Dungeon.
pub fn publish_load(
    runtime: &mut RoomRuntime,
    mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    send(packet(1, 37, [1]))?;
    if runtime.phase != "Dungeon" {
        runtime.phase = "Dungeon".into();
        send(packet(0, 30, [0; 5]))?;
    }
    Ok(())
}

/// Source flips this marker only after the successfully published main bag.
pub fn publish_profile(
    runtime: &mut RoomRuntime,
    profile: impl IntoIterator<Item = EntryPacket>,
    mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for (index, packet) in profile.into_iter().enumerate() {
        send(packet)?;
        if index == 7 {
            runtime.backpack_init_sent = true;
        }
    }
    Ok(())
}

pub fn publish_return_location(
    runtime: &mut RoomRuntime,
    row: &crate::store::CharacterRecord,
    mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for packet in crate::town_exit::location_packets(row, &runtime.exit_view()) {
        send(packet)?;
    }
    runtime.need_town_avatar_resend = true;
    runtime.town_avatar_refresh_pending = true;
    send(packet(1, 42, [1]))
}
