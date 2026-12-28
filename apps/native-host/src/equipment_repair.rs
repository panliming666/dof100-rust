//! Equipment repair for the admitted ordinary host, with authoritative
//! role inventory, source repair costs and one physical save for each action.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use serde_json::{Value, json};

const SELECT_GEAR: &str = "请选择背包内或已穿戴的装备。";
const WRONG_PHASE: &str = "当前无法普通修理。请在城镇或通关结算后修理，战斗中可用紧急修理。";
const BAG_EMPTY: &str = "背包中没有这件装备，请重新选择。";
const BAG_AMBIGUOUS: &str = "背包装备位置或数量有变化，请重新选择。";
const WORN_EMPTY: &str = "该部位没有穿戴装备，请重新选择。";
const WORN_AMBIGUOUS: &str = "穿戴装备位置有变化，请重新选择。";
const NO_TARGET: &str = "没有可修理的装备。";
const NOT_REPAIRABLE: &str = "该物品无法修理，请选择有耐久度的装备。";
const SAVE_FAILED: &str = "本次修理未完成，请重新确认装备和金币。";
const VOUCHER_SHAPE: &str = "使用修理券时，请单独选择一件需要修理的装备。";
const VOUCHER_DENY: &str = "修理券未消耗。请检查装备耐久度、锁定状态和修理券的使用地点。";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Copy)]
struct Request {
    list: u8,
    slot: u16,
    tool: u16,
    automatic: u16,
    quick: u8,
}
impl Request {
    fn read(body: &[u8]) -> Option<Self> {
        if !matches!(body.len(), 7 | 8) {
            return None;
        }
        let value = Self {
            list: body[0],
            slot: u16::from_le_bytes(body[1..3].try_into().ok()?),
            tool: u16::from_le_bytes(body[3..5].try_into().ok()?),
            automatic: u16::from_le_bytes(body[5..7].try_into().ok()?),
            quick: *body.get(7).unwrap_or(&0),
        };
        ((body.len() == 7) == (value.automatic == 1)).then_some(value)
    }
    fn all(&self) -> bool {
        self.slot == u16::MAX
    }
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) dungeon: u32,
    pub(crate) map: u32,
    pub(crate) alive: bool,
    pub(crate) settled: bool,
    pub(crate) battle_pass_open: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
impl Context<'_> {
    fn living_dungeon(&self) -> bool {
        self.phase == "Dungeon" && self.dungeon != 0 && self.map != 0 && self.alive
    }
}
#[derive(Clone, Copy)]
struct Target {
    actor: u16,
    internal: Option<u8>,
    item: u32,
}
impl Target {
    fn key(&self) -> i32 {
        self.internal
            .map_or(i32::from(self.actor), |slot| 65536 + i32::from(slot))
    }
}
fn gold(state: &Value) -> u32 {
    state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0) as u32
}
fn select(
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Result<Vec<Target>, &'static str>, StoreError> {
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let gear = crate::roster::equipment_for_client(&state, now)?;
    let one_bag = |slot: u16| -> Result<Target, &'static str> {
        let selected = bag
            .iter()
            .filter(|entry| entry.0 == i32::from(slot))
            .collect::<Vec<_>>();
        if selected.is_empty() {
            return Err(BAG_EMPTY);
        }
        if selected.len() != 1 || selected[0].2 != 1 {
            return Err(BAG_AMBIGUOUS);
        }
        let item = u32::try_from(selected[0].1).map_err(|_| NOT_REPAIRABLE)?;
        Ok(Target {
            actor: slot,
            internal: None,
            item,
        })
    };
    let one_worn = |actor: u16| -> Result<Target, &'static str> {
        let actor = u8::try_from(actor).map_err(|_| WORN_EMPTY)?;
        let selected = gear
            .iter()
            .filter(|entry| entry.0 == actor)
            .collect::<Vec<_>>();
        if selected.is_empty() {
            return Err(WORN_EMPTY);
        }
        if selected.len() != 1 {
            return Err(WORN_AMBIGUOUS);
        }
        Ok(Target {
            actor: u16::from(actor),
            internal: Some(crate::worn_inventory::internal_slot(actor)),
            item: selected[0].1,
        })
    };
    if !request.all() {
        return Ok(if request.list == 0 {
            one_bag(request.slot).map(|v| vec![v])
        } else {
            one_worn(request.slot).map(|v| vec![v])
        });
    }
    let mut out = Vec::new();
    for &(actor, item) in &gear {
        if crate::repair_catalog::max_durability(item)? > 0 {
            match one_worn(u16::from(actor)) {
                Ok(value) => out.push(value),
                Err(reason) => return Ok(Err(reason)),
            }
        }
    }
    for &(slot, item, _) in &bag {
        if !(3..=8).contains(&slot) {
            continue;
        }
        let Ok(item) = u32::try_from(item) else {
            continue;
        };
        if crate::repair_catalog::max_durability(item)? > 0 {
            match one_bag(slot as u16) {
                Ok(value) => out.push(value),
                Err(reason) => return Ok(Err(reason)),
            }
        }
    }
    if out.is_empty() {
        return Ok(Err(NO_TARGET));
    }
    Ok(Ok(out))
}
fn locked(state: &Value, key: i32) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|name| {
            state.get(name).filter(|v| !v.is_null()).is_some_and(|v| {
                v.as_object()
                    .is_none_or(|map| map.contains_key(&key.to_string()))
            })
        })
}
fn expanded(state: &Value) -> i32 {
    state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3)
        * 8
}
type VoucherUpdate = (u16, u32, i64);
type CouponPlan = (CharacterRecord, Target, VoucherUpdate);
fn coupon(
    row: &CharacterRecord,
    request: Request,
    context: &Context<'_>,
) -> Result<Option<CouponPlan>, StoreError> {
    if !(context.phase == "Town" || context.living_dungeon())
        || !matches!(request.list, 0 | 3)
        || request.all()
        || request.list == 0 && request.slot == request.tool
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let mut bag = crate::tutorial_flags::inventory(&state, context.now);
    let tool = i32::from(request.tool);
    if bag.iter().filter(|entry| entry.0 == tool).count() != 1
        || locked(&state, tool)
        || !((3..=8).contains(&tool) || (65..=96 + expanded(&state)).contains(&tool))
    {
        return Ok(None);
    }
    let Some(at) = bag.iter().position(|entry| {
        entry.0 == tool && entry.2 >= 1 && matches!(entry.1, 10162253 | 10093456)
    }) else {
        return Ok(None);
    };
    let voucher = bag[at];
    if voucher.1 == 10093456 && !(context.phase == "Dungeon" && context.dungeon == 4000) {
        return Ok(None);
    }
    let Ok(targets) = select(row, request, context.now)? else {
        return Ok(None);
    };
    let target = targets[0];
    let Some((first, last)) = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?
        .known_equipment_range(i64::from(target.item))
    else {
        return Ok(None);
    };
    let last = if matches!(first, 9 | 65 | 121 | 177 | 233) {
        last.min(first + 31 + expanded(&state))
    } else {
        last
    };
    let bag_allowed = (first..=last).contains(&target.key())
        || matches!(first, 9 | 65) && (3..=8).contains(&target.key());
    if (request.list == 3
        && target
            .internal
            .is_none_or(|slot| !(11..=23).contains(&slot) && slot != 25))
        || request.list == 0 && !bag_allowed
        || locked(&state, target.key())
    {
        return Ok(None);
    }
    let maximum = crate::repair_catalog::max_durability(target.item)?;
    if maximum == 0
        || crate::personal_cargo::durability_at(&state, target.key())
            .is_none_or(|now| now >= i32::from(maximum))
    {
        return Ok(None);
    }
    if voucher.2 == 1 {
        bag.remove(at);
    } else {
        bag[at].2 -= 1;
    }
    let durability = state["durability"].as_object_mut().ok_or_else(invalid)?;
    durability.insert(target.key().to_string(), json!(maximum));
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, context.now, |_| None)?
    else {
        return Ok(None);
    };
    let remaining = voucher.2 - 1;
    Ok(Some((
        next,
        target,
        (
            request.tool,
            if remaining == 0 {
                u32::MAX
            } else {
                voucher.1 as u32
            },
            remaining,
        ),
    )))
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    request: Option<Request>,
    reason: Option<String>,
    silent: bool,
    success: bool,
    gold: u32,
    updated: Vec<Target>,
    voucher: Option<VoucherUpdate>,
}
impl Outcome {
    fn deny(reason: Option<&str>) -> Self {
        Self {
            prepared: None,
            request: None,
            reason: reason.map(str::to_owned),
            silent: false,
            success: false,
            gold: 0,
            updated: Vec::new(),
            voucher: None,
        }
    }
    fn silent() -> Self {
        Self {
            silent: true,
            ..Self::deny(None)
        }
    }
    fn success(
        request: Request,
        gold: u32,
        prepared: Option<PreparedSessionCommand>,
        updated: Vec<Target>,
        voucher: Option<VoucherUpdate>,
    ) -> Self {
        Self {
            prepared,
            request: Some(request),
            reason: None,
            silent: false,
            success: true,
            gold,
            updated,
            voucher,
        }
    }
}
fn persist(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    current: &CharacterRecord,
    next: &CharacterRecord,
    now: i64,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    let next =
        crate::selection_switch::source_selected_physical(snapshot, next).and_then(|physical| {
            crate::selection_switch::commit_projection(snapshot, current, &physical, now)
        })?;
    match store.save_native_character_no_cera_delta_stage(snapshot, &next) {
        Ok(value) => Ok(Some(value)),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| context.current) else {
        return Ok(Outcome::silent());
    };
    let Some(request) = Request::read(body) else {
        return Ok(Outcome::deny(None));
    };
    let uses_tool = request.tool != u16::MAX;
    if uses_tool && (request.all() || request.automatic != 0 || request.quick != 0) {
        return Ok(Outcome::deny(Some(VOUCHER_SHAPE)));
    }
    if !uses_tool
        && (request.automatic > 1
            || request.quick > 1
            || (request.automatic == 1
                && (request.list != 0 || !request.all() || request.quick != 0)))
    {
        return Ok(Outcome::deny(None));
    }
    if !uses_tool
        && (!matches!(request.list, 0 | 3)
            || (request.all() && request.list != 0)
            || (!request.all() && request.list == 0 && request.slot < 3))
    {
        return Ok(Outcome::deny(Some(SELECT_GEAR)));
    }
    // Active Devil-services accounts are not admitted by the current host.
    if !uses_tool && request.automatic == 1 {
        return Ok(Outcome::deny(None));
    }
    if !uses_tool
        && !(context.phase == "Town"
            || (context.living_dungeon() && (request.quick == 1 || context.settled)))
    {
        return Ok(Outcome::deny(Some(WRONG_PHASE)));
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(current) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(Outcome::deny(None));
    };
    let row = crate::selection_switch::source_selected_runtime(&snapshot, current)?;
    if uses_tool {
        // Coupon source uses Selected, unlike ordinary repair's fresh role.
        let claim = if selected.state_json == current.state_json {
            &row
        } else {
            selected
        };
        if crate::selection_switch::source_selected_physical(&snapshot, claim)
            .ok()
            .as_ref()
            != Some(current)
            || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
                != context.fixed_revision
        {
            return Ok(Outcome::deny(Some(VOUCHER_DENY)));
        }
        let Some((next, target, left)) = coupon(&row, request, &context)? else {
            return Ok(Outcome::deny(Some(VOUCHER_DENY)));
        };
        let Some(saved) = persist(store, &snapshot, current, &next, context.now)? else {
            return Ok(Outcome::deny(Some(VOUCHER_DENY)));
        };
        return Ok(Outcome::success(
            request,
            gold(&saved.character.state()?),
            Some(saved),
            vec![target],
            Some(left),
        ));
    }
    let targets = match select(&row, request, context.now)? {
        Ok(value) => value,
        Err(reason) => return Ok(Outcome::deny(Some(reason))),
    };
    let mut state = row.state()?;
    let craft = crate::craft::NativeCraftView::read(&state)?;
    let available = gold(&state);
    let mut plans = Vec::new();
    let mut total = 0u64;
    for target in targets {
        let maximum = crate::repair_catalog::max_durability(target.item)?;
        if maximum == 0 {
            return Ok(Outcome::deny(Some(NOT_REPAIRABLE)));
        }
        let current = crate::personal_cargo::durability_at(&state, target.key())
            .unwrap_or(i32::from(maximum))
            .clamp(0, i32::from(maximum)) as u16;
        if current >= maximum {
            continue;
        }
        let upgrade = craft
            .states
            .get(&target.key())
            .filter(|details| details.item == i64::from(target.item))
            .map_or(0, |details| details.upgrade.clamp(0, 255) as u8);
        let cost =
            crate::repair_catalog::repair_price(target.item, current, upgrade, request.quick == 1)?
                .ok_or_else(invalid)?;
        total = total.checked_add(cost).ok_or_else(invalid)?;
        plans.push((target, maximum));
    }
    if plans.is_empty() {
        return Ok(Outcome::success(request, available, None, Vec::new(), None));
    }
    if total > u64::from(available) {
        return Ok(Outcome {
            reason: Some(format!(
                "金币不足。修理需要 {total} 金币，当前持有 {available} 金币。"
            )),
            ..Outcome::deny(None)
        });
    }
    // Do not skip an enabled activity's unimplemented repair fact.
    if context.battle_pass_open {
        return Ok(Outcome::deny(Some(SAVE_FAILED)));
    }
    if state.get("durability").is_none_or(Value::is_null) {
        state["durability"] = json!({});
    }
    let Some(durability) = state["durability"].as_object_mut() else {
        return Ok(Outcome::deny(Some(SAVE_FAILED)));
    };
    for (target, maximum) in &plans {
        durability.insert(target.key().to_string(), json!(maximum));
    }
    let after = available - total as u32;
    if total > 0 {
        state["gold"] = json!(after);
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    let Some(saved) = persist(store, &snapshot, current, &next, context.now)? else {
        return Ok(Outcome::deny(Some(SAVE_FAILED)));
    };
    Ok(Outcome::success(
        request,
        after,
        Some(saved),
        plans.into_iter().map(|(target, _)| target).collect(),
        None,
    ))
}
pub(crate) fn publish(
    outcome: Outcome,
    mut send: impl FnMut(u8, u16, &[u8]) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    if outcome.silent {
        return Ok(());
    }
    if !outcome.success {
        send(1, 23, &[0, 17, 0])?;
        if let Some(reason) = outcome.reason {
            for short in [false, true] {
                send(0, 488, &crate::town_entry::activity_body(&reason, short)?)?;
            }
        }
        return Ok(());
    }
    let request = outcome.request.ok_or_else(invalid)?;
    let mut ack = vec![1];
    ack.extend(outcome.gold.to_le_bytes());
    ack.push(request.list);
    ack.extend(request.slot.to_le_bytes());
    ack.extend([0, 0]);
    send(1, 23, &ack)?;
    let Some(saved) = outcome.prepared else {
        return Ok(());
    };
    let state = saved.character.state()?;
    for target in outcome.updated {
        let body = if let Some(internal) = target.internal {
            crate::worn_inventory::worn_update(&state, target.actor as u8, internal, target.item)?
        } else {
            crate::ordinary3_pickup::item_update(
                &state,
                i32::from(target.actor),
                i64::from(target.item),
                1,
                crate::repair_catalog::max_durability(target.item)?,
            )?
        };
        send(0, 14, &body)?;
    }
    if let Some((slot, item, count)) = outcome.voucher {
        send(
            0,
            14,
            &crate::ordinary3_pickup::item_update(
                &state,
                i32::from(slot),
                i64::from(item),
                count,
                0,
            )?,
        )?;
    } else {
        let mut wallet = vec![0, 1, 0];
        wallet.extend(
            dof100_wire::InventoryRow153 {
                slot: 0,
                template: 0,
                quantity: outcome.gold,
                attributes: [0; 143],
            }
            .encode(),
        );
        send(0, 14, &wallet)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_requires_original_manual_or_automatic_length() {
        assert!(Request::read(&[0; 6]).is_none());
        assert!(Request::read(&[0; 7]).is_none());
        assert!(Request::read(&[0, 3, 0, 255, 255, 0, 0, 0]).is_some());
        assert!(Request::read(&[0, 255, 255, 255, 255, 1, 0]).is_some());
        assert!(Request::read(&[0, 255, 255, 255, 255, 1, 0, 0]).is_none());
    }

    #[test]
    fn complete_source_price_catalog_and_fallback() {
        assert_eq!(
            crate::repair_catalog::max_durability(101011020).unwrap(),
            45
        );
        assert_eq!(
            crate::repair_catalog::repair_price(101011020, 45, 255, true).unwrap(),
            Some(0)
        );
        assert_eq!(
            crate::repair_catalog::repair_price(8474, 0, 0, false).unwrap(),
            None
        );
        assert_eq!(
            crate::repair_catalog::repair_price(101011020, 1, 255, true).unwrap(),
            crate::repair_catalog::repair_price(101011020, 1, 107, true).unwrap()
        );
    }
}
