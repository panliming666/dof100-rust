//! Local ordinary armor exchange over the existing authenticated host.
//! Only the pinned free, low-rarity ordinary armor/accessory and explicitly job-qualified weapon groups are supported.
use crate::{
    entry_actor::ActorContext,
    main_bag_moves::{gear_positions_known, ordinary_gear},
    ordinary_armor_catalog::{self, ArmorRule},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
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
fn code(item: u32) -> i64 {
    if item == u32::MAX { 0 } else { i64::from(item) }
}
// Narrow original old auxiliary/magic-stone rows. This does not expand the
// independent bag, mail, vault or unlock catalogs.
const ORDINARY_EXTRA_WEAR: [(i64, i32, u16, u8); 10] = [
    (440000, 18, 22, 60),
    (440001, 18, 22, 60),
    (440005, 18, 22, 65),
    (440006, 18, 22, 65),
    (440373, 18, 22, 70),
    (440374, 18, 22, 70),
    (450000, 19, 23, 65),
    (450001, 19, 23, 65),
    (450126, 19, 23, 70),
    (450127, 19, 23, 70),
];
fn extra_wear_rule(item: i64) -> Option<(ArmorRule, u8)> {
    ORDINARY_EXTRA_WEAR.iter().find(|r| r.0 == item).map(|r| {
        (
            ArmorRule {
                internal: r.1,
                actor: r.2,
            },
            r.3,
        )
    })
}
fn wear_rule(item: i64) -> Option<ArmorRule> {
    ordinary_armor_catalog::lookup(item).or_else(|| extra_wear_rule(item).map(|r| r.0))
}
fn wear_actor(actor: u16) -> Option<i32> {
    match actor {
        22 => Some(18),
        23 => Some(19),
        _ => ordinary_armor_catalog::by_actor(actor),
    }
}
fn ordinary_wear(item: u32) -> bool {
    ordinary_gear(code(item)) || extra_wear_rule(code(item)).is_some()
}
fn ordinary_or_empty(item: u32) -> bool {
    code(item) == 0 || ordinary_wear(item)
}
fn extra_wear_slot_eligible(
    state: &Value,
    level: u8,
    internal: i32,
    incoming: i64,
    positions: [i32; 2],
) -> bool {
    let bit = match internal {
        18 => 1,
        19 => 2,
        _ => return true,
    };
    // Require a present, legitimate saved slot flag plus actual raw level.
    // Neither a request nor an equipped item can establish this flag.
    if state["ex_equip_slot_stat"]
        .as_i64()
        .is_none_or(|flags| !(0..=255).contains(&flags) || flags & bit == 0)
        || incoming > 0 && extra_wear_rule(incoming).is_none_or(|(_, minimum)| level < minimum)
    {
        return false;
    }
    // The admitted source group is nonrepairable and nonperiodic.
    if state["durability"]
        .get(internal.to_string())
        .is_some_and(|v| !v.is_null())
    {
        return false;
    }
    for slot in positions {
        let key = slot.to_string();
        if state["durability"].get(&key).is_some_and(|v| !v.is_null())
            || state["equipment_craft"]
                .get(&key)
                .and_then(|v| v.get("GrowthUntil"))
                .is_some_and(|v| !v.is_null() && v.as_i64() != Some(0))
        {
            return false;
        }
    }
    true
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 28 || !matches!((body[0], body[11]), (0, 3 | 17) | (3 | 17, 0)) {
        return None;
    }
    let r = Request {
        first_list: body[0],
        first: u16::from_le_bytes(body[1..3].try_into().ok()?),
        first_code: u32::from_le_bytes(body[3..7].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
        second_list: body[11],
        second: u16::from_le_bytes(body[12..14].try_into().ok()?),
        second_code: u32::from_le_bytes(body[14..18].try_into().ok()?),
    };
    // Leave all unknown/specialized equipment routes to their existing
    // independent guards. An auto destination has no client snapshot.
    (ordinary_or_empty(r.first_code)
        && (r.second == u16::MAX || ordinary_or_empty(r.second_code))
        && (ordinary_wear(r.first_code) || ordinary_wear(r.second_code)))
    .then_some(r)
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn failure(r: Request) -> Outcome {
    let mut body = vec![0, 2, 0, r.first_list, r.second_list];
    body.extend(r.first_code.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 19, body)],
    }
}
fn resync(
    r: Request,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Outcome, StoreError> {
    let mut outcome = failure(r);
    outcome.packets.push(packet(
        0,
        13,
        crate::inventory::main_bag_body(snapshot, row, now)?,
    ));
    outcome.packets.push(packet(
        0,
        13,
        crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?.0,
    ));
    outcome.prepared = Some(PreparedSessionCommand {
        snapshot: snapshot.clone(),
        character: row.clone(),
        packets: Vec::new(),
    });
    Ok(outcome)
}
fn stored_worn(state: &Value) -> Option<Vec<(i32, i64)>> {
    let raw = state["equipment"].as_array()?;
    let mut unique = BTreeSet::new();
    raw.iter()
        .map(|r| {
            let r = r.as_array().filter(|r| r.len() == 2)?;
            let slot = i32::try_from(r[0].as_i64()?).ok()?;
            let item = r[1].as_i64()?;
            ((matches!(slot, 0..=25 | 32))
                && item > 0
                && item < i64::from(u32::MAX)
                && unique.insert(slot))
            .then_some((slot, item))
        })
        .collect()
}
fn exact_bag(state: &Value, slot: i32, item: i64) -> bool {
    let Some(raw) = state["inventory"].as_array() else {
        return false;
    };
    let rows = raw
        .iter()
        .filter(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(slot)))
        .collect::<Vec<_>>();
    if item == 0 {
        return rows.is_empty();
    }
    rows.len() == 1
        && rows[0].as_array().is_some_and(|r| {
            r.len() == 3 && r[1].as_i64() == Some(item) && r[2].as_i64() == Some(1)
        })
}
fn metadata_eligible(
    state: &Value,
    bag: i32,
    internal: i32,
    incoming: i64,
    outgoing: i64,
    now: i64,
) -> bool {
    let worn_key = 65536 + internal;
    if !gear_positions_known(state, &[bag, worn_key, internal]) {
        return false;
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if state
            .get(name)
            .filter(|v| !v.is_null())
            .is_some_and(|v| !v.is_object())
        {
            return false;
        }
    }
    for (slot, item) in [(bag, incoming), (worn_key, outgoing)] {
        let key = slot.to_string();
        // Original wear path transfers craft GrowthUntil, but it does not
        // transfer the separate AdventureExpiry map. Do not misplace such
        // a custom/unknown timed attachment through this narrow route.
        if state["adventure_item_expiry"]
            .get(&key)
            .is_some_and(|v| !v.is_null())
        {
            return false;
        }
        if let Some(craft) = state["equipment_craft"].get(&key).filter(|v| !v.is_null())
            && item > 0
        {
            if craft["Item"].as_i64() != Some(item)
                || !craft["Fusion"].is_null()
                || !craft["Myth"].is_null()
            {
                return false;
            }
            if craft
                .get("GrowthUntil")
                .filter(|v| !v.is_null())
                .is_some_and(|end| end.as_i64().is_none_or(|n| n > 0 && n <= now))
            {
                return false;
            }
        }
    }
    true
}
// Source TransferEquipmentRecords: bare legacy worn seal/durability is
// canonicalized only if the same-numbered real bag cell has no item.
fn exchange_records(
    next: &mut Value,
    bag: &[(i32, i64, i64)],
    worn: &[(i32, i64)],
    positions: [i32; 2],
    incoming: i64,
    outgoing: i64,
    now: i64,
) -> bool {
    let [position, internal] = positions;
    let worn_key = 65536 + internal;
    let a = position.to_string();
    let b = worn_key.to_string();
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(value) = next.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(attrs) = value.as_object_mut() else {
            return false;
        };
        if matches!(name, "unsealed" | "durability") {
            for slot in [position, internal] {
                if bag.iter().any(|r| r.0 == slot) || !worn.iter().any(|r| r.0 == slot) {
                    continue;
                }
                let legacy = slot.to_string();
                let canonical = (65536 + slot).to_string();
                if attrs.get(&canonical).is_none_or(Value::is_null)
                    && let Some(original) = attrs.get(&legacy).filter(|v| !v.is_null()).cloned()
                {
                    attrs.shift_remove(&legacy);
                    attrs.insert(canonical, original);
                }
            }
        }
        let from = attrs
            .shift_remove(&a)
            .filter(|v| incoming > 0 && !v.is_null());
        let to = attrs
            .shift_remove(&b)
            .filter(|v| outgoing > 0 && !v.is_null());
        if let Some(v) = from {
            attrs.insert(b.clone(), v);
        }
        if let Some(v) = to {
            attrs.insert(a.clone(), v);
        }
    }
    // All stored deadlines in the moved craft records are preserved verbatim.
    if [position, worn_key].iter().any(|&slot| {
        let c = &next["equipment_craft"][slot.to_string()];
        c.get("GrowthUntil")
            .and_then(Value::as_i64)
            .is_some_and(|end| end > 0 && end <= now)
    }) {
        return false;
    }
    true
}
struct WearResult {
    destination: u16,
    bag: i32,
    emptied: bool,
    item: u32,
    armor: ArmorRule,
}
enum Plan {
    Reject(bool),
    Changed {
        row: CharacterRecord,
        result: WearResult,
    },
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Plan, StoreError> {
    if request.count > 1
        || request.first == u16::MAX
        || row.job > 15
        || !(1..=100).contains(&row.level)
    {
        return Ok(Plan::Reject(false));
    }
    let state = crate::selection_switch::commit_view(snapshot, row)?;
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let Some(mut worn) = stored_worn(&state) else {
        return Ok(Plan::Reject(false));
    };
    let worn_first = request.first_list != 0;
    let auto = request.second == u16::MAX;
    let mut position = if worn_first {
        i32::from(request.second)
    } else {
        i32::from(request.first)
    };
    let mut actor = if worn_first {
        request.first
    } else {
        request.second
    };
    let end = 40 + crate::tutorial_flags::expansion(&state);
    if auto && worn_first {
        let Some(slot) = (9..=end).find(|slot| {
            !bag.iter().any(|r| r.0 == *slot) && !crate::tutorial_flags::locked(&state, *slot)
        }) else {
            return Ok(Plan::Reject(false));
        };
        position = slot;
    }
    if !(3..=end).contains(&position) || bag.iter().filter(|r| r.0 == position).count() > 1 {
        return Ok(Plan::Reject(false));
    }
    let incoming = bag
        .iter()
        .find(|r| r.0 == position)
        .copied()
        .unwrap_or((position, 0, 0));
    if auto && !worn_first {
        let Some(rule) = wear_rule(incoming.1) else {
            return Ok(Plan::Reject(false));
        };
        actor = rule.actor;
    }
    let Some(internal) = wear_actor(actor) else {
        return Ok(Plan::Reject(false));
    };
    let worn_key = 65536 + internal;
    let outgoing = worn.iter().find(|r| r.0 == internal).map_or(0, |r| r.1);
    if incoming.1 == 0 && outgoing == 0 {
        return Ok(Plan::Reject(false));
    }
    let [first, second] = if worn_first {
        [outgoing, incoming.1]
    } else {
        [incoming.1, outgoing]
    };
    if code(request.first_code) != first || (!auto && code(request.second_code) != second) {
        return Ok(Plan::Reject(true));
    }
    if ![incoming.1, outgoing]
        .iter()
        .all(|&i| i == 0 || wear_rule(i).is_some_and(|rule| rule.internal == internal))
        || (incoming.1 > 0 && incoming.2 != 1)
        || !exact_bag(&state, position, incoming.1)
        || (outgoing > 0 && crate::craft::growth_expired(&state, worn_key, outgoing, now))
    {
        return Ok(Plan::Reject(false));
    }
    if !extra_wear_slot_eligible(
        &state,
        row.level,
        internal,
        incoming.1,
        [position, worn_key],
    ) {
        return Ok(Plan::Reject(false));
    }
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    if incoming.1 > 0
        && !crate::skill_switch_projection::can_put_on(
            row,
            incoming.1,
            internal,
            premium.active(22, now),
        )?
    {
        return Ok(Plan::Reject(false));
    }
    if crate::tutorial_flags::locked(&state, position)
        || crate::tutorial_flags::locked(&state, worn_key)
        || !metadata_eligible(&state, position, internal, incoming.1, outgoing, now)
    {
        return Ok(Plan::Reject(true));
    }
    let old_bag = bag.clone();
    let old_worn = worn.clone();
    bag.retain(|r| r.0 != position);
    worn.retain(|r| r.0 != internal);
    if outgoing > 0 {
        bag.push((position, outgoing, 1));
    }
    if incoming.1 > 0 {
        worn.push((internal, incoming.1));
    }
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(Plan::Reject(true));
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    worn.sort_unstable_by_key(|r| r.0);
    next["equipment"] = json!(
        worn.iter()
            .map(|&(slot, item)| json!([slot, item]))
            .collect::<Vec<_>>()
    );
    if !exchange_records(
        &mut next,
        &old_bag,
        &old_worn,
        [position, internal],
        incoming.1,
        outgoing,
        now,
    ) {
        return Ok(Plan::Reject(true));
    }
    crate::skill_switch_projection::relocate_worn_refs(&mut next, row, position as u16, actor)?;
    let mut actual = crate::tutorial_flags::inventory(&next, now);
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag {
        return Ok(Plan::Reject(true));
    }
    let candidate = crate::ordinary3_pickup::commit_candidate(snapshot, row, next, now)?;
    Ok(Plan::Changed {
        row: candidate,
        result: WearResult {
            destination: if worn_first { position as u16 } else { actor },
            bag: position,
            emptied: outgoing == 0,
            item: incoming.1 as u32,
            armor: ArmorRule { internal, actor },
        },
    })
}
fn replies(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    before: &CharacterRecord,
    r: Request,
    result: WearResult,
    c: &Context<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let WearResult {
        destination,
        bag,
        emptied,
        item,
        armor,
    } = result;
    let mut ack = vec![1, r.first_list];
    ack.extend(r.first.to_le_bytes());
    ack.extend(1u32.to_le_bytes());
    ack.push(r.second_list);
    ack.extend(destination.to_le_bytes());
    let mut out = vec![
        packet(1, 19, ack),
        packet(
            0,
            13,
            crate::inventory::main_bag_body(snapshot, row, c.now)?,
        ),
    ];
    let state = row.state()?;
    if emptied {
        out.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, bag, i64::from(u32::MAX), 0, 0)?,
        ));
    }
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, c.now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let facts = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(c.now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: c.guild.0,
        guild_group: c.guild.1,
    };
    let armor_change = (14..=18).contains(&armor.actor);
    if !armor_change {
        out.push(packet(
            0,
            2,
            crate::entry_actor::scene_actor(row, &facts, c.now)?,
        ));
    }
    out.push(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, &facts, true, c.now)?,
    ));
    out.push(packet(
        0,
        14,
        crate::worn_inventory::worn_update(&state, armor.actor as u8, armor.internal as u8, item)?,
    ));
    if armor_change {
        out.push(packet(
            0,
            19,
            crate::skills::skill19_body(
                row,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(c.now),
            )?,
        ));
    }
    if before.state_json.contains("\"skill_switch_cn\"") && before.state_json != row.state_json {
        let growth = premium.active(22, c.now);
        let prior = crate::skill_switch_projection::active_switch(before, c.now, growth)?;
        let current = crate::skill_switch_projection::active_switch(row, c.now, growth)?;
        if let Some((opcode, body)) =
            crate::skill_switch_projection::change_packet(&prior, &current)?
        {
            out.push(packet(0, opcode, body));
        }
    }
    Ok(out)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(failure(r));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == selected.id && v.account_id == selected.account_id)
    else {
        return Ok(failure(r));
    };
    let same = crate::selection_switch::source_selected_physical(&snapshot, selected)
        .ok()
        .as_ref()
        == Some(physical)
        || selected == physical;
    if !same
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return resync(r, &snapshot, physical, c.now);
    }
    match plan(&snapshot, physical, r, c.now)? {
        Plan::Reject(refresh) => {
            if refresh {
                resync(r, &snapshot, physical, c.now)
            } else {
                Ok(failure(r))
            }
        }
        Plan::Changed { row, result } => {
            // Prove the actual packet projections before making the durable exchange.
            let packets = replies(&snapshot, &row, physical, r, result, &c)?;
            let Ok(saved) = store.save_native_world_stage(&snapshot, &row, &snapshot.globals, true)
            else {
                return resync(r, &snapshot, physical, c.now);
            };
            Ok(Outcome {
                prepared: Some(saved),
                packets,
            })
        }
    }
}

#[cfg(test)]
mod ordinary_extra_wear_tests {
    use super::*;
    #[test]
    fn ordinary_extra_wear_pinned_metadata_and_scope() {
        let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned().unwrap();
        for &(id, internal, actor, minimum) in &ORDINARY_EXTRA_WEAR {
            assert_eq!(wear_actor(actor), Some(internal));
            assert_eq!(wear_rule(id), Some(ArmorRule { internal, actor }));
            assert_eq!(
                catalog.known_equipment_rule(id),
                Some([internal, i32::from(minimum), 9, 64, 0])
            );
            assert_eq!(crate::period_inventory::classify(id), 0);
            assert_eq!(crate::repair_catalog::max_durability(id as u32).unwrap(), 0);
            assert!(!ordinary_gear(id));
        }
        assert_eq!(wear_actor(25), None);
        assert!(extra_wear_rule(0).is_none());
    }
    #[test]
    fn ordinary_extra_wear_requires_existing_real_slot() {
        let positions = [9, 65554];
        assert!(!extra_wear_slot_eligible(
            &json!({}),
            100,
            18,
            440000,
            positions
        ));
        assert!(!extra_wear_slot_eligible(
            &json!({"ex_equip_slot_stat":2}),
            100,
            18,
            440000,
            positions
        ));
        assert!(!extra_wear_slot_eligible(
            &json!({"ex_equip_slot_stat":1}),
            59,
            18,
            440000,
            positions
        ));
        assert!(extra_wear_slot_eligible(
            &json!({"ex_equip_slot_stat":1}),
            60,
            18,
            440000,
            positions
        ));
        assert!(!extra_wear_slot_eligible(
            &json!({"ex_equip_slot_stat":1,"equipment_craft":{"9":{"GrowthUntil":1}}}),
            60,
            18,
            440000,
            positions
        ));
        assert!(!extra_wear_slot_eligible(
            &json!({"ex_equip_slot_stat":1,"durability":{"9":1}}),
            60,
            18,
            440000,
            positions
        ));
    }
}
