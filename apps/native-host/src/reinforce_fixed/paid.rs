//! C80 normal enhancement. Keep costs, the roll and the failure refund in a
//! single staged change. The fixed ticket route has a different failure rule.
use super::*;
use crate::terranium_sale::{locked_for_craft, material_slot};
use sha2::{Digest, Sha256};

type Position = (u32, u32, i32, i32);
// Inclusive ID range, internal slot, equipment level, rarity, EQU grade, repair grade.
type Gear = (u32, u32, u8, u8, u8, u8, u8);
type Bag = Vec<(i32, i64, i64)>;
#[derive(Deserialize)]
struct Costs {
    // Columns 8..15: weapon/other failure, two (penalty, loss) pairs, material, count.
    steps: [[i32; 8]; 31],
    cost: Vec<f32>,
    high: [f32; 5],
    quality: [f32; 8],
    high_quality: [f32; 8],
    by_part: [f32; 13],
    weight: Vec<f32>,
}
#[derive(Deserialize)]
struct Prices {
    tables: [Costs; 2],
    ranges: Vec<Gear>,
}

fn prices() -> Result<&'static Prices, StoreError> {
    static DATA: OnceLock<Result<Prices, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let bytes = STANDARD
            .decode(
                include_str!("../../resources/native-entry/paid-upgrade.b64")
                    .lines()
                    .collect::<String>(),
            )
            .map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(bytes.as_slice())
            .take(1_215_314)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if format!("{:x}", Sha256::digest(&raw))
            != "fe0b9343ab8afa73e7d8d09dc170bbc465fad485477d4ed9bc3cd6517b87ffc1"
        {
            return Err(invalid());
        }
        serde_json::from_slice(&raw).map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
fn gear(item: u32) -> Option<Gear> {
    let ranges = &prices().ok()?.ranges;
    ranges
        .get(ranges.partition_point(|r| r.1 < item))
        .filter(|r| r.0 <= item)
        .copied()
}
pub(crate) fn gear_metadata(item: u32) -> Option<(u8, u8, u8)> {
    gear(item).map(|r| (r.2, r.3, r.4))
}
impl Costs {
    // FreshRoot rounds each individual multiplication in single precision.
    fn gold(&self, meta: Gear, amp: bool, from: usize) -> Option<i64> {
        let (_, _, part, level, quality, grade, amp_grade) = meta;
        let actor = (11u8..=25).find(|a| crate::worn_inventory::internal_slot(*a) == part)?;
        let kind = if part == 24 {
            0
        } else {
            actor.checked_sub(if actor > 24 { 13 } else { 12 })?
        };
        let (base, q) = if level >= 96 {
            (
                self.high[(level - 96) as usize],
                self.high_quality[quality as usize],
            )
        } else {
            (
                *self
                    .cost
                    .get(if amp { amp_grade } else { grade } as usize)?,
                self.quality[quality as usize],
            )
        };
        let round = |v: f32| (v + 0.5) as i64;
        let cost = round(base * self.by_part[kind as usize]);
        let cost = round(cost as f32 * q);
        let cost = if amp {
            cost
        } else {
            round(cost as f32 * self.weight.get(from)?)
        };
        (cost > 0).then_some(cost)
    }
}
#[derive(Clone, Copy)]
struct Attempt {
    method: u8,
    list: u8,
    slot: u16,
    item: u32,
    source: i16,
    guard: i16,
}
impl Attempt {
    fn parse(body: &[u8]) -> Option<Self> {
        if !(20..=148).contains(&body.len())
            || !matches!(body[1], 0 | 3)
            || body[0] > 1
            || u32::from_le_bytes(body[12..16].try_into().ok()?) as usize != body.len() - 20
        {
            return None;
        }
        let r = Self {
            method: body[0],
            list: body[1],
            slot: u16::from_le_bytes(body[2..4].try_into().ok()?),
            item: u32::from_le_bytes(body[4..8].try_into().ok()?),
            source: i16::from_le_bytes(body[8..10].try_into().ok()?),
            guard: i16::from_le_bytes(body[10..12].try_into().ok()?),
        };
        ([r.source, r.guard].iter().all(|&i| i == -1 || i >= 3)
            && (r.guard < 0 || r.source != r.guard))
            .then_some(r)
    }
    fn key(self, part: u8, state: &Value, bag: &Bag) -> Result<i32, StoreError> {
        let slot = i32::from(self.slot);
        if self.list == 3 {
            let actor = u8::try_from(self.slot).map_err(|_| invalid())?;
            let mut items = state["equipment"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .filter(|v| v[0].as_u64() == Some(part.into()));
            if !(11..=25).contains(&actor)
                || crate::worn_inventory::internal_slot(actor) != part
                || items.next().and_then(|v| v[1].as_u64()) != Some(self.item.into())
                || items.next().is_some()
            {
                return Err(invalid());
            }
            Ok(65536 + i32::from(part))
        } else if bag_slot(state, slot, true) && bag.contains(&(slot, self.item.into(), 1)) {
            Ok(slot)
        } else {
            Err(invalid())
        }
    }
    fn ack(
        self,
        left: u32,
        old: u8,
        result: u8,
        rank: u8,
        refund: Option<(u16, u32, u32)>,
    ) -> Vec<u8> {
        let mut a = vec![1, self.method];
        a.extend(self.source.to_le_bytes());
        a.extend(left.to_le_bytes());
        a.extend(self.guard.to_le_bytes());
        a.extend([
            u8::from(self.guard >= 0 && result == 2),
            old,
            result,
            rank,
            self.list,
        ]);
        a.extend(self.slot.to_le_bytes());
        a.extend(u16::MAX.to_le_bytes());
        if result == 3 {
            a.push(u8::from(refund.is_some()));
            if let Some((pos, id, qty)) = refund {
                a.extend(pos.to_le_bytes());
                a.extend(id.to_le_bytes());
                a.extend(qty.to_le_bytes());
            }
        }
        a.extend(u16::MAX.to_le_bytes());
        a.extend([0; 6]);
        a
    }
}
// PortableReinforcement + CharStore.PortableAmplifier. The two permanent
// Danjin tools use the K/L jar switch at both C44 and C80, independently
// of the NPC and dated shop supplies. Only the held item decides the method.
fn tool(item: i64, classic_enabled: bool) -> Option<u8> {
    match item {
        490711026 if classic_enabled && crate::campaign86::k_profile() => Some(0),
        490711027 if classic_enabled && crate::campaign86::k_profile() => Some(1),
        490021325 | 490710149 | 490710161 | 490710876 => Some(0),
        490021326 | 490023466 | 490710152 | 490710162 | 490710877 => Some(1),
        _ => None,
    }
}
pub(crate) fn portable(item: i64, classic_enabled: bool) -> bool {
    tool(item, classic_enabled).is_some()
}
fn current_tool(state: &Value, id: i64, now: i64) -> bool {
    let calendar = crate::period_inventory::calendar(now);
    match id {
        490710149 | 490710152 => state["cash_item_inventory_month"]
            .as_str()
            .is_none_or(|stamp| stamp >= calendar.month.as_str()),
        490710161 | 490710162 => state["monday_shop_inventory_week"]
            .as_str()
            .is_none_or(|stamp| stamp >= calendar.monday.as_str()),
        _ => true,
    }
}

fn guild_bonus(globals: &Value, character: u16, now: i64, amp: bool) -> Result<i64, StoreError> {
    let book = &globals["Guilds"];
    let Some(guild) = book["People"][character.to_string()]["Guild"]
        .as_i64()
        .filter(|v| *v > 0)
    else {
        return Ok(0);
    };
    let group = &book["Groups"][guild.to_string()];
    let ext = &group["Extension"];
    if group["Id"].as_i64() != Some(guild)
        || (amp
            && ext["Facilities"]["400001067"]["Contract"]
                .as_i64()
                .is_none_or(|v| v <= now))
    {
        return Ok(0);
    }
    let mut best = [0, 0];
    let bounds = if amp { 8001..=8008 } else { 3001..=3010 };
    for b in ext["Benefits"].as_array().into_iter().flatten() {
        let Some(id) = b["Id"].as_i64().filter(|id| bounds.contains(id)) else {
            continue;
        };
        if b["Craft"].as_bool() != Some(false) || b["Ends"].as_i64().is_none_or(|v| v <= now) {
            continue;
        }
        let owner = if id % 2 == 1 { 0 } else { i64::from(character) };
        if b["Character"].as_i64() != Some(owner) {
            continue;
        }
        let value = crate::guild::n(b, "Value")?;
        if value
            != if amp {
                (id - 7999) / 2 + 1
            } else {
                (id - 2999) / 2
            }
        {
            return Err(invalid());
        }
        let slot = usize::from(owner != 0);
        best[slot] = best[slot].max(value);
    }
    Ok(best.iter().sum::<i64>() * 1000)
}
struct Inputs<'a> {
    globals: &'a Value,
    position: Position,
    now: i64,
    now_ms: i64,
    classic_enabled: bool,
}
fn vendor(
    row: &CharacterRecord,
    amp: bool,
    (town, area, x, y): Position,
) -> Result<bool, StoreError> {
    let (t, a, sx, sy, min, quest) = if amp {
        (41, 1, 789, 105, 30, 3223)
    } else {
        (39, 0, 2701, 156, 17, 3156)
    };
    Ok(town == t
        && area == a
        && x.abs_diff(sx) <= 180
        && y.abs_diff(sy) <= 100
        && row.level >= min
        && crate::quests::NativeQuestCatalog::pinned()?
            .effective_completed(row)?
            .contains(&quest))
}

struct Charge {
    spent_fixed: i64,
    refresh: Option<i32>,
    left: u32,
}
fn consume(bag: &mut Bag, slot: i32, qty: i64) -> Result<(), StoreError> {
    let at = bag
        .iter()
        .position(|v| v.0 == slot && v.2 >= qty)
        .ok_or_else(invalid)?;
    bag[at].2 -= qty;
    if bag[at].2 == 0 {
        bag.remove(at);
    }
    Ok(())
}

fn charge(
    input: &Inputs<'_>,
    row: &CharacterRecord,
    state: &mut Value,
    bag: &mut Bag,
    r: Attempt,
    meta: Gear,
    from: usize,
) -> Result<Charge, StoreError> {
    let amp = r.method == 1;
    let table = &prices()?.tables[usize::from(amp)];
    let step = table.steps[from];
    let material = i64::from(step[6]);
    let slot = i32::from(r.source);
    let fixed = input.globals["AccountFixedMaterials"][&row.account_id]["Counts"][4]
        .as_i64()
        .unwrap_or(0);
    let id = match slot {
        -1 => material,
        367 if !amp && fixed > 0 => 3037,
        _ => bag.iter().find(|v| v.0 == slot).ok_or_else(invalid)?.1,
    };
    if slot >= 0 && locked_for_craft(state, slot) {
        return Err(invalid());
    }
    let mut spent_fixed = 0;
    if id == material {
        let cost = table.gold(meta, amp, from).ok_or_else(invalid)?;
        let gold = i64::from(crate::ordinary3_pickup::wallet(state, "gold"));
        if gold < cost || !vendor(row, amp, input.position)? {
            return Err(invalid());
        }
        let mut need = i64::from(step[7]);
        let mut stacks: Vec<_> = bag
            .iter()
            .copied()
            .filter(|v| {
                v.1 == material
                    && (material_slot(state, v.0) || amp && bag_slot(state, v.0, false))
                    && !locked_for_craft(state, v.0)
            })
            .collect();
        if !amp && fixed > 0 && !locked_for_craft(state, 367) {
            stacks.push((367, 3037, fixed))
        }
        if slot >= 0 && !stacks.iter().any(|v| v.0 == slot) {
            return Err(invalid());
        }
        stacks.sort_by_key(|v| (v.0 != slot, v.0 != 367, v.0));
        for (pos, _, qty) in stacks {
            let take = qty.min(need);
            if pos == 367 {
                spent_fixed = take;
            } else {
                consume(bag, pos, take)?
            }
            need -= take;
            if need == 0 {
                break;
            }
        }
        if need != 0 {
            return Err(invalid());
        }
        state["gold"] = json!(gold - cost);
    } else {
        if tool(id, input.classic_enabled) != Some(r.method)
            || (matches!(id, 490711026 | 490711027) && !(1..=100).contains(&meta.3))
            || !bag_slot(state, slot, false)
            || !current_tool(state, id, input.now)
            || (id == 490023466 && from > 6)
            || (amp && id >= 490710000 && meta.3 < 55)
        {
            return Err(invalid());
        }
        if id >= 490710000 {
            let expires = input.now_ms.checked_add(1000).ok_or_else(invalid)?;
            let cd = &mut state["portable_upgrade_ready_ms"];
            if cd.is_null() {
                *cd = json!({});
            }
            if !cd.is_object()
                || cd[id.to_string()]
                    .as_i64()
                    .is_some_and(|v| v > input.now_ms)
            {
                return Err(invalid());
            }
            cd[id.to_string()] = json!(expires);
        }
        consume(bag, slot, 1)?;
    }
    let left = if slot == 367 {
        fixed - spent_fixed
    } else {
        bag.iter().find(|v| v.0 == slot).map_or(0, |v| v.2)
    };
    Ok(Charge {
        spent_fixed,
        refresh: (amp && id != material && r.list == 0).then_some(i32::from(r.slot)),
        left: u32::try_from(left).map_err(|_| invalid())?,
    })
}

fn reserve(state: &Value, bag: &Bag, id: i64, n: i64) -> Result<i32, StoreError> {
    let usable = |s| material_slot(state, s) && !locked_for_craft(state, s);
    bag.iter()
        .filter(|v| v.1 == id && usable(v.0) && v.2 + n <= i64::from(i32::MAX))
        .map(|v| v.0)
        .min()
        .or_else(|| (121..=176).find(|&s| usable(s) && bag.iter().all(|v| v.0 != s)))
        .ok_or_else(invalid)
}

struct ResultPlan {
    row: CharacterRecord,
    spent_fixed: i64,
    refresh: Option<i32>,
    worn: Option<(u8, u8)>,
    item: u32,
    ack: Vec<u8>,
}
fn attempt(
    input: &Inputs<'_>,
    row: &CharacterRecord,
    r: Attempt,
    random: &mut impl LootRandom,
) -> Result<ResultPlan, StoreError> {
    let meta = gear(r.item).ok_or_else(invalid)?;
    let (_, _, part, level, rarity, _, _) = meta;
    let amp = r.method == 1;
    if (!amp && target(r.item, row.level)? != Some(part))
        || (amp && !crate::amplify::eligible(r.item.into(), row.level)?)
    {
        return Err(invalid());
    }
    let prior = row.state()?;
    let mut state = prior.clone();
    let original = crate::tutorial_flags::inventory(&prior, input.now);
    let mut bag = original.clone();
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len()
        || bag
            .iter()
            .any(|v| v.2 <= 0 || v.2 > i64::from(i32::MAX) || (363..=374).contains(&v.0))
    {
        return Err(invalid());
    }
    let key = r.key(part, &prior, &bag)?;
    let max = crate::repair_catalog::max_durability(r.item)?;
    if locked_for_craft(&prior, key)
        || (max > 0
            && crate::personal_cargo::durability_at(&prior, key)
                .is_some_and(|v| v < i32::from(max)))
    {
        return Err(invalid());
    }
    let mut craft = NativeCraftView::read(&prior)?
        .states
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CraftState {
            item: r.item.into(),
            ..Default::default()
        });
    if craft.item != i64::from(r.item)
        || craft.growth_until != 0
        || craft.privilege_lease != 0
        || !(0..31).contains(&craft.upgrade)
        || (!amp && craft.r#type != 0)
        || (amp && !(1..=4).contains(&craft.r#type))
        || !(0..=100000).contains(&craft.reinforce11)
        || !(0..=100000).contains(&craft.reinforce12)
    {
        return Err(invalid());
    }
    let from = craft.upgrade as usize;
    let step = prices()?.tables[usize::from(amp)].steps[from];
    let kind = usize::from(part != 11);
    let penalty = step[2 + 2 * kind];
    let loss = step[3 + 2 * kind];
    let guard = i32::from(r.guard);
    let guard_id = if amp { 490711038 } else { 490711037 };
    if guard >= 0
        && (penalty != 3
            || !material_slot(&prior, guard)
            || locked_for_craft(&prior, guard)
            || !bag.iter().any(|v| v.0 == guard && v.1 == guard_id))
    {
        return Err(invalid());
    }
    let bill = charge(input, row, &mut state, &mut bag, r, meta, from)?;
    // No draw if a destructive failure could not return its residue.
    let refund = if penalty == 3 && guard < 0 {
        let weight = [0f32, 0., 1., 1.2, 1.5, 1., 1.3, 1.5][rarity as usize];
        let qty = ((craft.upgrade - 9).max(0).pow(2) as f32 * weight) as i64;
        if !amp && (qty <= 0 || level < 40 || craft.no_disassembly) {
            return Err(invalid());
        }
        if qty > 0 {
            let id = if amp { 3244 } else { 3243 };
            Some((reserve(&prior, &bag, id, qty)?, id, qty))
        } else {
            None
        }
    } else {
        None
    };
    let counter = match (amp, part, from) {
        (false, 11, 10) => Some(&mut craft.reinforce11),
        (false, 11, 11) => Some(&mut craft.reinforce12),
        _ => None,
    };
    let secret = if amp {
        "shop_amplification_secret_until"
    } else {
        "shop_reinforcement_secret_until"
    };
    let failure = i64::from(step[kind])
        - counter.as_deref().copied().map_or(0, i64::from)
        - if prior[secret].as_i64().is_some_and(|v| v > input.now_ms) {
            1000
        } else {
            0
        }
        - guild_bonus(input.globals, row.id, input.now, amp)?;
    let draw = random.draw(DrawKind::NextMax, 0, 100000)?;
    if !(0..100000).contains(&draw) {
        return Err(invalid());
    }
    let success = draw >= failure;
    if let Some(c) = counter {
        *c = if success { 0 } else { (*c + 1000).min(100000) }
    }
    let result = if success {
        craft.upgrade += 1;
        0
    } else if guard >= 0 {
        consume(&mut bag, guard, 1)?;
        craft.upgrade = 0;
        2
    } else {
        match penalty {
            1 => 1,
            2 => {
                craft.upgrade = (craft.upgrade - loss).max(0);
                2
            }
            3 => {
                craft.upgrade = 0;
                if r.list == 3 {
                    state["equipment"]
                        .as_array_mut()
                        .ok_or_else(invalid)?
                        .retain(|v| v[0].as_u64() != Some(part.into()));
                    if !crate::tutorial_flags::clear_position(
                        &mut state, &prior, key, false, input.now,
                    ) {
                        return Err(invalid());
                    }
                    if !original.iter().any(|v| v.0 == i32::from(part)) {
                        for name in ["durability", "unsealed"] {
                            if let Some(map) = state.get_mut(name).and_then(Value::as_object_mut) {
                                map.remove(&part.to_string());
                            }
                        }
                    }
                } else {
                    consume(&mut bag, key, 1)?;
                }
                if let Some((pos, id, n)) = refund {
                    if let Some(stack) = bag.iter_mut().find(|v| v.0 == pos) {
                        stack.2 += n;
                    } else {
                        bag.push((pos, id, n));
                    }
                }
                3
            }
            _ => return Err(invalid()),
        }
    };
    for &(slot, id, _) in &original {
        if !bag.iter().any(|v| v.0 == slot && v.1 == id)
            && !crate::tutorial_flags::clear_position(&mut state, &prior, slot, false, input.now)
        {
            return Err(invalid());
        }
    }
    if result != 3 {
        if state["equipment_craft"].is_null() {
            state["equipment_craft"] = json!({});
        }
        let records = state["equipment_craft"]
            .as_object_mut()
            .ok_or_else(invalid)?;
        let entry = records.entry(key.to_string()).or_insert(Value::Null);
        if entry.is_null() {
            *entry = serde_json::to_value(&craft).map_err(|_| invalid())?;
        } else if entry.is_object() {
            entry["Upgrade"] = json!(craft.upgrade);
            entry["Reinforce11"] = json!(craft.reinforce11);
            entry["Reinforce12"] = json!(craft.reinforce12);
        } else {
            return Err(invalid());
        }
    }
    let row = crate::tutorial_flags::write_received_untimed(row, state, &bag, input.now, |id| {
        matches!(id, 3243 | 3244).then_some(0)
    })?
    .ok_or_else(invalid)?;
    let checked = row.state()?;
    let mut actual = crate::tutorial_flags::inventory(&checked, input.now);
    bag.sort_unstable();
    actual.sort_unstable();
    if actual != bag
        || NativeCraftView::read(&checked)?.states.get(&key) != (result != 3).then_some(&craft)
    {
        return Err(invalid());
    }
    let returns = refund.map(|(slot, id, n)| (slot as u16, id as u32, n as u32));
    Ok(ResultPlan {
        row,
        spent_fixed: bill.spent_fixed,
        refresh: bill.refresh,
        worn: (r.list == 3).then_some((r.slot as u8, part)),
        item: if result == 3 { 0 } else { r.item },
        ack: r.ack(bill.left, from as u8, result, craft.upgrade as u8, returns),
    })
}

pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context<'_>,
    position: Position,
    now_ms: i64,
    classic_enabled: bool,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        packets: vec![packet(1, 80, vec![0, 19, 0])],
        worn: false,
    };
    let Some(r) = Attempt::parse(body) else {
        return Ok(reject());
    };
    let Some(selected) = selected
        .filter(|_| c.current && c.phase == "Town" && crate::campaign86::single_awakening())
    else {
        return Ok(reject());
    };
    let prepared = (|| {
        let owner = &selected.account_id;
        let snapshot = store.account_snapshot(owner)?;
        let physical = snapshot
            .characters
            .iter()
            .find(|v| v.id == selected.id)
            .ok_or_else(invalid)?;
        if (selected != physical
            && selected != &crate::selection_switch::source_selected_runtime(&snapshot, physical)?)
            || crate::selection_session::fixed_view_revision(&snapshot, owner)? != c.fixed_revision
        {
            return Err(invalid());
        }
        let before = crate::inventory::runtime_row(&snapshot, physical, c.now)?.state()?;
        let plan = attempt(
            &Inputs {
                globals: &snapshot.globals,
                position,
                now: c.now,
                now_ms,
                classic_enabled,
            },
            physical,
            r,
            &mut TrustedLootRandom,
        )?;
        let next =
            crate::selection_switch::commit_projection(&snapshot, physical, &plan.row, c.now)?;
        let saved = if plan.spent_fixed > 0 {
            let mut remaining = [0i64; 12];
            let stock = &snapshot.globals["AccountFixedMaterials"][owner]["Counts"];
            for (i, count) in remaining.iter_mut().enumerate() {
                *count = stock[i].as_i64().ok_or_else(invalid)?;
            }
            remaining[4] -= plan.spent_fixed;
            let globals = crate::bag_delete::remaining_globals(&snapshot, owner, &remaining)?;
            store.save_native_world_no_cera_delta_stage(&snapshot, &next, &globals, true)?
        } else {
            store.save_native_character_no_cera_delta_stage(&snapshot, &next)?
        };
        Ok((saved, before, plan))
    })();
    match prepared {
        Ok((saved, before, plan)) => super::publish(
            saved,
            before,
            c,
            plan.ack,
            plan.worn,
            plan.item,
            plan.refresh,
        ),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(reject())
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Roll(i64);
    impl LootRandom for Roll {
        fn draw(&mut self, _: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((min, max), (0, 100000));
            assert!((min..max).contains(&self.0), "invalid attempt reached draw");
            Ok(self.0)
        }
    }
    fn run(state: &Value, r: Attempt, roll: i64) -> Result<ResultPlan, StoreError> {
        let row = CharacterRecord {
            id: 1,
            account_id: "trial".into(),
            slot: 0,
            name: "fixture".into(),
            level: 86,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let globals = json!({"AccountFixedMaterials":{"trial":{"Version":1,"Revision":10,"Counts":[0,0,0,0,140,0,0,0,0,0,0,0]}}});
        let input = Inputs {
            globals: &globals,
            position: if r.method == 0 {
                (39, 0, 2701, 156)
            } else {
                (41, 1, 789, 105)
            },
            now: 1790000000,
            now_ms: 1790000000000,
            classic_enabled: false,
        };
        attempt(&input, &row, r, &mut Roll(roll))
    }
    fn request(method: u8, source: i16) -> Attempt {
        Attempt {
            method,
            source,
            guard: -1,
            list: 0,
            slot: 9,
            item: 27769,
        }
    }
    fn fixture(method: u8, rank: u8) -> Value {
        json!({"gold":10000000,"completed_quests":[3156,3223],"inventory":[[9,27769,1]],"equipment_craft":{"9":{"Item":27769,"Upgrade":rank,"Type":method,"Forge":5,"Quality":89,"Emblems":[123,456],"FutureField":17}}})
    }
    #[test]
    fn kiri_fixed_cubes_price_pity_and_fallback() {
        assert_eq!(gear_metadata(27769), Some((11, 80, 4)));
        let s = fixture(0, 10);
        let r = request(0, 367);
        let p = run(&s, r, 74999).unwrap();
        assert_eq!(p.spent_fixed, 120);
        assert_eq!(
            p.ack,
            [
                1, 0, 111, 1, 20, 0, 0, 0, 255, 255, 0, 10, 2, 7, 0, 9, 0, 255, 255, 255, 255, 0,
                0, 0, 0, 0, 0
            ]
        );
        let changed = p.row.state().unwrap();
        assert_eq!(changed["gold"], 10000000 - 749304);
        let c = &changed["equipment_craft"]["9"];
        assert_eq!(c["Reinforce11"], 1000);
        assert_eq!(c["Upgrade"], 7);
        for name in ["Quality", "Forge", "Emblems", "FutureField"] {
            assert_eq!(c[name], s["equipment_craft"]["9"][name]);
        }
        let mut retry = s.clone();
        retry["equipment_craft"]["9"]["Reinforce11"] = json!(1000);
        let p = run(&retry, request(0, -1), 74000).unwrap();
        assert_eq!(p.spent_fixed, 120);
        assert_eq!(&p.ack[11..14], &[10, 0, 11]);
        assert_eq!(
            p.row.state().unwrap()["equipment_craft"]["9"]["Reinforce11"],
            0
        );
        assert!(run(&fixture(0, 12), r, -1).is_err());
        assert!(run(&fixture(0, 19), r, -1).is_err());
        for (k, v) in [
            ("gold", json!(749303)),
            ("completed_quests", json!([])),
            ("equipment_lock", json!({"9":1})),
            ("durability", json!({"9":0})),
        ] {
            let mut bad = s.clone();
            bad[k] = v;
            assert!(run(&bad, r, -1).is_err());
        }
    }
    #[test]
    fn klonter_combines_stones_and_spends_guard_only_on_break() {
        let mut s = fixture(1, 10);
        s["inventory"] = json!([
            [9, 27769, 1],
            [121, 3242, 10],
            [123, 3242, 2],
            [122, 490711038, 2]
        ]);
        let r = Attempt {
            guard: 122,
            ..request(1, 123)
        };
        for (roll, level, left) in [(59999, 0, 1), (60000, 11, 2)] {
            let plan = run(&s, r, roll).unwrap();
            let changed = plan.row.state().unwrap();
            assert_eq!(changed["gold"], 10000000 - 489600);
            assert_eq!(changed["equipment_craft"]["9"]["Upgrade"], level);
            assert_eq!(changed["equipment_craft"]["9"]["Type"], 1);
            let bag = crate::tutorial_flags::inventory(&changed, 1790000000);
            assert_eq!(bag.len(), 3);
            assert!(bag.contains(&(121, 3242, 1)));
            assert!(bag.contains(&(122, 490711038, left)));
            assert_eq!(plan.spent_fixed, 0);
            assert_eq!(plan.ack[10], u8::from(level == 0));
        }
        assert!(run(&s, Attempt { guard: 121, ..r }, -1).is_err());
        let mut short = s.clone();
        short["inventory"][1][2] = json!(8);
        assert!(run(&short, r, -1).is_err());
        let plan = run(&s, request(1, 123), 0).unwrap();
        assert_eq!(plan.item, 0);
        assert_eq!(plan.ack[12], 3);
        assert_eq!(plan.ack[19], 1);
        let changed = plan.row.state().unwrap();
        assert!(changed["equipment_craft"]["9"].is_null());
        assert!(crate::tutorial_flags::inventory(&changed, 1790000000).contains(&(123, 3244, 1)));
    }

    #[test]
    #[ignore = "requires K/L classic jar profile"]
    fn danjin_portable_picker_and_confirm_use_one_held_tool() {
        assert!(crate::campaign86::k_profile());
        let now = 1790000000;
        let input = Inputs {
            globals: &Value::Null,
            position: (38, 0, 0, 0),
            now,
            now_ms: now * 1000,
            classic_enabled: true,
        };
        for (method, id, source) in [(0, 490711026u32, 3u8), (1, 490711027, 89)] {
            let mut state = fixture(method, 4);
            state["gold"] = json!(0);
            state["completed_quests"] = json!([]);
            state["inventory"] = json!([[9, 27769, 1], [source, id, 2]]);
            let mut row = crate::ordinary_hell::tests::fixture(json!([]))
                .characters
                .remove(0);
            row.state_json = state.to_string();
            let mut click = [0; 15];
            click[0] = source;
            click[7..11].copy_from_slice(&id.to_le_bytes());
            let open = |row: &CharacterRecord, town, visible| {
                crate::forge_zero::open_tool(Some(row), &click, town, now, None, visible)
                    .unwrap()
                    .unwrap()
            };
            let ack = open(&row, true, true);
            assert_eq!((ack[0].opcode, ack[0].body[0], ack[1].opcode), (44, 1, 14));
            assert_eq!(&ack[0].body[8..12], &id.to_le_bytes());
            assert_eq!(row.state().unwrap(), state);
            assert_eq!(open(&row, false, true)[0].body, [0, 20, 0]);
            assert_eq!(open(&row, true, false)[0].body, [0, 20, 0]);

            let mut body = [0; 20];
            body[0] = method;
            body[2] = 9;
            body[4..8].copy_from_slice(&27769u32.to_le_bytes());
            body[8] = source;
            body[10..12].fill(255);
            assert!(!super::super::handles(Some(&row), &body, now).unwrap());
            let request = Attempt::parse(&body).unwrap();
            // These limits are EQU levels, not the role level. Keep all
            // other eligibility checks in the ordinary C80 attempt.
            let minimum = if method == 1 { 55 } else { 1 };
            for level in [minimum - 1, minimum, 100, 101] {
                let mut meta = gear(request.item).unwrap();
                meta.3 = level;
                let mut stock = crate::tutorial_flags::inventory(&state, now);
                assert_eq!(
                    charge(
                        &input,
                        &row,
                        &mut state.clone(),
                        &mut stock,
                        request,
                        meta,
                        4
                    )
                    .is_ok(),
                    (minimum..=100).contains(&level)
                );
            }
            // Switching off the event between open and confirm cannot spend or draw.
            let closed = Inputs {
                classic_enabled: false,
                ..input
            };
            assert!(attempt(&closed, &row, request, &mut Roll(-1)).is_err());
            let mut locked = row.clone();
            let mut prior = state.clone();
            prior["inventory_locks"] = json!({(source.to_string()):1});
            locked.state_json = prior.to_string();
            assert_eq!(open(&locked, true, true)[0].body, [0, 20, 0]);
            assert!(attempt(&input, &locked, request, &mut Roll(-1)).is_err());
            let mut wrong = row.clone();
            prior = state.clone();
            prior["inventory"][1][1] = json!(if method == 0 { 490711027 } else { 490711026 });
            wrong.state_json = prior.to_string();
            assert!(attempt(&input, &wrong, request, &mut Roll(-1)).is_err());

            for (roll, result, rank) in [(20000, 0, 5), (19999, method + 1, 4 - method)] {
                let plan = attempt(&input, &row, request, &mut Roll(roll)).unwrap();
                assert_eq!(&plan.ack[11..14], &[4, result, rank]);
                assert_eq!(plan.spent_fixed, 0);
                let after = plan.row.state().unwrap();
                assert_eq!(after["gold"], 0);
                assert_eq!(after["equipment_craft"]["9"]["Upgrade"], rank);
                assert_eq!(after["inventory"].as_array().unwrap().len(), 2);
                assert!(crate::tutorial_flags::inventory(&after, now).contains(&(
                    source.into(),
                    id.into(),
                    1
                )));
                assert!(attempt(&input, &plan.row, request, &mut Roll(-1)).is_err());
                let later = Inputs {
                    now: now + 1,
                    now_ms: now * 1000 + 1000,
                    ..input
                };
                let last = attempt(&later, &plan.row, request, &mut Roll(99999)).unwrap();
                assert_eq!(
                    last.row.state().unwrap()["inventory"],
                    json!([[9, 27769, 1]])
                );
                assert!(attempt(&later, &last.row, request, &mut Roll(-1)).is_err());
            }
        }
    }

    #[test]
    fn portable_paths_separate_authority_cooldown_and_worn_destruction() {
        for (method, id) in [(0, 490710876), (1, 490710877)] {
            let mut s = fixture(method, 4);
            s["gold"] = json!(0);
            s["completed_quests"] = json!([]);
            s["inventory"] = json!([[9, 27769, 1], [65, id, 2]]);
            let p = run(&s, request(method, 65), 20000).unwrap();
            let changed = p.row.state().unwrap();
            assert_eq!(changed["inventory"][1][2], 1);
            assert_eq!(p.refresh, (method == 1).then_some(9));
            assert_eq!(changed["equipment_craft"]["9"]["Upgrade"], 5);
            assert!(run(&changed, request(method, 65), -1).is_err());
            assert!(run(&s, request(1 - method, 65), -1).is_err());
        }
        let mut s = fixture(0, 12);
        s["inventory"] = json!([[65, 490021325, 1]]);
        s["equipment"] = json!([[11, 27769]]);
        s["equipment_craft"] = json!({"65547":{"Item":27769,"Upgrade":12}});
        let r = Attempt {
            slot: 12,
            list: 3,
            ..request(0, 65)
        };
        let p = run(&s, r, 0).unwrap();
        assert_eq!(p.worn, Some((12, 11)));
        assert_eq!(p.item, 0);
        let changed = p.row.state().unwrap();
        assert_eq!(changed["equipment"], json!([]));
        assert_eq!(changed["gold"], s["gold"]);
        assert!(changed["equipment_craft"]["65547"].is_null());
        assert!(crate::tutorial_flags::inventory(&changed, 1790000000).contains(&(121, 3243, 13)));
        for slot in 121..=152 {
            s["inventory"]
                .as_array_mut()
                .unwrap()
                .push(json!([slot, 3242, 1]));
        }
        assert!(run(&s, r, -1).is_err());
    }
    #[test]
    fn supply_expiry_and_temporary_bonuses_obey_server_time() {
        let mut s = fixture(1, 4);
        s["inventory"] = json!([[9, 27769, 1], [65, 490710152, 1]]);
        s["cash_item_inventory_month"] = json!("202001");
        assert!(run(&s, request(1, 65), -1).is_err());
        s["cash_item_inventory_month"] = json!(crate::period_inventory::calendar(1790000000).month);
        s["shop_amplification_secret_until"] = json!(1790000000001i64);
        assert_eq!(run(&s, request(1, 65), 19000).unwrap().ack[13], 5);
        s["shop_amplification_secret_until"] = json!(1790000000000i64);
        assert_eq!(run(&s, request(1, 65), 19000).unwrap().ack[13], 3);
        let g = json!({"Guilds":{"People":{"1":{"Guild":2}},"Groups":{"2":{"Id":2,"Extension":{
            "Facilities":{"400001067":{"Contract":15}},
            "Benefits":[
            {"Id":8001,"Craft":false,"Character":0,"Value":2,"Ends":16},
            {"Id":8005,"Craft":false,"Character":0,"Value":4,"Ends":16},
            {"Id":8002,"Craft":false,"Character":1,"Value":2,"Ends":16},
            {"Id":8004,"Craft":false,"Character":3,"Value":3,"Ends":16}]
        }}}}});
        assert_eq!(guild_bonus(&g, 1, 14, true).unwrap(), 6000);
        assert_eq!(guild_bonus(&g, 1, 15, true).unwrap(), 0);
    }
    #[test]
    fn parses_exact_variable_length_and_prevents_shared_tool_and_guard() {
        let mut b = [0u8; 22];
        b[8..10].copy_from_slice(&65u16.to_le_bytes());
        b[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Attempt::parse(&b).is_none());
        b[12] = 2;
        assert_eq!(Attempt::parse(&b).unwrap().source, 65);
        b[10..12].copy_from_slice(&65u16.to_le_bytes());
        assert!(Attempt::parse(&b).is_none());
    }
}
