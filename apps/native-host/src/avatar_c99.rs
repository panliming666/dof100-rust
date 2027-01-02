//! Ordinary two-piece avatar craft in the existing authorized Town domain.
//! Only source-pinned ordinary combiners, exact current held copies, original
//! server entropy, one compare-and-save and the original two result rows.
use crate::{
    avatar_c99_catalog::{Catalog, Formula},
    avatar_inventory::{self, Avatar},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    skill_switch_projection::SkillSwitchCatalog,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_avatar_craft_lifetime::{
    AvatarCraftLifetimeFailure, ExistingAvatarCraftPeriod, ExistingAvatarPairDuration,
    inspect_existing_avatar_pair_lifetime,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const INITIAL: &str = "请重新选择合成器和两件同部位的装扮。";
const TOWN: &str = "请回到城镇或赛丽亚房间使用。";
const CHANGED: &str = "物品、数量或位置有变动，请刷新后重新选择。";
const TOOL_LOCK: &str = "合成器或升级券已锁定、已过期或无法使用。";
const LOCK: &str = "选中的装扮已锁定。";
const TINT: &str = "选中装扮与染色记录不一致，已保留所有物品。";
const EXPIRED: &str = "装扮已过期。";
const MIXED: &str = "有期限和永久装扮不能混合合成。";
const DURATION: &str = "两件装扮的剩余时间之和超出可保存范围。";
const PART: &str = "两件装扮的部位必须相同。";
const CHOICE: &str = "请选择本职业、同部位的高级款式或随机款式。";
const ABILITY: &str = "该款式不能选择这个属性。";
const RECIPE: &str = "请选择目标部位。";
const FIT: &str = "本职业没有对应的装扮或属性，已保留所有材料。";
const SAVED: &str = "角色物品状态已改变，请刷新后再操作。";

#[derive(Clone, Copy, Debug)]
struct Request {
    tool_slot: u16,
    slots: [u16; 2],
    items: [u32; 2],
    chosen: Option<u32>,
    ability: Option<u16>,
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 22 || body[20] > 1 {
        return None;
    }
    let short = |at: usize| u16::from_le_bytes([body[at], body[at + 1]]);
    let word = |at: usize| u32::from_le_bytes([body[at], body[at + 1], body[at + 2], body[at + 3]]);
    let chosen = word(14);
    if (body[20] == 1 && chosen != 1) || (body[20] == 0 && chosen <= 1) {
        return None;
    }
    Some(Request {
        tool_slot: short(0),
        slots: [short(2), short(8)],
        items: [word(4), word(10)],
        chosen: (body[20] == 0).then_some(chosen),
        ability: (short(18) != u16::MAX).then_some(short(18)),
    })
}
fn allowed_slot(state: &Value, slot: i32) -> bool {
    (3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
// Routing discriminator only. The pinned source catalogue independently
// validates these same three tools before opening or crafting.
fn known_tool_id(item: i64) -> bool {
    matches!(item, 21 | 899 | 490704046)
}
fn locked_avatar(state: &Value, index: u16) -> bool {
    state
        .get("avatar_locks")
        .filter(|v| !v.is_null())
        .is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.contains_key(&index.to_string()))
        })
}
fn exact_cell(cell: &Value, avatar: &Avatar) -> bool {
    let fields = [
        i64::from(avatar.slot),
        avatar.item,
        i64::from(avatar.period),
        avatar.started,
        avatar.count,
        i64::from(avatar.ability),
    ];
    cell.as_array().is_some_and(|raw| {
        raw.len() >= 6 && raw.iter().zip(fields).all(|(a, b)| a.as_i64() == Some(b))
    })
}

fn draw_weighted(random: &mut impl LootRandom, pool: &[[u32; 2]]) -> Result<u32, &'static str> {
    let total = pool
        .iter()
        .try_fold(0u32, |sum, row| sum.checked_add(row[1]))
        .filter(|n| *n > 0)
        .ok_or(CHANGED)?;
    let mut ticket = random
        .draw(DrawKind::NextMax, 0, i64::from(total))
        .map_err(|_| CHANGED)?;
    if !(0..i64::from(total)).contains(&ticket) {
        return Err(CHANGED);
    }
    for &[item, weight] in pool {
        ticket -= i64::from(weight);
        if ticket < 0 {
            return Ok(item);
        }
    }
    Err(CHANGED)
}
fn draw_products(
    random: &mut impl LootRandom,
    formula: &Formula,
    request: Request,
    tool_index: usize,
    upper: usize,
) -> Result<(u32, Option<u32>), &'static str> {
    let product = match request.chosen {
        Some(item) if formula.advanced.iter().any(|p| p[0] == item) => item,
        Some(_) => return Err(CHOICE),
        None => draw_weighted(random, &formula.advanced)?,
    };
    let rate = i64::from(formula.rare_rate(tool_index, upper).ok_or(CHANGED)?);
    let roll = random
        .draw(DrawKind::NextMax, 0, 10_000)
        .map_err(|_| CHANGED)?;
    if !(0..10_000).contains(&roll) {
        return Err(CHANGED);
    }
    let bonus = if roll < rate {
        Some(draw_weighted(random, &formula.rare)?)
    } else {
        None
    };
    Ok((product, bonus))
}
struct Plan {
    next: CharacterRecord,
    product: Avatar,
    bonus: Option<Avatar>,
    request: Request,
    tool: u32,
    left: i64,
}

/// Detached preparation only. The production caller alone supplies the
/// authenticated current physical row and TrustedLootRandom.
fn plan(
    row: &CharacterRecord,
    request: Request,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Plan, &'static str> {
    let table = Catalog::pinned().map_err(|_| CHANGED)?;
    if row.level == 0 || row.job >= 16 || !(1..i64::from(u32::MAX)).contains(&now) {
        return Err(TOWN);
    }
    let mut state = row.state().map_err(|_| CHANGED)?;
    let before = state.clone();
    let source = i32::from(request.tool_slot);
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let at = bag
        .iter()
        .position(|item| item.0 == source)
        .ok_or(INITIAL)?;
    let tool = u32::try_from(bag[at].1).map_err(|_| INITIAL)?;
    let (tool_index, _) = table.tool(tool).ok_or(INITIAL)?;
    if request.slots[0] == request.slots[1] || !allowed_slot(&state, source) {
        return Err(CHANGED);
    }
    if !(1..=i64::from(u32::MAX)).contains(&bag[at].2) {
        return Err(CHANGED);
    }
    if bag.iter().filter(|item| item.0 == source).count() != 1
        || crate::tutorial_flags::locked(&state, source)
    {
        return Err(TOOL_LOCK);
    }
    // Reject noncanonical source slot aliases even if a permissive display
    // reader would present a count. There must be exactly one raw held stack.
    if !state
        .get("inventory")
        .and_then(Value::as_array)
        .is_some_and(|raw| {
            raw.iter()
                .filter(|cell| cell[0].as_i64() == Some(i64::from(source)))
                .count()
                == 1
                && raw.iter().any(|cell| {
                    cell[0].as_i64() == Some(i64::from(source))
                        && cell[1].as_u64() == Some(u64::from(tool))
                        && cell[2].as_i64() == Some(bag[at].2)
                })
        })
    {
        return Err(CHANGED);
    }

    let left = bag[at].2 - 1;
    if left == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, source, false, now) {
            return Err(TOOL_LOCK);
        }
    } else {
        bag[at].2 = left;
    }

    let avatars = avatar_inventory::read_bag(&state);
    let last = 119 + avatar_inventory::extra_slots(&state);
    let mut cells = state
        .get("avatar_inventory")
        .and_then(Value::as_array)
        .filter(|cells| cells.len() == avatars.len())
        .ok_or(CHANGED)?
        .clone();
    if avatars
        .iter()
        .map(|a| a.slot)
        .collect::<BTreeSet<_>>()
        .len()
        != avatars.len()
        || !avatars
            .iter()
            .all(|a| cells.iter().any(|raw| exact_cell(raw, a)))
    {
        return Err(CHANGED);
    }
    let mut tints = state
        .get("avatar_dyes")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let tints_map = tints.as_object_mut().ok_or(TINT)?;
    // Original source uses integer tint keys. Do not leave an unrecognized
    // alias of a consumed slot behind on the newly crafted item.
    if tints_map.keys().any(|key| {
        key.parse::<i32>()
            .ok()
            .is_none_or(|n| n.to_string() != *key)
    }) {
        return Err(TINT);
    }

    let mut input = Vec::with_capacity(2);
    let mut grades = Vec::with_capacity(2);
    for (slot, item) in request.slots.into_iter().zip(request.items) {
        let avatar = avatars
            .iter()
            .find(|a| a.slot == i32::from(slot))
            .ok_or(CHANGED)?;
        if slot > last
            || avatar.item != i64::from(item)
            || avatar.count != 1
            || !(0..=i32::from(u16::MAX)).contains(&avatar.ability)
        {
            return Err(CHANGED);
        }
        let (part, grade) = table.material(row.job, item).ok_or(CHANGED)?;
        if locked_avatar(&state, slot) {
            return Err(LOCK);
        }
        let key = slot.to_string();
        if let Some(tint) = tints_map.get(&key) {
            if tint["Item"].as_i64() != Some(avatar.item)
                || tint["Period"].as_i64() != Some(i64::from(avatar.period))
                || tint["Started"].as_i64() != Some(avatar.started)
                || tint["Color"].as_u64().is_none_or(|c| c > 47)
            {
                return Err(TINT);
            }
        }
        input.push(avatar);
        grades.push((part, grade));
    }
    let as_period = |a: &Avatar| ExistingAvatarCraftPeriod {
        period: a.period,
        purchased_at: a.started,
    };
    let lifetime = inspect_existing_avatar_pair_lifetime(ExistingAvatarPairDuration {
        same_current_owner: Some(true),
        distinct_legal_held_inputs: Some(true),
        first: as_period(input[0]),
        second: as_period(input[1]),
        now_unix: now,
    })
    .map_err(|err| match err {
        AvatarCraftLifetimeFailure::Expired => EXPIRED,
        AvatarCraftLifetimeFailure::Mixed => MIXED,
        AvatarCraftLifetimeFailure::Overflow => DURATION,
        AvatarCraftLifetimeFailure::Unproven => CHANGED,
    })?;
    let part = grades[0].0;
    if part != grades[1].0 {
        return Err(PART);
    }
    let formula = table.formula(row.job, part).ok_or(RECIPE)?;
    let ability = request
        .ability
        .unwrap_or(*formula.standard.first().ok_or(ABILITY)?);
    if !formula.standard.contains(&ability) {
        return Err(ABILITY);
    }
    let upper = grades.iter().filter(|g| g.1 == 2).count();
    let (product, bonus) = draw_products(random, formula, request, tool_index, upper)?;
    let rules = SkillSwitchCatalog::pinned().map_err(|_| CHANGED)?;
    if !rules.avatar_allowed(row, i64::from(product), part, i32::from(ability))
        || bonus.is_some_and(|item| {
            !rules.avatar_allowed(row, i64::from(item), part, i32::from(ability))
        })
    {
        return Err(FIT);
    }
    let result = |slot: u16, item: u32| Avatar {
        slot: i32::from(slot),
        item: i64::from(item),
        period: lifetime.equivalent_period,
        started: lifetime.equivalent_purchased_at,
        count: 1,
        ability: i32::from(ability),
    };
    let product = result(request.slots[0], product);
    let bonus = bonus.map(|item| result(request.slots[1], item));
    let raw_result = |a: &Avatar| json!([a.slot, a.item, a.period, a.started, a.count, a.ability]);
    cells.retain(|cell| {
        !request
            .slots
            .iter()
            .any(|slot| cell[0].as_u64() == Some(u64::from(*slot)))
    });
    if cells.len() + 2 != avatars.len() {
        return Err(CHANGED);
    }
    cells.push(raw_result(&product));
    if let Some(bonus) = &bonus {
        cells.push(raw_result(bonus));
    }
    cells.sort_by_key(|cell| cell[0].as_u64());
    for slot in request.slots {
        tints_map.shift_remove(&slot.to_string());
    }
    if tints_map.is_empty() {
        state
            .as_object_mut()
            .ok_or(CHANGED)?
            .shift_remove("avatar_dyes");
    } else {
        state["avatar_dyes"] = tints;
    }
    if last > 119 {
        state["avatar_expansion_stage"] = json!((last - 119) / 8);
    }
    state["avatar_inventory"] = json!(cells);
    let next = crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)
        .map_err(|_| CHANGED)?
        .ok_or(CHANGED)?;
    let next_state = next.state().map_err(|_| CHANGED)?;
    let saved = next_state
        .get("avatar_inventory")
        .and_then(Value::as_array)
        .ok_or(CHANGED)?;
    let saved_avatars = avatar_inventory::read_bag(&next_state);
    if saved != &cells
        || saved_avatars.len() != saved.len()
        || !saved.iter().any(|cell| exact_cell(cell, &product))
        || bonus
            .as_ref()
            .is_some_and(|bonus| !saved.iter().any(|cell| exact_cell(cell, bonus)))
    {
        return Err(CHANGED);
    }
    Ok(Plan {
        next,
        product,
        bonus,
        request,
        tool,
        left,
    })
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn tool_delta(slot: u16, item: u32, count: u32) -> EntryPacket {
    let mut body = vec![0, 1, 0];
    body.extend(
        dof100_wire::InventoryRow153 {
            slot,
            template: crate::starter86::client_template(i64::from(item)) as u32,
            quantity: count,
            attributes: [0; 143],
        }
        .encode(),
    );
    packet(0, 14, body)
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub replies: Vec<EntryPacket>,
}
fn failure(current: bool, reason: &str) -> Result<Outcome, StoreError> {
    let mut replies = vec![packet(1, 99, vec![0, 17, 0])];
    if current {
        for short in [false, true] {
            replies.push(packet(
                0,
                488,
                crate::town_entry::activity_body(&format!("装扮合成未消耗。{reason}"), short)?,
            ));
        }
    }
    Ok(Outcome {
        prepared: None,
        replies,
    })
}
fn replies(plan: &Plan, now: i64) -> Result<Vec<EntryPacket>, StoreError> {
    let mut ack = vec![1, 3, 0];
    ack.extend(plan.request.tool_slot.to_le_bytes());
    ack.extend(1u32.to_le_bytes());
    for slot in plan.request.slots {
        ack.push(1);
        ack.extend(slot.to_le_bytes());
        ack.extend(1u32.to_le_bytes());
    }
    for result in [Some(&plan.product), plan.bonus.as_ref()] {
        if let Some(a) = result {
            ack.extend((a.slot as u16).to_le_bytes());
            ack.extend((a.item as u32).to_le_bytes());
            ack.extend(
                avatar_inventory::expiry(a.period, a.started, now)?
                    .0
                    .to_le_bytes(),
            );
            ack.extend((a.ability as u16).to_le_bytes());
            ack.extend([0; 8]);
        } else {
            ack.extend([0; 12]);
        }
    }
    let mut packets = vec![
        packet(1, 99, ack),
        tool_delta(
            plan.request.tool_slot,
            if plan.left == 0 { u32::MAX } else { plan.tool },
            plan.left as u32,
        ),
    ];
    for slot in plan.request.slots {
        packets.push(packet(
            0,
            14,
            avatar_inventory::bag_delta(&plan.next, slot, now)?,
        ));
    }
    Ok(packets)
}
fn current_physical<'a>(
    snapshot: &'a NativeAccountSnapshot,
    selected: &CharacterRecord,
    fixed: Option<i64>,
) -> Result<Option<(&'a CharacterRecord, CharacterRecord)>, StoreError> {
    let owner = &selected.account_id;
    if snapshot.account.id != *owner
        || snapshot
            .globals
            .get("AccountFixedMaterials")
            .and_then(Value::as_object)
            .and_then(|m| m.get(owner))
            .is_none()
        || crate::legacy_fixed::blocked(&snapshot.globals, owner)
        || snapshot
            .globals
            .get("AccountFixedMaterialBlocks")
            .is_some_and(|v| !v.is_null() && !v.is_object())
        || crate::selection_session::fixed_view_revision(snapshot, owner)? != fixed
    {
        return Ok(None);
    }
    let mut owned = snapshot
        .characters
        .iter()
        .filter(|r| r.id == selected.id && r.account_id == *owner);
    let Some(physical) = owned.next() else {
        return Ok(None);
    };
    if owned.next().is_some() {
        return Ok(None);
    }
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(snapshot, &row)
        .as_ref()
        .ok()
        != Some(physical)
    {
        return Ok(None);
    }
    Ok(Some((physical, row)))
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current: bool,
    ordinary_no_activity: bool,
    now: i64,
    fixed: Option<i64>,
) -> Result<Outcome, StoreError> {
    let Some(request) = parse(body) else {
        return failure(current, INITIAL);
    };
    let Some(selected) = selected.filter(|_| current && ordinary_no_activity) else {
        return failure(current, TOWN);
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let (physical, row) = match current_physical(&snapshot, selected, fixed) {
        Ok(Some(current)) => current,
        Ok(None)
        | Err(StoreError::InvalidRecord | StoreError::RevisionConflict | StoreError::Unavailable) =>
        {
            return failure(current, SAVED);
        }
        Err(err) => return Err(err),
    };
    let mut plan = match plan(&row, request, now, &mut TrustedLootRandom) {
        Ok(plan) => plan,
        Err(reason) => return failure(current, reason),
    };
    let physical_next =
        match crate::selection_switch::source_selected_physical(&snapshot, &plan.next).and_then(
            |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, now),
        ) {
            Ok(next) => next,
            Err(_) => return failure(current, CHANGED),
        };
    // Build every reply before the save. There is no further draw or extra
    // grant on publication, and no source pass fact when activity is closed.
    plan.next = physical_next;
    let output = match replies(&plan, now) {
        Ok(output) => output,
        Err(_) => return failure(current, CHANGED),
    };
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &plan.next) {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return failure(current, SAVED);
        }
        Err(err) => return Err(err),
    };
    Ok(Outcome {
        prepared: Some(saved),
        replies: output,
    })
}

pub(crate) fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    allowed: bool,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let (list, at) = if body.len() == 10 {
        (0, 2)
    } else if body.len() >= 15 {
        (body[2], 3)
    } else {
        return Ok(None);
    };
    let slot = u16::from_le_bytes(
        body[..2]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    );
    let instance = u32::from_le_bytes(
        body[at..at + 4]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    );
    let code = u32::from_le_bytes(
        body[at + 4..at + 8]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    );
    let deny = || {
        Some(vec![packet(
            1,
            44,
            crate::pet_rename::item_use_rejection(body),
        )])
    };
    let Some(row) = selected else {
        return Ok(if known_tool_id(i64::from(code)) {
            deny()
        } else {
            None
        });
    };
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let source = i32::from(slot);
    let actual = bag.iter().find(|item| item.0 == source);
    if !known_tool_id(i64::from(code)) && !actual.is_some_and(|v| known_tool_id(v.1)) {
        return Ok(None);
    }
    let table = Catalog::pinned()?;
    let Some(actual) = actual.filter(|v| {
        u32::try_from(v.1)
            .ok()
            .is_some_and(|id| table.tool(id).is_some())
            && (1..=i64::from(u32::MAX)).contains(&v.2)
    }) else {
        return Ok(deny());
    };
    if !allowed
        || row.level == 0
        || list != 0
        || !allowed_slot(&state, source)
        || crate::tutorial_flags::locked(&state, source)
        || bag.iter().filter(|item| item.0 == source).count() != 1
        || (code != 0 && i64::from(code) != actual.1)
        || (body.len() == 10 && code == 0)
    {
        return Ok(deny());
    }
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    ack.push(0);
    ack.extend(instance.to_le_bytes());
    ack.extend((actual.1 as u32).to_le_bytes());
    Ok(Some(vec![
        packet(1, 44, ack),
        tool_delta(slot, actual.1 as u32, actual.2 as u32),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    const NOW: i64 = 1_798_300_800;
    struct Scripted(VecDeque<(i64, i64)>);
    impl LootRandom for Scripted {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            let (expected, value) = self.0.pop_front().expect("unexpected draw");
            assert_eq!(max, expected);
            Ok(value)
        }
    }
    fn fixture() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-unit-owner".into(),
            slot: 0,
            name: "A".into(),
            level: 1,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({
                "inventory":[[65,21,2],[66,10312154,1]],
                "avatar_inventory":[[1,39000,3,0,1,0],[2,39020,3,0,1,0],[5,39024,3,0,1,4]],
                "avatar_dyes":{"1":{"Item":39000,"Period":3,"Started":0,"Color":3},
                               "5":{"Item":39024,"Period":3,"Started":0,"Color":4}},
                "unit_marker":{"preserve":true}
            })
            .to_string(),
        }
    }
    fn request() -> Request {
        Request {
            tool_slot: 65,
            slots: [1, 2],
            items: [39000, 39020],
            chosen: Some(39086),
            ability: Some(0),
        }
    }
    fn edit(row: &CharacterRecord, f: impl FnOnce(&mut Value)) -> CharacterRecord {
        let mut s = row.state().unwrap();
        f(&mut s);
        CharacterRecord {
            state_json: s.to_string(),
            ..row.clone()
        }
    }
    #[test]
    fn selected_source_style_consumes_exact_owned_pair_and_tool_once() {
        let row = fixture();
        let before = row.state().unwrap();
        let mut random = Scripted(VecDeque::from([(10_000, 1275)]));
        let planned = plan(&row, request(), NOW, &mut random).ok().unwrap();
        assert!(random.0.is_empty());
        let state = planned.next.state().unwrap();
        assert_eq!(state["inventory"], json!([[65, 21, 1], [66, 10312154, 1]]));
        assert_eq!(
            state["avatar_inventory"],
            json!([[1, 39086, 3, NOW, 1, 0], [5, 39024, 3, 0, 1, 4]])
        );
        assert_eq!(
            state["avatar_dyes"],
            json!({"5":{"Item":39024,"Period":3,"Started":0,"Color":4}})
        );
        assert_eq!(state["unit_marker"], before["unit_marker"]);
        assert_eq!(row.state().unwrap(), before);
        assert!(planned.bonus.is_none());
        assert_eq!(
            replies(&planned, NOW)
                .unwrap()
                .iter()
                .map(|p| p.opcode)
                .collect::<Vec<_>>(),
            [99, 14, 14, 14]
        );
        assert!(
            plan(
                &planned.next,
                request(),
                NOW,
                &mut Scripted(VecDeque::new())
            )
            .is_err()
        );
    }
    #[test]
    fn source_weighted_draw_order_and_timed_results_are_detached() {
        let table = Catalog::pinned().unwrap();
        let formula = table.formula(0, 0).unwrap();
        let total = |p: &[[u32; 2]]| p.iter().map(|v| i64::from(v[1])).sum();
        let mut random = Scripted(VecDeque::from([
            (total(&formula.advanced), 1000),
            (10_000, 0),
            (total(&formula.rare), 0),
        ]));
        let row = edit(&fixture(), |s| {
            s["avatar_inventory"][0] = json!([1, 39000, 1, NOW - 5 * 86400, 1, 0]);
            s["avatar_inventory"][1] = json!([2, 39020, 2, NOW - 29 * 86400, 1, 0]);
            s.as_object_mut().unwrap().shift_remove("avatar_dyes");
            s["inventory"][0][2] = json!(1);
        });
        let planned = plan(
            &row,
            Request {
                chosen: None,
                ..request()
            },
            NOW,
            &mut random,
        )
        .ok()
        .unwrap();
        assert!(random.0.is_empty());
        let s = planned.next.state().unwrap();
        assert_eq!(s["inventory"], json!([[66, 10312154, 1]]));
        assert_eq!(
            s["avatar_inventory"],
            json!([
                [1, 39087, 2, NOW - 27 * 86400, 1, 0],
                [2, 401550100, 2, NOW - 27 * 86400, 1, 0],
                [5, 39024, 3, 0, 1, 4]
            ])
        );
        assert_eq!(
            avatar_inventory::expiry(2, planned.product.started, NOW)
                .unwrap()
                .0,
            3 * 86400
        );
        assert_eq!(row.state().unwrap()["inventory"][0][2], json!(1));
    }
    #[test]
    fn invalid_stale_locked_and_mixed_inputs_never_draw() {
        let row = fixture();
        for req in [
            Request {
                slots: [1, 1],
                ..request()
            },
            Request {
                items: [39001, 39020],
                ..request()
            },
            Request {
                chosen: Some(39020),
                ..request()
            },
            Request {
                ability: Some(65000),
                ..request()
            },
        ] {
            assert!(plan(&row, req, NOW, &mut Scripted(VecDeque::new())).is_err());
        }
        for denied in [
            edit(&row, |s| s["inventory_locks"] = json!({"65":true})),
            edit(&row, |s| s["avatar_locks"] = json!({"1":true})),
            edit(&row, |s| s["avatar_dyes"]["1"]["Item"] = json!(39020)),
            edit(&row, |s| {
                let tint = s["avatar_dyes"]
                    .as_object_mut()
                    .unwrap()
                    .shift_remove("1")
                    .unwrap();
                s["avatar_dyes"]["01"] = tint;
            }),
            edit(&row, |s| {
                s["avatar_inventory"][1][2] = json!(2);
                s["avatar_inventory"][1][3] = json!(NOW);
            }),
            edit(&row, |s| {
                s["avatar_inventory"][1][2] = json!(1);
                s["avatar_inventory"][1][3] = json!(NOW - 7 * 86400);
            }),
            edit(&row, |s| s["inventory"][0][1] = json!(490706390)),
        ] {
            let original = denied.clone();
            assert!(plan(&denied, request(), NOW, &mut Scripted(VecDeque::new())).is_err());
            assert_eq!(denied, original);
        }
    }
    #[test]
    fn source_tool_ranges_and_exact_current_physical_authority() {
        for stage in 0..=3 {
            let state = json!({"inventory_expansion_stage":stage});
            for slot in [3, 8, 65, 96 + stage * 8] {
                assert!(allowed_slot(&state, slot));
            }
            for slot in [2, 9, 64, 97 + stage * 8, 121] {
                assert!(!allowed_slot(&state, slot));
            }
        }
        let existing = fixture();
        let mut snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{
                "synthetic-unit-owner":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
            }}),
            account: crate::store::AccountRecord {
                id: existing.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![existing.clone()],
        };
        assert!(
            current_physical(&snapshot, &existing, None)
                .unwrap()
                .is_some()
        );
        assert!(
            current_physical(&snapshot, &existing, Some(0))
                .unwrap()
                .is_none()
        );
        let stale = edit(&existing, |s| s["inventory"][0][2] = json!(3));
        assert!(current_physical(&snapshot, &stale, None).unwrap().is_none());
        let mut wrong_owner = existing.clone();
        wrong_owner.account_id = "synthetic-other".into();
        assert!(
            current_physical(&snapshot, &wrong_owner, None)
                .unwrap()
                .is_none()
        );
        snapshot.characters.push(existing.clone());
        assert!(
            current_physical(&snapshot, &existing, None)
                .unwrap()
                .is_none()
        );
        snapshot.characters.pop();
        snapshot.globals["AccountFixedMaterialBlocks"] = json!({"synthetic-unit-owner":true});
        assert!(
            current_physical(&snapshot, &existing, None)
                .unwrap()
                .is_none()
        );
        snapshot.globals = json!({});
        assert!(
            current_physical(&snapshot, &existing, None)
                .unwrap()
                .is_none()
        );
    }
}
