//! Native ordinary town avatar bag/worn swaps, including instance-bound dye
//! and buff-switch references. A loaded ordinary solo dungeon permits only the
//! same owner's existing worn avatar to move to an empty avatar-bag position.
use crate::{
    avatar_inventory::{self, Avatar},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    first_list: u8,
    first: u16,
    first_code: u32,
    second_list: u8,
    second: u16,
    second_code: u32,
    count: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 28 || (body[0] != 1 && body[11] != 1) {
        return None;
    }
    if matches!(body[0], 2 | 12) || matches!(body[11], 2 | 12) {
        return None;
    }
    Some(Request {
        first_list: body[0],
        first: u16::from_le_bytes(body[1..3].try_into().ok()?),
        first_code: u32::from_le_bytes(body[3..7].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
        second_list: body[11],
        second: u16::from_le_bytes(body[12..14].try_into().ok()?),
        second_code: u32::from_le_bytes(body[14..18].try_into().ok()?),
    })
}
fn code_matches(code: u32, item: i64) -> bool {
    i64::from(if code == u32::MAX { 0 } else { code }) == item
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn position(slot: i32, last: i32, item: i64) -> bool {
    slot >= 0 && (slot <= last || slot <= 511 && item > 0)
}
fn empty_avatar(slot: i32) -> Avatar {
    Avatar {
        slot,
        item: 0,
        period: 3,
        started: 0,
        count: 0,
        ability: 0,
    }
}
fn slot_avatar(bag: &[Avatar], slot: i32) -> Avatar {
    bag.iter()
        .find(|a| a.slot == slot)
        .cloned()
        .unwrap_or_else(|| empty_avatar(slot))
}
fn unique(bag: &[Avatar]) -> bool {
    bag.iter().map(|a| a.slot).collect::<BTreeSet<_>>().len() == bag.len()
}
fn free(bag: &[Avatar], last: i32) -> Option<i32> {
    (0..=last).find(|slot| !bag.iter().any(|a| a.slot == *slot))
}
fn write_bag(state: &mut Value, bag: &mut [Avatar]) {
    bag.sort_by_key(|a| a.slot);
    state["avatar_inventory"] = json!(
        bag.iter()
            .map(|a| json!([a.slot, a.item, a.period, a.started, a.count, a.ability]))
            .collect::<Vec<_>>()
    );
}
fn write_worn(state: &mut Value, worn: &mut [Avatar]) {
    worn.sort_by_key(|a| a.slot);
    state["worn_avatars"] = json!(
        worn.iter()
            .map(|a| json!([a.slot, a.item, a.period, a.started, a.ability]))
            .collect::<Vec<_>>()
    );
}
fn exchange_tints(
    state: &mut Value,
    incoming: i32,
    outgoing: i32,
    returned: i32,
) -> Result<(), StoreError> {
    let Some(value) = state.get_mut("avatar_dyes").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let map = value.as_object_mut().ok_or_else(invalid)?;
    if map.is_empty() {
        return Ok(());
    }
    // Dictionary.Remove followed by assignment reuses freed entry indexes
    // in LIFO order in the source. Preserve the resulting serialized order.
    let mut entries = std::mem::take(map)
        .into_iter()
        .map(Some)
        .collect::<Vec<_>>();
    let mut freed = Vec::new();
    let mut remove = |key: i32| {
        let key = key.to_string();
        let index = entries
            .iter()
            .position(|v| v.as_ref().is_some_and(|(k, _)| *k == key))?;
        freed.push(index);
        entries[index]
            .take()
            .map(|(_, v)| v)
            .filter(|v| !v.is_null())
    };
    let a = remove(incoming);
    let b = remove(outgoing);
    let _ = remove(returned);
    let mut add = |key: i32, value: Value| {
        let entry = Some((key.to_string(), value));
        if let Some(index) = freed.pop() {
            entries[index] = entry;
        } else {
            entries.push(entry);
        }
    };
    if let Some(a) = a {
        add(outgoing, a);
    }
    if let Some(b) = b {
        add(returned, b);
    }
    map.extend(entries.into_iter().flatten());
    if map.is_empty() {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("avatar_dyes");
    }
    Ok(())
}
struct Plan {
    row: CharacterRecord,
    destination: u16,
    worn_actor: Option<u8>,
    changed: Vec<u16>,
}
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    if r.count > 1 || r.first == u16::MAX {
        return Ok(None);
    }
    let mut state = row.state()?;
    let mut bag = avatar_inventory::read_bag(&state);
    let original_bag = bag.clone();
    if !unique(&bag) {
        return Ok(None);
    }
    let last = 119 + i32::from(avatar_inventory::extra_slots(&state));
    if last > 119 {
        state["avatar_expansion_stage"] = json!((last - 119) / 8);
    }
    let auto = r.second == u16::MAX;
    let first = i32::from(r.first);
    let second = i32::from(r.second);
    let mut changed = Vec::new();
    let (moved, destination, worn_actor) = if r.first_list == 1 && r.second_list == 1 {
        if auto || first == second {
            return Ok(None);
        }
        let a = slot_avatar(&bag, first);
        let b = slot_avatar(&bag, second);
        if !position(first, last, a.item)
            || !position(second, last, b.item)
            || !code_matches(r.first_code, a.item)
            || !code_matches(r.second_code, b.item)
            || a.item == 0 && b.item == 0
            || a.count > 1
            || b.count > 1
        {
            return Ok(None);
        }
        bag.retain(|p| p.slot != first && p.slot != second);
        let moved = if a.item > 0 { a.item } else { b.item };
        if a.item > 0 {
            bag.push(Avatar { slot: second, ..a });
        }
        if b.item > 0 {
            bag.push(Avatar { slot: first, ..b });
        }
        exchange_tints(&mut state, first, second, first)?;
        crate::skill_switch_projection::relocate_avatar_refs(
            &mut state, row, r.first, 1, r.second, r.first,
        )?;
        changed.extend([r.first, r.second]);
        (moved, r.second, None)
    } else {
        let worn_first = matches!(r.first_list, 3 | 17);
        if if worn_first {
            r.second_list != 1
        } else {
            r.first_list != 1 || !matches!(r.second_list, 3 | 17)
        } {
            return Ok(None);
        }
        let slot = if worn_first {
            if auto {
                let Some(slot) = free(&bag, last) else {
                    return Ok(None);
                };
                slot
            } else {
                second
            }
        } else {
            first
        };
        let incoming = slot_avatar(&bag, slot);
        if !position(slot, last, incoming.item) {
            return Ok(None);
        }
        let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
        let actor = if worn_first {
            r.first
        } else if auto {
            let Some(slot) = catalog.avatar_slot(incoming.item) else {
                return Ok(None);
            };
            u16::from(slot)
        } else {
            r.second
        };
        if actor > 11 {
            return Ok(None);
        }
        let actor = actor as u8;
        let part = i32::from(crate::worn_inventory::internal_slot(actor));
        if part == 24
            && state
                .get("ex_equip_slot_stat")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                & 8
                == 0
        {
            return Ok(None);
        }
        let mut eq = state
            .get("equipment")
            .and_then(Value::as_array)
            .ok_or_else(invalid)?
            .iter()
            .filter_map(|row| {
                let a = row.as_array()?;
                if a.len() != 2 {
                    return None;
                }
                let slot = i32::try_from(a[0].as_i64()?).ok()?;
                let item = u32::try_from(a[1].as_i64()?).ok()?;
                (((0..=25).contains(&slot) || slot == 32) && item > 0).then_some((slot, item))
            })
            .collect::<Vec<_>>();
        let mut worn = avatar_inventory::read_worn(&state);
        if eq.iter().filter(|e| e.0 == part).count() > 1
            || worn.iter().filter(|a| a.slot == part).count() > 1
        {
            return Ok(None);
        }
        let outgoing = eq
            .iter()
            .find(|e| e.0 == part)
            .map_or(0, |e| i64::from(e.1));
        let details = slot_avatar(&worn, part);
        let fits = |item| {
            catalog
                .avatar_slot(item)
                .is_some_and(|slot| i32::from(slot) == part || part == 24 && slot == 9)
        };
        if outgoing == 0 && incoming.item == 0
            || details.item != 0 && details.item != outgoing
            || !code_matches(
                r.first_code,
                if worn_first { outgoing } else { incoming.item },
            )
            || !auto
                && !code_matches(
                    r.second_code,
                    if worn_first { incoming.item } else { outgoing },
                )
            || outgoing > 0 && !fits(outgoing)
        {
            return Ok(None);
        }
        if incoming.item > 0
            && (!fits(incoming.item)
                || incoming.item >= i64::from(u32::MAX)
                || !catalog.avatar_allowed(
                    row,
                    incoming.item,
                    if part == 24 { 9 } else { actor },
                    incoming.ability,
                )
                || avatar_inventory::expiry(incoming.period, incoming.started, now)?.0 == u32::MAX)
        {
            return Ok(None);
        }
        changed.push(slot as u16);
        let returned = if incoming.count > 1 && outgoing > 0 {
            let Some(slot) = free(&bag, last) else {
                return Ok(None);
            };
            changed.push(slot as u16);
            slot
        } else {
            slot
        };
        eq.retain(|e| e.0 != part);
        worn.retain(|a| a.slot != part);
        let moved = if incoming.item > 0 {
            incoming.item
        } else {
            outgoing
        };
        let incoming_item = incoming.item;
        if incoming.item > 0 {
            bag.retain(|a| a.slot != slot);
            if incoming.count > 1 {
                bag.push(Avatar {
                    count: incoming.count - 1,
                    ..incoming.clone()
                });
            }
            eq.push((part, incoming.item as u32));
            worn.push(Avatar {
                slot: part,
                count: 1,
                ..incoming
            });
        }
        if outgoing > 0 {
            bag.push(Avatar {
                slot: returned,
                item: outgoing,
                period: if details.item == 0 { 3 } else { details.period },
                started: if details.item == 0 {
                    now
                } else {
                    details.started
                },
                count: 1,
                ability: details.ability,
            });
        }
        eq.sort_by_key(|e| e.0);
        state["equipment"] = json!(
            eq.iter()
                .map(|(slot, item)| json!([slot, item]))
                .collect::<Vec<_>>()
        );
        write_worn(&mut state, &mut worn);
        exchange_tints(&mut state, slot, 65536 + part, returned)?;
        state = serde_json::from_str(&crate::clone_visual::exchange(
            row,
            &crate::source_state_json::state(&state)?,
            part,
            incoming_item,
            outgoing,
        )?)
        .map_err(|_| invalid())?;
        crate::skill_switch_projection::relocate_avatar_refs(
            &mut state,
            row,
            slot as u16,
            3,
            u16::from(actor),
            returned as u16,
        )?;
        (
            moved,
            if worn_first {
                slot as u16
            } else {
                u16::from(actor)
            },
            Some(actor),
        )
    };
    if !unique(&bag) || moved <= 0 || moved >= i64::from(u32::MAX) {
        return Ok(None);
    }
    crate::avatar_sort::drag(
        &mut state,
        &original_bag,
        &bag,
        i32::from(changed[0]),
        worn_actor.is_none().then_some(second),
    );
    write_bag(&mut state, &mut bag);
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    Ok(Some(Plan {
        row: next,
        destination,
        worn_actor,
        changed,
    }))
}
/// A live normal base room, not a loading, dead, completed or special visit.
pub(crate) fn loaded_ordinary_dungeon(runtime: &crate::room_loading::RoomRuntime) -> bool {
    runtime.phase == "Dungeon"
        && runtime.dungeon_entered_at_ticks > 0
        && runtime.map_id != 0
        && runtime.pending_room.is_none()
        && !runtime.room_load
        && !runtime.player_dead
        && !runtime.settlement_started
        && !runtime.settlement_published
        && !runtime.need_town_avatar_resend
        && runtime.active_dungeon_route.is_none()
        && !runtime.campaign86
        && runtime.tournament_choices.is_none()
        && runtime.siroco_chain_quest == 0
        && runtime.hell86.is_none()
        && runtime.wisdom.is_none()
        && runtime
            .loaded_rooms
            .iter()
            .any(|room| room[2] == runtime.map_id)
        && crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
        && crate::ordinary_catalog::base_map(runtime.dungeon_id, runtime.map_id).unwrap_or(false)
}

fn complete_avatar_rows(state: &Value, key: &str, n: usize, width: usize) -> bool {
    state.get(key).is_none_or(|value| {
        value.is_null() && n == 0
            || value.as_array().is_some_and(|rows| {
                rows.len() == n
                    && rows.iter().all(|row| {
                        row.as_array().is_some_and(|row| {
                            row.len() == width && row.iter().all(|field| field.as_i64().is_some())
                        })
                    })
            })
    })
}

fn plan_dungeon_unequip(
    row: &CharacterRecord,
    r: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    if !matches!(r.first_list, 3 | 17) || r.second_list != 1 || r.first > 11 {
        return Ok(None);
    }
    let state = row.state()?;
    let bag = avatar_inventory::read_bag(&state);
    let worn = avatar_inventory::read_worn(&state);
    if !complete_avatar_rows(&state, "avatar_inventory", bag.len(), 6)
        || !complete_avatar_rows(&state, "worn_avatars", worn.len(), 5)
        || !unique(&bag)
        || !unique(&worn)
    {
        return Ok(None);
    }
    let part = i32::from(crate::worn_inventory::internal_slot(r.first as u8));
    let Some(existing) = worn.iter().find(|item| item.slot == part) else {
        // Unlike the legacy town path, a dungeon move must preserve a real
        // stored duration and option; no synthetic worn metadata is allowed.
        return Ok(None);
    };
    // An already worn, expired avatar may be returned to the bag, not worn
    // again. Keep the strict expiry calculation and require a real,
    // representable deadline before moving an expired record.
    let (remaining, deadline) = avatar_inventory::expiry(existing.period, existing.started, now)?;
    if remaining == u32::MAX
        && (existing.started <= 0
            || existing
                .started
                .checked_add(avatar_inventory::duration(existing.period))
                != Some(i64::from(deadline)))
    {
        return Ok(None);
    }
    let Some(equipment) = state.get("equipment").and_then(Value::as_array) else {
        return Ok(None);
    };
    if equipment.iter().any(|pair| {
        pair.as_array().is_none_or(|pair| {
            pair.len() != 2
                || pair[0]
                    .as_i64()
                    .is_none_or(|slot| !(0..=25).contains(&slot) && slot != 32)
                || pair[1]
                    .as_u64()
                    .is_none_or(|item| item == 0 || item >= u64::from(u32::MAX))
        })
    }) {
        return Ok(None);
    }
    let last = 119 + i32::from(avatar_inventory::extra_slots(&state));
    let slot = if r.second == u16::MAX {
        let Some(slot) = free(&bag, last) else {
            return Ok(None);
        };
        slot
    } else {
        i32::from(r.second)
    };
    if !(0..=last).contains(&slot) || bag.iter().any(|item| item.slot == slot) {
        return Ok(None);
    }
    // The normal avatar lock reader regards the presence of a key as locked.
    // Do not reinterpret unknown or protected positions in the new path.
    if state
        .get("avatar_locks")
        .filter(|value| !value.is_null())
        .is_some_and(|value| {
            value.as_object().is_none_or(|locks| {
                [slot, part, 65536 + part]
                    .iter()
                    .any(|key| locks.contains_key(&key.to_string()))
            })
        })
        || state
            .get(crate::bag_protection::POSITION)
            .filter(|value| !value.is_null())
            .is_some_and(|value| {
                value
                    .as_object()
                    .is_none_or(|locks| locks.contains_key(&(65536 + slot).to_string()))
            })
    {
        return Ok(None);
    }
    // Use the existing checked ordinary move: item identity, slot, count,
    // avatar category, tints, clone, switch references and storage stay shared.
    plan(row, r, now)
}

pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) committed_before: Option<NativeAccountSnapshot>,
    pub(crate) packets: Vec<EntryPacket>,
    pub(crate) worn: bool,
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) loaded_ordinary_dungeon: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let reject = || {
        let mut fail = vec![0, 2, 0, r.first_list, r.second_list];
        fail.extend(r.first_code.to_le_bytes());
        Outcome {
            prepared: None,
            committed_before: None,
            packets: vec![packet(1, 19, fail)],
            worn: false,
        }
    };
    let dungeon = c.phase == "Dungeon" && c.loaded_ordinary_dungeon;
    let Some(selected) = selected.filter(|_| c.current && (c.phase == "Town" || dungeon)) else {
        return Ok(reject());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(reject());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(reject());
    }
    let plan = if dungeon {
        plan_dungeon_unequip(&row, r, c.now)?
    } else {
        plan(&row, r, c.now)?
    };
    let Some(plan) = plan else {
        return Ok(reject());
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    let mut ack = vec![1, r.first_list];
    ack.extend(r.first.to_le_bytes());
    ack.extend(r.count.to_le_bytes());
    ack.push(r.second_list);
    ack.extend(plan.destination.to_le_bytes());
    let mut packets = vec![packet(1, 19, ack)];
    if dungeon {
        // The normal dungeon path updates only this person's inventory and
        // changed avatar position. Special appearance slots complete on the
        // ordinary confirmation, without rebuilding the live combat actor.
        if let Some(actor) = plan.worn_actor {
            append_dungeon_unequip_projection(
                &mut packets,
                &saved.character,
                actor,
                &plan.changed,
                c.now,
            )?;
        }
        return Ok(Outcome {
            prepared: Some(saved),
            committed_before: Some(snapshot),
            packets,
            worn: plan.worn_actor.is_some(),
        });
    }
    for slot in plan.changed {
        packets.push(packet(
            0,
            14,
            avatar_inventory::bag_delta(&saved.character, slot, c.now)?,
        ));
    }
    packets.extend(crate::avatar_sort::pins(&saved.character)?);
    if let Some(actor) = plan.worn_actor {
        let profile =
            crate::adventure::NativeAdventureProfile::from_snapshot(&saved.snapshot, c.now)?;
        let premium = crate::premium_state::PremiumView::read(
            &saved.snapshot.globals,
            &saved.character.account_id,
        )?;
        let facts = crate::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: premium.skill_contract(c.now),
            speech_standing: crate::social_state::standing(
                &saved.snapshot.globals,
                &saved.character.account_id,
                i32::from(saved.character.id),
            )?,
            guild_id: c.guild.0,
            guild_group: c.guild.1,
        };
        append_worn_projection(&mut packets, &saved.character, &facts, actor, c.now)?;
    }
    Ok(Outcome {
        prepared: Some(saved),
        committed_before: Some(snapshot),
        packets,
        worn: plan.worn_actor.is_some(),
    })
}

fn append_dungeon_unequip_projection(
    packets: &mut Vec<EntryPacket>,
    row: &CharacterRecord,
    actor: u8,
    changed: &[u16],
    now: i64,
) -> Result<(), StoreError> {
    if matches!(actor, 9..=11) {
        return Ok(());
    }
    packets.push(packet(0, 13, avatar_inventory::bag_body(row, now)?));
    for &slot in changed {
        packets.push(packet(0, 14, avatar_inventory::bag_delta(row, slot, now)?));
    }
    packets.extend(crate::avatar_sort::pins(row)?);
    append_worn_delta(packets, row, actor, now)
}

fn append_worn_projection(
    packets: &mut Vec<EntryPacket>,
    row: &CharacterRecord,
    facts: &crate::entry_actor::ActorContext<'_>,
    actor: u8,
    now: i64,
) -> Result<(), StoreError> {
    packets.push(packet(
        0,
        2,
        crate::entry_actor::scene_actor(row, facts, now)?,
    ));
    packets.push(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, facts, true, now)?,
    ));
    // Native Mode1 and ACK19 own weapon avatar slot 10. A later list-3
    // N14 (even an empty row) can leave the dungeon actor unarmed.
    // Keep the bag delta and both actor views, including real weapon 12.
    if actor == 10 {
        return Ok(());
    }
    append_worn_delta(packets, row, actor, now)
}

fn append_worn_delta(
    packets: &mut Vec<EntryPacket>,
    row: &CharacterRecord,
    actor: u8,
    now: i64,
) -> Result<(), StoreError> {
    let state = row.state()?;
    let item = crate::roster::equipment_for_client(&state, now)?
        .iter()
        .find(|(slot, _)| *slot == actor)
        .map_or(0, |(_, item)| *item);
    let mut worn = crate::worn_inventory::worn_update(
        &state,
        actor,
        crate::worn_inventory::internal_slot(actor),
        item,
    )?;
    // The native list3 avatar delta uses uint.MaxValue for its equipped
    // value, two empty blocks and the linked appearance. A cleared
    // slot retains the ordinary 153-byte zero-count row.
    if item > 0 {
        if worn.len() != 156 {
            return Err(invalid());
        }
        worn[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        worn.extend([0; 8]);
        worn.extend(crate::clone_visual::detailed_link(row, actor, item)?);
    }
    packets.push(packet(0, 14, worn));
    Ok(())
}

#[cfg(test)]
mod tint_exchange_tests {
    use super::*;
    fn actor_context() -> crate::entry_actor::ActorContext<'static> {
        crate::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: 1,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        }
    }

    #[test]
    fn loaded_dungeon_avatar_move_requires_existing_normal_room() {
        let valid = crate::room_loading::RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: 3,
            map_id: 58548,
            dungeon_entered_at_ticks: 1,
            loaded_rooms: vec![[0, 1, 58548]],
            ..Default::default()
        };
        assert!(loaded_ordinary_dungeon(&valid));
        for changed in [
            crate::room_loading::RoomRuntime {
                phase: "Town".into(),
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                pending_room: Some([0, 1, 58548]),
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                room_load: true,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                player_dead: true,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                settlement_started: true,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                settlement_published: true,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                need_town_avatar_resend: true,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                loaded_rooms: vec![],
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                dungeon_entered_at_ticks: 0,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                map_id: 58547,
                loaded_rooms: vec![[0, 1, 58547]],
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                siroco_chain_quest: 1,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                active_dungeon_route: Some(json!({})),
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                campaign86: true,
                ..valid.clone()
            },
            crate::room_loading::RoomRuntime {
                tournament_choices: Some([1, 1]),
                ..valid.clone()
            },
        ] {
            assert!(!loaded_ordinary_dungeon(&changed));
        }
    }

    #[test]
    fn ordinary_dungeon_avatar_unequip_preserves_physical_items_and_only_updates_own_bag() {
        let now = 1_800_000_000;
        let original = json!({
            "equipment":[[3,101500008],[11,101030782]],
            "skills":[[1,1,0]],
            "worn_avatars":[[3,101500008,1,now-3600,0]],
            "avatar_inventory":[[7,101500807,3,now-120,1,0]],
            "gold":300,
            "avatar_locks":{"7":true}
        });
        let row = CharacterRecord {
            id: 1,
            account_id: "avatar-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 86,
            job: 0,
            state_json: original.to_string(),
            other: Default::default(),
        };
        let request = Request {
            first_list: 3,
            first: 3,
            first_code: 101500008,
            second_list: 1,
            second: 4,
            second_code: 0,
            count: 1,
        };
        for destination in [4, u16::MAX] {
            let actual = plan_dungeon_unequip(
                &row,
                Request {
                    second: destination,
                    ..request
                },
                now,
            )
            .unwrap()
            .unwrap();
            let slot = if destination == u16::MAX { 0 } else { 4 };
            assert_eq!(actual.destination, slot);
            let state = actual.row.state().unwrap();
            assert_eq!(state["equipment"], json!([[11, 101030782]]));
            assert_eq!(state["worn_avatars"], json!([]));
            assert_eq!(
                state["avatar_inventory"],
                json!([
                    [slot, 101500008, 1, now - 3600, 1, 0],
                    [7, 101500807, 3, now - 120, 1, 0]
                ])
            );
            for key in ["skills", "gold", "avatar_locks"] {
                assert_eq!(state[key], original[key]);
            }
            let mut updates = Vec::new();
            append_dungeon_unequip_projection(&mut updates, &actual.row, 3, &actual.changed, now)
                .unwrap();
            assert_eq!(
                updates[0].body,
                avatar_inventory::bag_body(&actual.row, now).unwrap()
            );
            assert_eq!(
                updates[1].body,
                avatar_inventory::bag_delta(&actual.row, slot, now).unwrap()
            );
            assert_eq!(
                updates.iter().filter(|update| update.opcode == 13).count(),
                1
            );
            assert!(
                updates
                    .iter()
                    .all(|update| (update.class, update.opcode) != (0, 2))
            );
            for actor in [9, 10, 11] {
                let mut updates = Vec::new();
                append_dungeon_unequip_projection(
                    &mut updates,
                    &actual.row,
                    actor,
                    &actual.changed,
                    now,
                )
                .unwrap();
                assert!(updates.is_empty());
            }
        }
        for rejected in [
            Request {
                second: 7,
                second_code: 101500807,
                ..request
            },
            Request {
                first_list: 1,
                second_list: 3,
                ..request
            },
            Request {
                first_code: 101500807,
                ..request
            },
            Request {
                second: 512,
                ..request
            },
        ] {
            assert!(plan_dungeon_unequip(&row, rejected, now).unwrap().is_none());
        }
        for started in [now - 7 * 86400, now - 8 * 86400] {
            let mut expired = original.clone();
            expired["worn_avatars"][0][3] = json!(started);
            let expired_row = CharacterRecord {
                state_json: expired.to_string(),
                ..row.clone()
            };
            let actual = plan_dungeon_unequip(&expired_row, request, now)
                .unwrap()
                .unwrap();
            let state = actual.row.state().unwrap();
            assert_eq!(state["equipment"], json!([[11, 101030782]]));
            assert_eq!(state["worn_avatars"], json!([]));
            assert_eq!(
                state["avatar_inventory"],
                json!([
                    [4, 101500008, 1, started, 1, 0],
                    [7, 101500807, 3, now - 120, 1, 0]
                ])
            );
            assert_eq!(
                avatar_inventory::expiry(1, started, now).unwrap(),
                (u32::MAX, (started + 7 * 86400) as u32)
            );
            for key in ["skills", "gold", "avatar_locks"] {
                assert_eq!(state[key], expired[key]);
            }
            // The existing ordinary move still denies wearing an expired item.
            let rewear = Request {
                first_list: 1,
                first: 4,
                first_code: 101500008,
                second_list: 3,
                second: 3,
                second_code: 0,
                count: 1,
            };
            assert!(plan(&actual.row, rewear, now).unwrap().is_none());
            assert!(
                plan_dungeon_unequip(&actual.row, request, now)
                    .unwrap()
                    .is_none()
            );
            for key in ["4", "3", "65539"] {
                let mut state = expired.clone();
                state["avatar_locks"][key] = json!(true);
                let locked = CharacterRecord {
                    state_json: state.to_string(),
                    ..row.clone()
                };
                assert!(
                    plan_dungeon_unequip(&locked, request, now)
                        .unwrap()
                        .is_none()
                );
            }
        }
        for state in [
            json!({
                "equipment":original["equipment"], "skills":original["skills"],
                "worn_avatars":original["worn_avatars"], "avatar_inventory":original["avatar_inventory"],
                "avatar_locks":{"4":false}
            }),
            json!({
                "equipment":original["equipment"], "skills":original["skills"],
                "worn_avatars":original["worn_avatars"], "avatar_inventory":[[4]]
            }),
            json!({
                "equipment":original["equipment"], "skills":original["skills"],
                "worn_avatars":[[3,101500008,1,0,0]], "avatar_inventory":original["avatar_inventory"]
            }),
            json!({
                "equipment":original["equipment"], "skills":original["skills"],
                "worn_avatars":[], "avatar_inventory":original["avatar_inventory"]
            }),
        ] {
            let changed = CharacterRecord {
                state_json: state.to_string(),
                ..row.clone()
            };
            assert!(
                plan_dungeon_unequip(&changed, request, now)
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(row.state().unwrap(), original);
    }

    #[test]
    fn weapon_clone_inherits_slot10_style_and_keeps_weapon_and_skin() {
        if !crate::campaign86::s_profile() {
            return;
        }
        let now = 1_800_000_000;
        let weapon = 101030782u32;
        let donor = 101600009u32;
        let first = 101501732u32;
        let second = 401500112u32;
        let mut row = CharacterRecord {
            id: 1,
            account_id: "weapon-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 86,
            job: 0,
            other: Default::default(),
            state_json: json!({
                "equipment":[[10,donor],[11,weapon]],"skills":[[1,1,0]],
                "worn_avatars":[[10,donor,3,now,0]],
                "avatar_inventory":[[1,first,3,now,1,0],[2,second,3,now,1,0]],
            })
            .to_string(),
        };
        let contains = |body: &[u8], slot: u8, item: u32| {
            body.windows(5)
                .any(|r| r[0] == slot && r[1..] == item.to_le_bytes())
        };
        for (slot, incoming, current) in [(1, first, donor), (2, second, first)] {
            row = plan(
                &row,
                Request {
                    first_list: 1,
                    first: slot,
                    first_code: incoming,
                    second_list: 3,
                    second: 10,
                    second_code: current,
                    count: 1,
                },
                now,
            )
            .unwrap()
            .unwrap()
            .row;
            let state = row.state().unwrap();
            assert_eq!(state["equipment"], json!([[10, incoming], [11, weapon]]));
            assert_eq!(state["avatar_inventory"][0][1], donor);
            assert_eq!(
                crate::clone_visual::visual(&row, 10, incoming.into()).unwrap(),
                donor
            );
            let roster = crate::roster::roster_body(std::slice::from_ref(&row), 1, now).unwrap();
            assert!(contains(&roster, 10, donor));
            assert!(contains(&roster, 12, weapon));
            let mut facts = state;
            facts["skin_choices_cn"] = json!({"4":[27000]});
            let preview = CharacterRecord {
                state_json: facts.to_string(),
                ..row.clone()
            };
            let roster = crate::roster::roster_body(&[preview], 1, now).unwrap();
            assert!(contains(&roster, 12, 27000));
            assert!(!contains(&roster, 10, donor));
            assert!(!contains(&roster, 10, incoming));
            for wrong in [first, 101500807, weapon] {
                let mut invalid = row.state().unwrap();
                invalid["worn_clone_visuals"]["10"] = json!([incoming, wrong]);
                let bad = CharacterRecord {
                    state_json: invalid.to_string(),
                    ..row.clone()
                };
                assert_eq!(
                    crate::clone_visual::visual(&bad, 10, incoming.into()).unwrap(),
                    0
                );
            }
        }
        let facts = actor_context();
        let scene = crate::entry_actor::scene_actor(&row, &facts, now).unwrap();
        assert!(contains(&scene, 10, donor));
        assert!(contains(&scene, 12, weapon));
        let dungeon = crate::entry_actor::dungeon_detailed_actor(&row, &facts, now).unwrap();
        assert!(contains(&dungeon, 12, weapon));
        assert!(dungeon.windows(18).any(|r| r[0] == 10
            && r[1..5] == second.to_le_bytes()
            && r[14..18] == donor.to_le_bytes()));
    }

    #[test]
    fn weapon_avatar_refresh_preserves_actual_weapon_without_slot10_delta() {
        let now = 1_800_000_000;
        let facts = actor_context();
        let weapon = 101030782u32;
        let avatar = 101600037u32;
        for equipped in [true, false] {
            let mut state = json!({"equipment":[[11,weapon]],"skills":[],"worn_avatars":[]});
            if equipped {
                state["equipment"] = json!([[10, avatar], [11, weapon]]);
                state["worn_avatars"] = json!([[10, avatar, 3, now, 0]]);
            }
            let row = CharacterRecord {
                id: 1,
                account_id: "avatar-fixture".into(),
                slot: 0,
                favorite_slot: 0,
                name: "Local".into(),
                level: 86,
                job: 0,
                state_json: state.to_string(),
                other: Default::default(),
            };
            let mut packets = Vec::new();
            append_worn_projection(&mut packets, &row, &facts, 10, now).unwrap();
            assert_eq!(packets.len(), 2);
            assert!(packets.iter().all(|p| (p.class, p.opcode) == (0, 2)));
            let dungeon = crate::entry_actor::dungeon_detailed_actor(&row, &facts, now).unwrap();
            for body in [&packets[0].body, &packets[1].body, &dungeon] {
                let contains = |slot: u8, item: u32| {
                    body.windows(5)
                        .any(|r| r[0] == slot && r[1..] == item.to_le_bytes())
                };
                assert!(contains(12, weapon));
                assert_eq!(contains(10, avatar), equipped);
            }
            let actual = crate::worn_inventory::ordinary_weapon14(&row, now).unwrap();
            assert_eq!(&actual[3..5], &12u16.to_le_bytes());
            assert_eq!(&actual[5..9], &weapon.to_le_bytes());
            packets.clear();
            append_worn_projection(&mut packets, &row, &facts, 11, now).unwrap();
            assert_eq!(packets.len(), 3);
            assert_eq!(packets[2].opcode, 14);
            assert_eq!(&packets[2].body[..5], &[3, 1, 0, 11, 0]);
        }
    }

    #[test]
    #[ignore = "private R profile"]
    fn starter86_normal_to_clear_avatar_all_views_preserve_donor() {
        assert!(crate::campaign86::r_profile());
        let now = 1_800_000_000;
        let context = crate::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: 1,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        // Native N14 carries option 15 for both coats, 0 for both pants.
        // Option 0 is not a valid selection for the ordinary coat.
        for (part, slot, donor, clear, ability) in [
            (3u8, 14u16, 101500807u32, 101500846u32, 15),
            (4, 15, 101510965, 101511003, 0),
        ] {
            let initial = json!({
                "equipment":[[part,donor]],
                "skills":[],
                "worn_avatars":[[part,donor,3,now,ability]],
                "avatar_inventory":[[slot,clear,3,now,1,ability]],
            });
            let mut row = CharacterRecord {
                id: 1,
                account_id: "avatar-fixture".into(),
                slot: 0,
                favorite_slot: 0,
                name: "Local".into(),
                level: 86,
                job: 0,
                state_json: initial.to_string(),
                other: Default::default(),
            };
            let wear = |incoming, current| Request {
                first_list: 1,
                first: slot,
                first_code: incoming,
                second_list: 3,
                second: part.into(),
                second_code: current,
                count: 1,
            };
            row = plan(&row, wear(clear, donor), now).unwrap().unwrap().row;
            let state = row.state().unwrap();
            assert_eq!(state["equipment"], json!([[part, clear]]));
            assert_eq!(
                state["avatar_inventory"],
                json!([[slot, donor, 3, now, 1, ability]])
            );
            assert_eq!(
                crate::clone_visual::detailed_link(&row, part, clear).unwrap(),
                donor.to_le_bytes()
            );
            assert_eq!(
                crate::clone_visual::detailed_link(&row, part, donor).unwrap(),
                [0; 4]
            );
            let link = if crate::campaign86::s_profile() {
                14
            } else {
                12
            };
            for (offset, packet) in [
                (
                    12,
                    crate::entry_actor::scene_actor(&row, &context, now).unwrap(),
                ),
                (
                    link,
                    crate::entry_actor::detailed_actor(&row, &context, true, now).unwrap(),
                ),
                (
                    link,
                    crate::entry_actor::dungeon_detailed_actor(&row, &context, now).unwrap(),
                ),
            ] {
                assert!(packet.windows(18).any(|r| r[0] == part
                    && r[1..5] == clear.to_le_bytes()
                    && r[offset..offset + 4] == donor.to_le_bytes()
                    && (offset == 12 || r[12..14] == [0, 0])));
            }
            if part == 3 {
                // A replacement clone inherits the original donor; it must
                // never point to a second clone or a different body part.
                let mut changed = row.clone();
                changed.state_json =
                    crate::clone_visual::exchange(&row, &row.state_json, 3, 42609, clear.into())
                        .unwrap();
                assert_eq!(
                    crate::clone_visual::visual(&changed, 3, 42609).unwrap(),
                    donor
                );
                for invalid in [clear, 101510965] {
                    let mut bad = state.clone();
                    bad["worn_clone_visuals"]["3"] = json!([clear, invalid]);
                    changed.state_json = bad.to_string();
                    assert_eq!(
                        crate::clone_visual::visual(&changed, 3, clear.into()).unwrap(),
                        0
                    );
                }
            }
            let mut wrong = row.clone();
            wrong.job = 1;
            assert_eq!(
                crate::clone_visual::detailed_link(&wrong, part, clear).unwrap(),
                [0; 4]
            );
            row = plan(&row, wear(donor, clear), now).unwrap().unwrap().row;
            let restored = row.state().unwrap();
            assert!(restored.get("worn_clone_visuals").is_none());
            assert_eq!(restored["equipment"], json!([[part, donor]]));
            assert_eq!(restored["worn_avatars"], initial["worn_avatars"]);
            assert_eq!(restored["avatar_inventory"], initial["avatar_inventory"]);
        }
    }
    #[test]
    fn original_detached_avatar_tint_exchange_order_matrix() {
        // Detached tint metadata only. Same original source pure scenarios;
        // no actual character, equipment, inventory, or move transaction.
        let orders: &[&[usize]] = &[
            &[],
            &[0],
            &[1],
            &[2],
            &[0, 1],
            &[0, 2],
            &[1, 0],
            &[1, 2],
            &[2, 0],
            &[2, 1],
            &[0, 1, 2],
            &[0, 2, 1],
            &[1, 0, 2],
            &[1, 2, 0],
            &[2, 0, 1],
            &[2, 1, 0],
        ];
        let shapes = [(1, 2, 1), (1, 65536, 1), (1, 65536, 3)];
        let tints = [
            json!({"Item":39000,"Period":3,"Started":0,"Color":24}),
            json!({"Item":39032,"Period":3,"Started":0,"Color":16}),
            json!({"Item":39000,"Period":3,"Started":0,"Color":1}),
        ];
        let mut hash = 14695981039346656037u64;
        let mut word = |value: u64| {
            for byte in value.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(1099511628211);
            }
        };
        let (mut cases, mut unchanged) = (0, 0);
        for (incoming, outgoing, returned) in shapes {
            let keys = [incoming, outgoing, 7];
            let mut observe = |order: &[usize], missing_mode: u8| {
                let mut root = json!({"detached_observation":1});
                let mut data = serde_json::Map::new();
                let mut expected = std::collections::BTreeMap::new();
                for &index in order {
                    data.insert(keys[index].to_string(), tints[index].clone());
                    let dest = match index {
                        0 => outgoing,
                        1 => returned,
                        _ => keys[index],
                    };
                    assert!(
                        expected
                            .insert(dest.to_string(), tints[index].clone())
                            .is_none()
                    );
                }
                if missing_mode == 0 {
                    root["avatar_dyes"] = Value::Object(data);
                } else if missing_mode == 1 {
                    root["avatar_dyes"] = Value::Null;
                }
                let before = root.clone();
                exchange_tints(&mut root, incoming, outgoing, returned).unwrap();
                let actual = root.get("avatar_dyes");
                word(match actual {
                    None => 0,
                    Some(Value::Null) => 1,
                    Some(Value::Object(_)) => 2,
                    _ => panic!("unexpected detached tint shape"),
                });
                if let Some(map) = actual.and_then(Value::as_object) {
                    assert_eq!(map.len(), expected.len());
                    for (key, tint) in map {
                        assert_eq!(expected.get(key), Some(tint));
                        word(key.parse().unwrap());
                        word(tint["Item"].as_u64().unwrap());
                        word(tint["Period"].as_u64().unwrap());
                        word(tint["Started"].as_u64().unwrap());
                        word(tint["Color"].as_u64().unwrap());
                    }
                    word(u64::try_from(map.len()).unwrap());
                } else {
                    assert!(expected.is_empty());
                    word(0);
                }
                if order.is_empty() {
                    // Retain absence/null/empty distinctions exactly.
                    assert_eq!(root, before);
                    unchanged += 1;
                }
                root.as_object_mut().unwrap().shift_remove("avatar_dyes");
                assert_eq!(root, json!({"detached_observation":1}));
                cases += 1;
            };
            for order in orders {
                observe(order, 0);
            }
            observe(&[], 1);
            observe(&[], 2);
        }
        assert_eq!((cases, unchanged), (54, 9));
        assert_eq!(hash, 0xf3193bccf4462859);
    }
}
