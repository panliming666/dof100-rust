//! Ordinary solo tutorial dungeon profile assembled from live native records.
use crate::{
    arad_catalog::AradCatalog,
    entry_actor::{ActorContext, dungeon_detailed_actor, dungeon_scene_actor},
    entry_static::{TownLiteral, town86_body},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};

fn packet(opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body: body.into(),
        compressed: false,
    }
}

pub fn profile(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    now: i64,
    dungeon: u32,
    mut permission: Vec<u8>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let target = permission.get_mut(2..6).ok_or(StoreError::InvalidRecord)?;
    target.copy_from_slice(&dungeon.to_le_bytes());
    let mut out = vec![
        packet(5, permission),
        packet(105, vec![0]),
        packet(2, dungeon_scene_actor(row, context, now)?),
        packet(13, TownLiteral::ItemHead13.body()),
        packet(1437, TownLiteral::N1437.body()),
        packet(13, vec![47, 0, 0]),
        packet(2, dungeon_detailed_actor(row, context, now)?),
        packet(13, crate::inventory::main_bag_body(snapshot, row, now)?),
        packet(13, vec![7, 0, 0]),
        packet(13, vec![31, 0, 0]),
        packet(13, crate::medal_rune::medal_inventory(row)?),
        packet(13, crate::medal_rune::talisman_inventory(row)?),
    ];
    for body in crate::medal_rune::worn_updates(row)? {
        out.push(packet(14, body));
    }
    out.push(packet(13, vec![48, 0, 0]));
    out.push(packet(205, vec![0, 0]));
    for literal in [
        TownLiteral::Dungeon537Part0,
        TownLiteral::Dungeon537Part1,
        TownLiteral::Dungeon537Part2,
        TownLiteral::Dungeon537Part3,
    ] {
        out.push(packet(literal.opcode(), literal.body()));
    }
    out.push(packet(1947, vec![0; 3]));
    out.push(packet(
        14,
        include_bytes!("../resources/native-entry/ItemUpdate14A.bin").to_vec(),
    ));
    out.push(packet(
        14,
        include_bytes!("../resources/native-entry/ItemUpdate14B.bin").to_vec(),
    ));
    out.push(packet(1617, TownLiteral::N1617.body()));
    out.push(packet(86, town86_body(row.id)));
    out.push(packet(251, TownLiteral::N251.body()));
    for skin in crate::skins::skin_packets(
        row,
        AradCatalog::pinned()?,
        crate::skins::read_emotes(&snapshot.globals, &row.account_id).as_ref(),
    )? {
        out.push(packet(skin.opcode, skin.body));
    }
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    for packet in &mut out {
        craft.project_packet(packet.class, packet.opcode, &mut packet.body)?;
    }
    Ok(out)
}
