//! Original source Terranium sale window and account/day authority (F239).
//! C21 purchases/exchange share this original authority; the ordinary sale
//! never applies its generic price to a real Terranium stone.
use crate::{
    room_loading::RoomRuntime,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::FatigueDay;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) const STONE: i64 = 10158700;
const REFINED: u32 = 10158964;
const DAILY_SELL: i32 = 80;
pub(crate) const DAILY_BUY: i32 = 2800;
const SELL: i32 = 6666;
pub(crate) const BUY: u32 = 8332;
const DAY: &str = "earring_trade_day";
const BOUGHT: &str = "earring_trade_count";
const SOLD: &str = "terranium_sale_count";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn day(now: i64) -> String {
    crate::store::fatigue_day(FatigueDay::from_unix_seconds(now).ordinal())
}
#[derive(Clone)]
pub(crate) struct Window {
    character: u16,
    account: String,
    npc: u32,
    day: String,
}
pub(crate) struct Context<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub owner: bool,
    pub runtime: &'a RoomRuntime,
    pub window: Option<&'a Window>,
    pub now: i64,
}
fn at(context: &Context<'_>, npc: u32) -> Result<bool, StoreError> {
    let Some(row) = context
        .selected
        .filter(|_| context.owner && context.runtime.phase == "Town")
    else {
        return Ok(false);
    };
    let r = context.runtime;
    let near = |x: i32, y: i32, extra: i64| {
        (i64::from(r.x) - i64::from(x)).abs() <= 180
            && (i64::from(r.y) - i64::from(y)).abs() <= 100 + extra
    };
    let done = crate::quests::ids(&row.state()?, "completed_quests")?;
    Ok(match npc {
        609 => {
            r.town == 54
                && r.area <= 1
                && row.level >= 90
                && done.contains(&5936)
                && near(863, 82, 30)
        }
        476 => {
            r.town == 31
                && r.area == 3
                && row.level >= 87
                && done.contains(&4840)
                && near(873, 200, 30)
        }
        100000270 => {
            r.town == 60
                && r.area == 1
                && row.level >= 93
                && (done.contains(&6201) || done.contains(&6212))
                && near(1030, 190, 0)
        }
        _ => false,
    })
}
pub(crate) fn has_window(context: &Context<'_>, npc: u32, shop: u32) -> Result<bool, StoreError> {
    let Some(win) = context.window else {
        return Ok(false);
    };
    let Some(row) = context.selected else {
        return Ok(false);
    };
    Ok(shop == u32::MAX
        && at(context, npc)?
        && win.npc == npc
        && win.character == row.id
        && win.account == row.account_id
        && win.day == day(context.now))
}
#[derive(Default, Clone, Copy)]
struct Usage {
    bought: i32,
    sold: i32,
}
fn read(state: &Value, today: &str) -> Result<Usage, StoreError> {
    let current = state
        .get(DAY)
        .filter(|v| !v.is_null())
        .map(|v| v.as_str().ok_or_else(invalid))
        .transpose()?;
    if current != Some(today) {
        return Ok(Usage::default());
    }
    let amount = |key: &str, cap: i32| -> Result<i32, StoreError> {
        Ok(state
            .get(key)
            .filter(|v| !v.is_null())
            .map(|v| {
                v.as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(invalid)
            })
            .transpose()?
            .unwrap_or(0)
            .clamp(0, cap))
    };
    Ok(Usage {
        bought: amount(BOUGHT, DAILY_BUY)?,
        sold: amount(SOLD, DAILY_SELL)?,
    })
}
fn usage(snapshot: &NativeAccountSnapshot, today: &str) -> Result<Usage, StoreError> {
    let mut used = Usage::default();
    for row in snapshot.characters.iter().filter(|r| {
        r.account_id == snapshot.account.id && r.state_json.contains("\"earring_trade_day\"")
    }) {
        let own = read(&row.state()?, today)?;
        used.bought = used.bought.checked_add(own.bought).ok_or_else(invalid)?;
        used.sold = used.sold.checked_add(own.sold).ok_or_else(invalid)?;
    }
    Ok(used)
}
/// Both raw buy modes use exactly the source account/day aggregate. Preserve
/// the selected role's existing same-day sell count in the same transaction.
pub(crate) fn reserve_buy(
    snapshot: &NativeAccountSnapshot,
    state: &mut Value,
    qty: i32,
    now: i64,
) -> Result<bool, StoreError> {
    if qty <= 0 || qty > DAILY_BUY {
        return Ok(false);
    }
    let today = day(now);
    let used = usage(snapshot, &today)?;
    if used.bought + qty > DAILY_BUY || used.sold > DAILY_SELL {
        return Ok(false);
    }
    let own = read(state, &today)?;
    state[DAY] = json!(today);
    state[BOUGHT] = json!(own.bought + qty);
    state[SOLD] = json!(own.sold);
    Ok(true)
}
pub(crate) fn material_slot(state: &Value, slot: i32) -> bool {
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    (121..=152 + stage * 8).contains(&slot)
}
pub(crate) fn locked_for_craft(state: &Value, slot: i32) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|name| {
            state.get(name).filter(|v| !v.is_null()).is_some_and(|v| {
                v.as_object()
                    .is_none_or(|map| map.contains_key(&slot.to_string()))
            })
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
pub(crate) fn query(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    window: &mut Option<Window>,
    opcode: u16,
    body: &[u8],
) -> Result<Option<EntryPacket>, StoreError> {
    *window = None;
    let npc = body.try_into().ok().map(u32::from_le_bytes).unwrap_or(0);
    if !matches!(npc, 609 | 476 | 100000270) {
        return Ok(None);
    }
    let reject = || Some(packet(1, opcode, vec![0, 4, 0]));
    if !at(context, npc).unwrap_or(false) {
        return Ok(reject());
    }
    let row = context.selected.ok_or_else(invalid)?;
    let today = day(context.now);
    let body = if opcode == 707 {
        let Ok(snapshot) = store.account_snapshot(&row.account_id) else {
            return Ok(reject());
        };
        let Ok(used) = usage(&snapshot, &today) else {
            return Ok(reject());
        };
        let mut b = vec![1];
        for count in [0, 0, used.bought, used.sold] {
            b.extend(u32::from(count > 0).to_le_bytes());
            if count > 0 {
                b.extend((STONE as u32).to_le_bytes());
                b.extend((count as u32).to_le_bytes());
            }
        }
        b
    } else {
        let mut b = vec![1];
        b.extend(npc.to_le_bytes());
        b.extend([0; 124]);
        b.extend(1u32.to_le_bytes());
        for v in [STONE as u32, BUY, SELL as u32] {
            b.extend(v.to_le_bytes());
            b.extend([0; 16]);
        }
        b
    };
    *window = Some(Window {
        character: row.id,
        account: row.account_id.clone(),
        npc,
        day: today,
    });
    Ok(Some(packet(1, opcode, body)))
}
pub(crate) fn purchase_request(body: &[u8]) -> bool {
    body.get(..4).is_some_and(|raw| {
        matches!(
            u32::from_le_bytes(raw.try_into().unwrap()),
            10158700 | REFINED
        )
    })
}
pub(crate) fn purchase_denied(owner: bool) -> Result<Vec<EntryPacket>, StoreError> {
    let mut result = vec![packet(1, 21, vec![0, 4, 0])];
    if owner {
        let text =
            "时空石交易未扣款。请在对应交易窗口检查余额、材料、道具锁、材料栏和账号当日限购。";
        for short in [false, true] {
            result.push(packet(
                0,
                488,
                crate::town_entry::activity_body(text, short)?,
            ));
        }
    }
    Ok(result)
}
/// The ordinary sale has already parsed the whole request and resolved a fresh
/// owned row. Hold one native world CAS over the total shared daily quota,
/// role-specific counters, bag and Gold. No client-provided balance is trusted.
pub(crate) fn execute(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    physical: &CharacterRecord,
    fresh: &CharacterRecord,
    context: &Context<'_>,
    body: &[u8],
    lines: &[crate::sale::Line],
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    let npc = u32::from_le_bytes(body[..4].try_into().unwrap());
    let shop = u32::from_le_bytes(body[4..8].try_into().unwrap());
    if !has_window(context, npc, shop).unwrap_or(false) {
        return Ok(None);
    }
    let mut state = fresh.state()?;
    let today = day(context.now);
    let Ok(used) = usage(snapshot, &today) else {
        return Ok(None);
    };
    let Ok(own) = read(&state, &today) else {
        return Ok(None);
    };
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    let mut bag = crate::period_inventory::effective_inventory(&state, context.now);
    let gold = state["gold"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0);
    let mut qty = 0i32;
    for line in lines {
        let slot = i32::from(line.slot);
        let Ok(n) = i32::try_from(line.count) else {
            return Ok(None);
        };
        if n <= 0
            || n > DAILY_SELL - qty
            || !(121..=152 + stage * 8).contains(&slot)
            || bag.iter().filter(|i| i.0 == slot).count() != 1
            || ["equipment_lock", "inventory_locks", "sort_lock"]
                .iter()
                .any(|name| {
                    state.get(name).filter(|v| !v.is_null()).is_some_and(|v| {
                        v.as_object()
                            .is_none_or(|m| m.contains_key(&slot.to_string()))
                    })
                })
        {
            return Ok(None);
        }
        let Some(index) = bag
            .iter()
            .position(|i| i.0 == slot && i.1 == STONE && i.2 >= i64::from(n))
        else {
            return Ok(None);
        };
        qty += n;
        if bag[index].2 > i64::from(n) {
            bag[index].2 -= i64::from(n);
        } else {
            bag.remove(index);
            for field in [
                "unsealed",
                "durability",
                "equipment_craft",
                "change_ability",
            ] {
                if let Some(raw) = state.get_mut(field).filter(|v| !v.is_null()) {
                    let Some(map) = raw.as_object_mut() else {
                        return Ok(None);
                    };
                    if map.get(&slot.to_string()).is_some_and(|v| !v.is_null()) {
                        map.shift_remove(&slot.to_string());
                    }
                }
            }
        }
    }
    if qty <= 0
        || used.sold + qty > DAILY_SELL
        || used.bought > DAILY_BUY
        || bag.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != bag.len()
    {
        return Ok(None);
    }
    let Some(after_gold) = gold.checked_add(qty * SELL) else {
        return Ok(None);
    };
    state[DAY] = json!(today);
    state[BOUGHT] = json!(own.bought);
    state[SOLD] = json!(own.sold + qty);
    state["gold"] = json!(after_gold);
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, context.now)?;
    let mut expected = bag.clone();
    expected.sort_by_key(|i| i.0);
    let mut actual = crate::period_inventory::effective_inventory(&next, context.now);
    actual.sort_by_key(|i| i.0);
    if actual != expected {
        return Ok(None);
    }
    crate::sale::preserve_order(&state, &mut next);
    let mut row = fresh.clone();
    row.state_json = next.to_string();
    let Ok(row) = crate::selection_switch::source_selected_physical(snapshot, &row).and_then(|r| {
        crate::selection_switch::commit_projection(snapshot, physical, &r, context.now)
    }) else {
        return Ok(None);
    };
    match store.save_native_character_no_cera_delta_stage(snapshot, &row) {
        Ok(saved) => Ok(Some(saved)),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}
