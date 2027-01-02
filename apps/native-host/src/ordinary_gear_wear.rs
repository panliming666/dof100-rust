//! Local ordinary armor exchange over the existing authenticated host.
//! The I profile also admits its private legacy epic and creation equipment.
#[path = "epic_wear86.rs"]
mod epic;
use crate::{
    entry_actor::ActorContext,
    main_bag_moves::gear_positions_known,
    ordinary_armor_catalog::{self, ArmorRule},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
pub(crate) use epic::{active_sets as epic_sets, epic_meta, validate as validate_epic_wear};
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
    if item == u32::MAX {
        0
    } else {
        crate::starter86::canonical_template(i64::from(item))
    }
}
const EARNED_COAT: i64 = 400080187;
const STARTER_COAT: i64 = 400080184;

pub(crate) fn earned_coat_request(r: Request) -> bool {
    r.first_list == 0
        && r.second_list == 3
        && r.first_code == EARNED_COAT as u32
        && r.second == 14
        && code(r.second_code) == STARTER_COAT
        && r.first != u16::MAX
        && r.count == 1
}

// This exact earned-item scope is separate from the shared armor, cargo,
// shop and deletion catalogs. It is not proof of current ownership;
// plan/execute still verify the actual selected physical snapshot and CAS.
pub(crate) fn earned_coat_scope(row: &CharacterRecord, state: &Value) -> Result<bool, StoreError> {
    if row.job != 9
        || !(5..=100).contains(&row.level)
        || state
            .get("grow_type")
            .is_some_and(|v| v.as_i64() != Some(0))
        || state.get("completed_quests") != Some(&json!([3145]))
        || state.get("accepted_quests") != Some(&json!([4873]))
        || state.get("tutorial_finished").and_then(Value::as_bool) != Some(true)
        || state.get("skill_switch_cn").is_some()
    {
        return Ok(false);
    }
    let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
    let reward = dof100_domain::native_posttutorial_rewards::job9_3145_equipment_metadata(
        9,
        0,
        EARNED_COAT as u32,
    );
    Ok(reward.is_some_and(|m| {
        m.template == EARNED_COAT as u32
            && m.worn_slot.internal_slot() == 13
            && m.worn_slot.actor_slot() == 14
            && m.required_level == 5
            && m.rarity == 1
            && m.max_durability == 40
    }) && catalog.known_equipment_rule(EARNED_COAT) == Some([13, 5, 9, 64, 0])
        && catalog.known_equipment_rule(STARTER_COAT) == Some([13, 1, 9, 64, 0])
        && crate::repair_catalog::max_durability(EARNED_COAT as u32)? == 40
        && crate::period_inventory::classify(EARNED_COAT) == 0)
}

// Stage quest rewards include low-level CN armor outside the historical
// four/six-digit move catalog. Require matching slot, level and category in
// both source catalogs. This rule is for wear only, not storage or grants.
fn stage_ordinary_armor(item: i64) -> Option<ArmorRule> {
    if !crate::campaign86::k_profile() || item < 100_000_000 {
        return None;
    }
    let [internal @ 12..=16, level, 9, 64, 0] =
        crate::skill_switch_projection::SkillSwitchCatalog::pinned()
            .ok()?
            .known_equipment_rule(item)?
    else {
        return None;
    };
    let template = u32::try_from(item).ok()?;
    let meta = dof100_domain::native_low_nonweapon_metadata::metadata(
        u8::try_from(level).ok()?,
        template,
    )?;
    if meta.raw_rarity > 1
        || i32::from(meta.source_slot) != internal
        || level == 0
        || crate::period_inventory::classify(item) != 0
        || crate::repair_catalog::max_durability(template).ok()? == 0
    {
        return None;
    }
    let actor = (14..=18).find(|&a| ordinary_armor_catalog::by_actor(a) == Some(internal))?;
    Some(ArmorRule { internal, actor })
}
fn wearable(item: i64) -> Option<ArmorRule> {
    ordinary_armor_catalog::lookup(item)
        .or_else(|| stage_ordinary_armor(item))
        .or_else(|| crate::hope_gear::wear(item))
        .or_else(|| epic::lookup(item, None))
        .or_else(|| crate::starter86::wear_rule(item, None))
}
pub(crate) fn staged_instance(item: i64) -> bool {
    crate::hope_gear::wear(item).is_some()
        || epic::lookup(item, None).is_some()
        || crate::starter86::wear_rule(item, None).is_some()
}

// A serialized default CraftState has Myth = ""; this is not myth equipment.
pub(crate) fn unsupported_options(craft: &Value) -> bool {
    let no_myth = craft["Myth"].is_null()
        || (crate::campaign86::single_awakening() && craft["Myth"].as_str() == Some(""));
    !craft["Fusion"].is_null() || !no_myth
}
fn ordinary_or_empty(item: u32) -> bool {
    code(item) == 0 || wearable(code(item)).is_some()
}
fn wear_request(body: &[u8]) -> Option<Request> {
    if body.len() != 28 || !matches!((body[0], body[11]), (0, 3 | 17) | (3 | 17, 0)) {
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
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    let r = wear_request(body)?;
    // Leave all unknown/specialized equipment routes to their existing
    // independent guards. An auto destination has no client snapshot.
    (earned_coat_request(r)
        || (ordinary_or_empty(r.first_code)
            && (r.second == u16::MAX || ordinary_or_empty(r.second_code))
            && (wearable(code(r.first_code)).is_some() || wearable(code(r.second_code)).is_some())))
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
    // Only a real commit in the restricted hero-only scope supplies its
    // predecessor. Level-qualified collection weapon changes remain excluded.
    pub(crate) committed_before: Option<NativeAccountSnapshot>,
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
fn rejection_body(r: Request) -> Vec<u8> {
    let mut body = vec![0, 2, 0, r.first_list, r.second_list];
    body.extend(r.first_code.to_le_bytes());
    body
}

// A missing C19 result leaves the native client waiting for the inventory
// operation and blocks subsequent C44 uses. Only call after every specialized
// route has declined this packet; do not authorize a move here.
pub(crate) fn unhandled_wear_reply(body: &[u8]) -> Option<Vec<u8>> {
    if !crate::campaign86::k_profile() {
        return None;
    }
    wear_request(body).map(rejection_body)
}
fn failure(r: Request) -> Outcome {
    Outcome {
        prepared: None,
        committed_before: None,
        packets: vec![packet(1, 19, rejection_body(r))],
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
// The source's collectible member branch starts at level 90 and can
// publish an additional Adventure profile. Restrict newly admitted
// main-hand changes to the strictly non-collectible low-level case.
// The established post-save warm projection still owns the same-owner,
// existing-hero, actual power delta and unrelated-state guards.
fn hero_suffix_scope(before: &CharacterRecord, after: &CharacterRecord) -> bool {
    let Some(old) = before.state().ok().and_then(|state| stored_worn(&state)) else {
        return false;
    };
    let Some(new) = after.state().ok().and_then(|state| stored_worn(&state)) else {
        return false;
    };
    let main_hand_changed =
        old.iter().find(|(slot, _)| *slot == 11) != new.iter().find(|(slot, _)| *slot == 11);
    !main_hand_changed || (before.level == after.level && (1..90).contains(&after.level))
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
            if craft["Item"].as_i64() != Some(item) || unsupported_options(craft) {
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
        let Some(rule) = wearable(incoming.1) else {
            return Ok(Plan::Reject(false));
        };
        actor = rule.actor;
    }
    let Some(internal) = ordinary_armor_catalog::by_actor(actor).or_else(|| {
        if !crate::starter86::enabled() {
            return None;
        }
        match actor {
            13 => Some(17),
            22 => Some(18),
            23 => Some(19),
            25 if crate::campaign86::j_profile() => Some(20),
            _ => None,
        }
    }) else {
        return Ok(Plan::Reject(false));
    };
    let worn_key = 65536 + internal;
    let stored = worn.iter().find(|r| r.0 == internal).map_or(0, |r| r.1);
    // The client omits expired rentals. Replacing the empty-looking slot
    // must discard the expired record rather than put it back into the bag.
    let outgoing = if stored > 0
        && stored != 498100001
        && crate::craft::growth_expired(&state, worn_key, stored, now)
        && crate::starter86::wear_rule(stored, None).is_some_and(|r| r.internal == internal)
    {
        0
    } else {
        stored
    };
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
    let earned_coat = earned_coat_request(request) && !crate::campaign86::k_profile();
    let admitted = if earned_coat {
        incoming.1 == EARNED_COAT
            && outgoing == STARTER_COAT
            && internal == 13
            && (9..=end).contains(&position)
            && earned_coat_scope(row, &state)?
    } else {
        [(position, incoming.1), (worn_key, outgoing)]
            .into_iter()
            .all(|(location, i)| {
                if i == 0 {
                    return true;
                }
                if let Some(rule) = crate::hope_gear::wear(i) {
                    return rule.internal == internal;
                }
                if let Some(rule) =
                    ordinary_armor_catalog::lookup(i).or_else(|| stage_ordinary_armor(i))
                {
                    return rule.internal == internal;
                }
                if let Some(rule) = epic::lookup(i, (location == position).then_some(row.job)) {
                    return rule.internal == internal;
                }
                let Some(rule) = crate::starter86::wear_rule(i, Some(row.job)) else {
                    return false;
                };
                let craft = &state["equipment_craft"][location.to_string()];
                rule.internal == internal
                    && (i == 498100001
                        || (row.level >= 85
                            && craft["Item"].as_i64() == Some(i)
                            && craft["GrowthUntil"].as_i64().is_some_and(|end| end > now)))
            })
    };
    if !admitted
        || (incoming.1 > 0 && incoming.2 != 1)
        || !exact_bag(&state, position, incoming.1)
        || (outgoing > 0 && crate::craft::growth_expired(&state, worn_key, outgoing, now))
    {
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
    if crate::campaign86::single_awakening()
        && (epic::active_sets(&before.state()?, c.now)? != epic::active_sets(&state, c.now)?
            || (crate::campaign86::j_profile()
                && crate::hope_gear::set_tiers(&before.state()?, c.now)
                    != crate::hope_gear::set_tiers(&state, c.now)))
    {
        out.push(packet(
            0,
            13,
            crate::worn_inventory::ordinary_worn13(row, c.now)?,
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
            let committed_before = hero_suffix_scope(physical, &row).then_some(snapshot);
            Ok(Outcome {
                prepared: Some(saved),
                committed_before,
                packets,
            })
        }
    }
}

#[cfg(test)]
mod hero_suffix_scope_tests {
    use super::*;
    use crate::main_bag_moves::ordinary_gear;
    use std::collections::BTreeMap;

    fn snapshot(row: &CharacterRecord) -> crate::store::NativeAccountSnapshot {
        crate::store::NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(row.account_id.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        }
    }

    #[test]
    #[ignore = "requires private 86 K or later indices"]
    fn starter86_c19_quest_and_rental_pants_with_fifteen_day_avatars() {
        assert!(crate::campaign86::k_profile());
        let now = 1798300000;
        let mut owner = row(json!([]));
        owner.level = 86;
        let state = json!({
            "job":0,"level":86,"grow_type":1,"skills":[[38,1,1]],
            "worn_avatars":[[0,106501054,15,now,0]],
            "equipment":[[15,400130181]],
            "inventory":[[12,400130184,1],[16,400130089,1],[65,30,1]],
            "equipment_craft":{"16":{"Item":400130089,"GrowthUntil":now+30*86400}},
            "durability":{"12":31,"16":34,"65551":32}
        });
        owner.state_json = state.to_string();
        let mut body = [0u8; 28];
        body[7] = 1;
        body[11] = 3;
        body[12] = 16;
        body[14..18].copy_from_slice(&400130181u32.to_le_bytes());
        body[22..26].fill(255);
        for (position, id) in [(16, 400130089u32), (12, 400130184u32)] {
            body[1] = position;
            body[3..7].copy_from_slice(&id.to_le_bytes());
            let req = parse(&body).expect("right click must get a C19 response");
            let Plan::Changed {
                row: updated,
                result,
            } = plan(&snapshot(&owner), &owner, req, now).unwrap()
            else {
                panic!("pants rejected");
            };
            assert_eq!(result.destination, 16);
            let next = updated.state().unwrap();
            assert_eq!(next["equipment"], json!([[15, id]]));
            assert!(exact_bag(&next, i32::from(position), 400130181));
            assert!(exact_bag(&next, 65, 30));
            assert_eq!(next["durability"][position.to_string()], 32);
            assert_eq!(
                next["durability"]["65551"],
                state["durability"][position.to_string()]
            );
            assert_eq!(next["worn_avatars"], state["worn_avatars"]);
            if position == 16 {
                assert_eq!(
                    next["equipment_craft"]["65551"],
                    state["equipment_craft"]["16"]
                );
                assert!(next["equipment_craft"]["16"].is_null());
            }
            assert!(matches!(
                plan(&snapshot(&updated), &updated, req, now).unwrap(),
                Plan::Reject(true)
            ));
            let mut wrong = req;
            wrong.second = 15;
            assert!(matches!(
                plan(&snapshot(&owner), &owner, wrong, now).unwrap(),
                Plan::Reject(_)
            ));
        }
        // Unknown template reaches only the final denial, no state mutations.
        body[3..7].copy_from_slice(&0x12345678u32.to_le_bytes());
        assert!(parse(&body).is_none());
        assert_eq!(
            unhandled_wear_reply(&body).unwrap(),
            [0, 2, 0, 0, 3, 0x78, 0x56, 0x34, 0x12]
        );
        assert!(unhandled_wear_reply(&body[..27]).is_none());
        body[11] = 0;
        assert!(unhandled_wear_reply(&body).is_none());
    }

    #[test]
    #[ignore = "requires private 86 I indices"]
    fn starter86_title_worn_and_relog() {
        if !crate::starter86::enabled() {
            return;
        }
        let now = 1798300000;
        let mut owner = row(json!([]));
        owner.level = 3;
        owner.state_json=json!({"job":0,"level":3,"grow_type":1,"equipment":[],"inventory":[[16,498100002,1],[17,498100001,1],[65,51,1]],"durability":{"16":100},"skills":[[38,1,1]]}).to_string();
        for actor in [13u16, u16::MAX] {
            let mut body = [0u8; 28];
            body[1..3].copy_from_slice(&17u16.to_le_bytes());
            body[3..7].copy_from_slice(&498100001u32.to_le_bytes());
            body[7] = 1;
            body[11] = 3;
            body[12..14].copy_from_slice(&actor.to_le_bytes());
            body[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
            let req = parse(&body).unwrap();
            let Plan::Changed {
                row: updated,
                result,
            } = plan(&snapshot(&owner), &owner, req, now).unwrap()
            else {
                panic!("title rejected")
            };
            assert_eq!(result.destination, 13);
            assert_eq!(
                updated.state().unwrap()["equipment"],
                json!([[17, 498100001]])
            );
            let restored = crate::worn_inventory::ordinary_worn13(&updated, now).unwrap();
            assert_eq!(&restored[3..5], &13u16.to_le_bytes());
            assert_eq!(&restored[5..9], &498100001u32.to_le_bytes());
            assert!(
                !crate::skill_switch_projection::can_put_on(&owner, 498100001, 13, false).unwrap()
            );
        }
    }

    #[test]
    #[ignore = "requires private 86 I indices"]
    fn starter86_title_with_second_notice_ids() {
        assert!(crate::starter86::enabled());
        let now = 1798300000;
        // Native C19: bag 16 to empty displayed slot 13 (internal 17).
        // Cell 17 in the bag is a different, durable charm.
        let request = parse(&[
            0, 16, 0, 0x21, 0x67, 0xb0, 0x1d, 1, 0, 0, 0, 3, 13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255,
            255, 255, 255, 0, 0,
        ])
        .unwrap();
        let mut owner = row(json!([]));
        owner.level = 4;
        let original = json!({
            "job":0,"level":4,"grow_type":1,"skills":[[38,1,1]],
            "equipment":[[11,101030782],[12,400180181],[13,400080184],[14,400230179],[15,400130181],[16,400280186]],
            "inventory":[[16,498100001,1],[17,498100002,1],[65,51,1]],
            "durability":{"17":100},"inform_notice_2nd":[16,17]
        });
        owner.state_json = original.to_string();
        let Plan::Changed {
            row: updated,
            result,
        } = plan(&snapshot(&owner), &owner, request, now).unwrap()
        else {
            panic!("read notices blocked a valid title")
        };
        assert_eq!(result.destination, 13);
        let next = updated.state().unwrap();
        assert_eq!(next["inform_notice_2nd"], original["inform_notice_2nd"]);
        assert_eq!(next["durability"], original["durability"]);
        assert_eq!(next["inventory"], json!([[17, 498100002, 1], [65, 51, 1]]));
        assert_eq!(next["equipment"][6], json!([17, 498100001]));
        let restored = crate::worn_inventory::ordinary_worn13(&updated, now).unwrap();
        assert!(
            restored[3..]
                .chunks_exact(153)
                .any(|r| r[..2] == 13u16.to_le_bytes() && r[2..6] == 498100001u32.to_le_bytes())
        );
        assert!(matches!(
            plan(&snapshot(&updated), &updated, request, now).unwrap(),
            Plan::Reject(true)
        ));
        for (key, record) in [
            ("inventory_locks", json!({"16":true})),
            ("equipment_lock", json!({"65553":true})),
            ("other_links", json!({"source":17})),
        ] {
            let mut state = original.clone();
            state[key] = record;
            owner.state_json = state.to_string();
            assert!(matches!(
                plan(&snapshot(&owner), &owner, request, now).unwrap(),
                Plan::Reject(true)
            ));
        }
    }

    #[test]
    #[ignore = "requires private 86 I indices"]
    fn starter_wear_i() {
        if !crate::starter86::enabled() {
            return;
        }
        let now = 1798300000;
        let mut owner = row(json!([]));
        owner.level = 86;
        owner.state_json=json!({"level":86,"job":0,"grow_type":1,"ex_equip_slot_stat":3,"inventory":[[9,400050092,1]],"equipment":[],"equipment_craft":{"9":{"Item":400050092,"GrowthUntil":now+60}}}).to_string();
        let request = Request {
            first_list: 0,
            first: 9,
            first_code: 400050092,
            second_list: 3,
            second: 14,
            second_code: u32::MAX,
            count: 1,
        };
        assert!(matches!(
            plan(&snapshot(&owner), &owner, request, now + 60).unwrap(),
            Plan::Reject(_)
        ));
        let Plan::Changed { row: updated, .. } =
            plan(&snapshot(&owner), &owner, request, now).unwrap()
        else {
            panic!("failed to equip live rental")
        };
        let state = updated.state().unwrap();
        assert_eq!(state["equipment_craft"]["65549"]["GrowthUntil"], now + 60);
        assert!(crate::craft::growth_expired(
            &state,
            65549,
            400050092,
            now + 60
        ));
        let mut state = state;
        state["inventory"] = json!([[9, 400050092, 1]]);
        state["equipment_craft"]["9"] = json!({"Item":400050092,"GrowthUntil":now+120});
        owner.state_json = state.to_string();
        let Plan::Changed { row: replaced, .. } =
            plan(&snapshot(&owner), &owner, request, now + 60).unwrap()
        else {
            panic!("expired rental blocked replacement")
        };
        let result = replaced.state().unwrap();
        assert_eq!(result["equipment_craft"]["65549"]["GrowthUntil"], now + 120);
        assert!(result["equipment_craft"]["9"].is_null());
        assert!(crate::tutorial_flags::inventory(&result, now + 60).is_empty());
    }
    fn row(equipment: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "wear-scope-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 0,
            state_json: json!({"equipment": equipment}).to_string(),
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn earned_coat_exact_early_scope_not_catalog_expansion() {
        let mut request = Request {
            first_list: 0,
            first: 9,
            first_code: EARNED_COAT as u32,
            second_list: 3,
            second: 14,
            second_code: STARTER_COAT as u32,
            count: 1,
        };
        assert!(earned_coat_request(request));
        request.second_code = 0;
        assert!(!earned_coat_request(request));
        request.second_code = 400080188;
        assert!(!earned_coat_request(request));
        request.second_code = STARTER_COAT as u32;
        request.second = 15;
        assert!(!earned_coat_request(request));
        assert!(!ordinary_gear(EARNED_COAT));
        assert!(!ordinary_gear(STARTER_COAT));

        let mut role = row(json!([[13, STARTER_COAT]]));
        role.job = 9;
        role.level = 5;
        let state = json!({
            "grow_type": 0,
            "completed_quests": [3145],
            "accepted_quests": [4873],
            "tutorial_finished": true,
        });
        assert!(earned_coat_scope(&role, &state).unwrap());
        role.level = 4;
        assert!(!earned_coat_scope(&role, &state).unwrap());
        role.level = 5;
        role.job = 2;
        assert!(!earned_coat_scope(&role, &state).unwrap());
        role.job = 9;
        for (key, invalid) in [
            ("grow_type", json!(1)),
            ("completed_quests", json!([])),
            ("completed_quests", json!([3145, 4873])),
            ("accepted_quests", json!([])),
            ("tutorial_finished", json!(false)),
            ("skill_switch_cn", json!({})),
        ] {
            let mut changed = state.clone();
            changed[key] = invalid;
            assert!(!earned_coat_scope(&role, &changed).unwrap());
        }
    }

    #[test]
    fn hero_suffix_only_admits_low_level_main_hand_changes() {
        // Only post-save scope classification, never admission, inventory
        // creation or hero initialization.
        let mut before = row(json!([[11, 1], [12, 2]]));
        let mut nonweapon = row(json!([[11, 1], [12, 3]]));
        let mut weapon = row(json!([[11, 4], [12, 2]]));
        let mut unequipped = row(json!([[12, 2]]));
        let mut invalid = row(json!([[11, 1], [11, 1]]));
        for level in [1, 89, 90, 100] {
            before.level = level;
            nonweapon.level = level;
            weapon.level = level;
            unequipped.level = level;
            invalid.level = level;
            assert!(hero_suffix_scope(&before, &nonweapon));
            assert_eq!(hero_suffix_scope(&before, &weapon), level < 90);
            assert_eq!(hero_suffix_scope(&before, &unequipped), level < 90);
            assert_eq!(hero_suffix_scope(&unequipped, &weapon), level < 90);
            assert!(!hero_suffix_scope(&before, &invalid));
            assert!(!hero_suffix_scope(&invalid, &weapon));
        }
        before.level = 1;
        assert!(!hero_suffix_scope(&before, &weapon));
        assert!(hero_suffix_scope(&row(json!([])), &row(json!([[12, 2]]))));
    }
}
