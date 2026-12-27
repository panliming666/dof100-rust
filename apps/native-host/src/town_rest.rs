//! Original online town rest. Only the remaining integer seconds are durable;
//! elapsed monotonic time and the last stamina display belong to this session.
use crate::{
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

// Original GameServer.NativeStamina.cs [stamina recovery cost], Lv1..99.
const PRICES: [i32; 99] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5000, 5210, 5420, 5630, 5840, 6050,
    6260, 6470, 6680, 6890, 7100, 7310, 7680, 8065, 8465, 8880, 9310, 9760, 10230, 10720, 11230,
    11760, 12310, 12880, 13470, 14080, 14710, 15370, 16060, 16780, 17530, 18310, 19120, 19960,
    20830, 21730, 22670, 23650, 24670, 25730, 26830, 27970, 29150, 30370, 31630, 32930, 34270,
    35650, 37070, 38530, 40030, 41480, 42880, 44230, 45530, 46780, 47980, 49130, 50230, 51280,
    52280, 53230, 54130, 54980, 55780, 56530, 57230, 57880, 58480, 59030, 59530, 59980, 60380,
    60730, 61030, 61280, 61480, 61630, 61730, 61780,
];
pub fn prices() -> &'static [i32; 99] {
    &PRICES
}
pub fn recovery_price(level: u8, value: u8) -> Option<i32> {
    (6..=100)
        .contains(&level)
        .then(|| PRICES[usize::from(level).min(PRICES.len()) - 1] * (100 - i32::from(value)) / 90)
        .filter(|_| value < 100)
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct TownRestCache {
    pub character: u16,
    pub left_ms: i64,
    pub tick: i64,
    pub running: bool,
    pub display: i32,
}
#[derive(Clone, Copy)]
pub struct TownRestClock {
    /// Trusted tick used by RestFor/Current, unrelated to wall-clock expiry.
    pub current_tick: i64,
    /// The later trusted tick used by a successful Reset after a store call.
    pub reset_tick: i64,
}
#[derive(Clone, Copy)]
pub struct TownRestContext<'a> {
    pub phase: &'a str,
    pub current_owner: bool,
    pub clock: TownRestClock,
    pub now: i64,
    /// Outcome of an actual CommitCharacterState attempt, not a read-only save.
    pub store_ok: bool,
}
pub struct TownRestPlan {
    pub character: Option<CharacterRecord>,
    pub cache: Option<TownRestCache>,
    pub packets: Vec<EntryPacket>,
    /// Original CommitCharacterState input, even when its store call fails.
    pub candidate: Option<CharacterRecord>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn text(packets: &mut Vec<EntryPacket>, message: &str, kind: u8) -> Result<(), StoreError> {
    let bytes = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(message)
        .map_err(|_| invalid())?;
    if bytes.len() > 1000 {
        return Err(invalid());
    }
    let mut body = vec![kind];
    body.extend((bytes.len() as u32).to_le_bytes());
    body.extend(bytes);
    packets.push(packet(0, 488, body));
    Ok(())
}
fn declined(plan: &mut TownRestPlan, error: u8, free: bool) -> Result<(), StoreError> {
    plan.packets.push(packet(1, 9, vec![0, error, 0]));
    let message = if free {
        "免费恢复不可用，请确认契约和今日剩余次数。未扣金币。"
    } else if error == 22 {
        "金币不足，未扣金币。"
    } else {
        "本次恢复未保存，请稍后重试。未扣金币。"
    };
    text(&mut plan.packets, message, 2)?;
    text(&mut plan.packets, message, 3)
}
fn gold(state: &Value) -> i32 {
    state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0)
}

/// C9 core only. Dispatch calls update afterwards, including after rejected
/// requests. Active DevilServices retain their separate admission boundary.
pub fn plan9(
    snapshot: &NativeAccountSnapshot,
    row: Option<&CharacterRecord>,
    cache: Option<&TownRestCache>,
    body: &[u8],
    context: &TownRestContext<'_>,
) -> Result<TownRestPlan, StoreError> {
    let mut plan = TownRestPlan {
        character: row.cloned(),
        cache: cache.cloned(),
        packets: Vec::new(),
        candidate: None,
    };
    if row.is_some() && !context.current_owner {
        plan.packets.push(packet(1, 9, vec![0, 20, 0]));
        return Ok(plan);
    }
    let Some(row) = row.filter(|_| {
        context.current_owner
            && context.phase == "Town"
            && body.len() == 2
            && u16::from_le_bytes([body[0], body[1]]) <= 1
    }) else {
        plan.packets.push(packet(1, 9, vec![0, 18, 0]));
        return Ok(plan);
    };
    let rest = restore(row, context.phase, cache, context.clock.current_tick)?;
    let left = rest.current(context.clock.current_tick);
    plan.cache = Some(rest);
    if left <= 0 || rest_seconds(row)? == 0 {
        plan.packets.push(packet(1, 9, vec![0, 19, 0]));
        plan.packets.push(packet(0, 4, vec![100]));
        return Ok(plan);
    }
    let free = body[0] == 1;
    if free {
        if snapshot
            .globals
            .get("DevilServices")
            .and_then(|owners| owners.get(&row.account_id))
            .is_some_and(|service| !service.is_null())
        {
            return Err(invalid());
        }
        declined(&mut plan, 126, true)?;
        return Ok(plan);
    }
    let Some(price) = recovery_price(row.level, stamina(left)) else {
        declined(&mut plan, 18, false)?;
        return Ok(plan);
    };
    let mut state = row.state()?;
    let balance = gold(&state);
    if price > balance {
        declined(&mut plan, 22, false)?;
        return Ok(plan);
    }
    state
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("town_rest_seconds");
    if price != 0 {
        state["gold"] = json!(balance - price);
    }
    let candidate = committed(snapshot, row, state, context.now)?;
    plan.candidate = Some(candidate.clone());
    if !context.store_ok {
        declined(&mut plan, 18, false)?;
        return Ok(plan);
    }
    let after = gold(&candidate.state()?);
    plan.character = Some(candidate.clone());
    plan.cache = Some(reset(&candidate, 0, false, context.clock.reset_tick));
    let mut ack = vec![1];
    ack.extend((after as u32).to_le_bytes());
    plan.packets.push(packet(1, 9, ack));
    plan.packets.push(packet(0, 4, vec![100]));
    text(
        &mut plan.packets,
        &format!("虚弱已解除，花费 {} 金币。", balance - after),
        2,
    )?;
    Ok(plan)
}

pub fn rest_seconds(row: &CharacterRecord) -> Result<i32, StoreError> {
    if !row.state_json.contains("\"town_rest_seconds\"") {
        return Ok(0);
    }
    let state = row.state()?;
    state.as_object().ok_or_else(invalid)?;
    Ok(state
        .get("town_rest_seconds")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 600))
}
pub fn stamina(seconds: i32) -> u8 {
    (100 - (seconds.clamp(0, 600) + 11) / 12) as u8
}
impl TownRestCache {
    pub fn current(&self, tick: i64) -> i32 {
        // C# integer arithmetic is unchecked here, including the final cast.
        let elapsed = if self.running {
            tick.wrapping_sub(self.tick)
        } else {
            0
        };
        (self.left_ms.wrapping_sub(elapsed).max(0).wrapping_add(999) / 1000) as i32
    }
    pub fn reset(&mut self, seconds: i32, running: bool, tick: i64) {
        self.tick = tick;
        self.left_ms = i64::from(seconds) * 1000;
        self.running = seconds > 0 && running;
        self.display = if seconds > 0 { -1 } else { 100 };
    }
}
pub fn reset(row: &CharacterRecord, seconds: i32, running: bool, tick: i64) -> TownRestCache {
    let mut rest = TownRestCache {
        character: row.id,
        ..Default::default()
    };
    rest.reset(seconds, running, tick);
    rest
}
pub fn restore(
    row: &CharacterRecord,
    phase: &str,
    cache: Option<&TownRestCache>,
    tick: i64,
) -> Result<TownRestCache, StoreError> {
    let mut rest = cache.cloned().unwrap_or_default();
    if rest.character != row.id
        || (rest.left_ms > 0) != row.state_json.contains("\"town_rest_seconds\"")
    {
        rest.character = row.id;
        rest.reset(rest_seconds(row)?, phase == "Town", tick);
    }
    Ok(rest)
}
pub fn on_profile(
    row: Option<&CharacterRecord>,
    phase: &str,
    cache: Option<&TownRestCache>,
    tick: i64,
    nonempty: bool,
) -> Result<Option<TownRestCache>, StoreError> {
    let Some(row) = row.filter(|_| nonempty) else {
        return Ok(cache.cloned());
    };
    let mut rest = restore(row, phase, cache, tick)?;
    if rest.left_ms > 0 {
        rest.display = -1;
    }
    Ok(Some(rest))
}
fn committed(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    state: Value,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    if snapshot.account.id != row.account_id {
        return Err(invalid());
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    let projected = crate::inventory::runtime_row(snapshot, &next, now)?;
    let counts = &snapshot.globals["AccountFixedMaterials"][row.account_id.as_str()]["Counts"];
    let before = if counts
        .as_array()
        .is_some_and(|counts| counts.iter().any(|n| n.as_i64().is_some_and(|n| n > 0)))
    {
        crate::inventory::runtime_row(snapshot, row, now)?
    } else {
        row.clone()
    };
    let pruned =
        crate::skill_switch_projection::prune_missing_on_commit(&before, &projected.state()?, now)?;
    let mut state = state;
    if let Some(value) = pruned.get("skill_switch_cn") {
        state["skill_switch_cn"] = value.clone();
    } else {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    }
    next.state_json = state.to_string();
    Ok(next)
}
fn save(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    seconds: i32,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if rest_seconds(row)? == seconds {
        return Ok(None);
    }
    let mut state = row.state()?;
    if seconds > 0 {
        state["town_rest_seconds"] = json!(seconds.min(600));
    } else {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("town_rest_seconds");
    }
    Ok(Some(committed(snapshot, row, state, now)?))
}
pub fn update(
    snapshot: &NativeAccountSnapshot,
    row: Option<&CharacterRecord>,
    cache: Option<&TownRestCache>,
    context: &TownRestContext<'_>,
) -> Result<TownRestPlan, StoreError> {
    let TownRestContext {
        phase,
        current_owner,
        clock,
        now,
        store_ok,
    } = *context;
    let mut plan = TownRestPlan {
        character: row.cloned(),
        cache: cache.cloned(),
        packets: Vec::new(),
        candidate: None,
    };
    let Some(row) = row.filter(|_| current_owner) else {
        return Ok(plan);
    };
    let mut rest = restore(row, phase, cache, clock.current_tick)?;
    plan.cache = Some(rest.clone());
    if rest.left_ms <= 0 {
        return Ok(plan);
    }
    let seconds = rest.current(clock.current_tick);
    let town = phase == "Town";
    if rest.running != town || seconds == 0 {
        let candidate = save(snapshot, row, seconds, now)?;
        plan.candidate = candidate.clone();
        if let Some(candidate) = candidate {
            if !store_ok {
                return Ok(plan);
            }
            plan.character = Some(candidate);
        }
        if seconds > 0 {
            rest.reset(seconds, town, clock.reset_tick);
        }
    }
    let value = stamina(seconds);
    if town && rest.display != i32::from(value) {
        plan.packets.push(packet(0, 4, vec![value]));
        rest.display = i32::from(value);
    }
    if seconds == 0 {
        rest.reset(0, false, clock.reset_tick);
    }
    plan.cache = Some(rest);
    Ok(plan)
}
/// Removal precedes the source store attempt. A failed leave-save loses the
/// in-memory timer but keeps the prior durable duration and does not block C7.
pub fn leave(
    snapshot: &NativeAccountSnapshot,
    row: Option<&CharacterRecord>,
    owner: &str,
    character: u16,
    cache: Option<&TownRestCache>,
    context: &TownRestContext<'_>,
) -> Result<TownRestPlan, StoreError> {
    let TownRestContext {
        clock,
        now,
        store_ok,
        ..
    } = *context;
    let mut plan = TownRestPlan {
        character: row.cloned(),
        cache: cache.cloned(),
        packets: Vec::new(),
        candidate: None,
    };
    let Some(rest) = cache.filter(|rest| rest.character == character) else {
        return Ok(plan);
    };
    plan.cache = None;
    if rest.left_ms <= 0 {
        return Ok(plan);
    }
    let Some(row) = row.filter(|row| row.id == character && row.account_id == owner) else {
        return Ok(plan);
    };
    if rest_seconds(row)? == 0 {
        return Ok(plan);
    }
    let candidate = save(snapshot, row, rest.current(clock.current_tick), now)?;
    plan.candidate = candidate.clone();
    if store_ok && let Some(candidate) = candidate {
        plan.character = Some(candidate);
    }
    Ok(plan)
}
