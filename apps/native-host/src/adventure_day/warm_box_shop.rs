//! One fixed sealed shop item, never opened or awarded by this handler.
use super::*;
use crate::adventure_session::{AdventureCommandContext, after_tutorial_command};
use std::collections::BTreeSet;

const ITEM: i64 = 10_316_425;
const PRICE: i32 = 60;
const LIMIT: i32 = 10;

pub fn ordinary_box_request(body: &[u8]) -> bool {
    body.len() == 9 && body[0] == 3 && body[1..5] == (ITEM as i32).to_le_bytes()
}

pub use super::warm_gem_shop::WarmGemShopScope as WarmBoxShopScope;

pub struct PreparedWarmBoxShop {
    pub saved: Option<(NativeAccountSnapshot, CharacterRecord, AdventureSession)>,
    pub packets: Vec<EntryPacket>,
}

fn declined(reason: &str) -> Result<PreparedWarmBoxShop, StoreError> {
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 1406,
        body: vec![0, 1, 0],
        compressed: false,
    }];
    crate::mailbox_commands::activity(
        &mut packets,
        &format!("冒险团商店未购买成功。{reason}"),
        true,
    )?;
    Ok(PreparedWarmBoxShop {
        saved: None,
        packets,
    })
}

enum Purchase {
    Ready(Value),
    Denied(String),
    Unsupported,
}

fn purchase(data: &Value, level: u8, quantity: i32) -> Result<Purchase, StoreError> {
    if !(1..=LIMIT).contains(&quantity) {
        return Ok(Purchase::Denied(format!(
            "购买数量无效，这件商品每月限购 {LIMIT} 件。"
        )));
    }
    let number = |v: &Value| {
        v.as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(StoreError::InvalidRecord)
    };
    let balance = number(&data["Coins"])?;
    let key = ITEM.to_string();
    let bought = data["Purchases"].get(&key).map_or(Ok(0), number)?;
    if !(0..=10_000).contains(&balance)
        || !(0..=LIMIT).contains(&bought)
        || !(data["Purchases"].is_null() || data["Purchases"].is_object())
    {
        return Err(StoreError::InvalidRecord);
    }
    if level < 1 {
        return Ok(Purchase::Denied("需要冒险团达到 1 级。".into()));
    }
    if bought > LIMIT - quantity {
        return Ok(Purchase::Denied(format!(
            "本月这件商品还可购买 {} 件。",
            LIMIT - bought
        )));
    }
    let cost = PRICE * quantity;
    if cost > balance {
        return Ok(Purchase::Denied(format!(
            "冒险硬币不足，需要 {cost}，当前有 {balance}。"
        )));
    }
    // Only one sealed item per confirmed ordinary transaction is open.
    if quantity != 1 {
        return Ok(Purchase::Unsupported);
    }
    let mut next = data.clone();
    if next["Purchases"].is_null() {
        next["Purchases"] = json!({});
    }
    next["Purchases"][key] = json!(bought + 1);
    next["Coins"] = json!(balance - PRICE);
    Ok(Purchase::Ready(next))
}

// Original ordinary consumable position: merge an unlocked existing stack;
// otherwise first free consumable cell, then ordinary quickbar fallback.
fn place(state: &Value, bag: &mut Vec<(i32, i64, i64)>) -> Option<(i32, i64)> {
    let end = 96 + crate::tutorial_flags::expansion(state);
    let used: BTreeSet<_> = bag.iter().map(|entry| entry.0).collect();
    if used.len() != bag.len() {
        return None;
    }
    if let Some(entry) = bag.iter_mut().find(|entry| {
        entry.1 == ITEM
            && entry.2 > 0
            && entry.2 < i64::from(i32::MAX)
            && ((65..=end).contains(&entry.0) || (3..=8).contains(&entry.0))
            && !crate::tutorial_flags::locked(state, entry.0)
    }) {
        entry.2 += 1;
        return Some((entry.0, entry.2));
    }
    let slot = (65..=end)
        .chain(3..=8)
        .find(|slot| !used.contains(slot) && !crate::tutorial_flags::locked(state, *slot))?;
    bag.push((slot, ITEM, 1));
    Some((slot, 1))
}

pub fn warm_box_shop(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmBoxShopScope<'_>,
) -> Result<Option<PreparedWarmBoxShop>, StoreError> {
    let WarmBoxShopScope {
        row,
        cache,
        body,
        now,
        runtime,
        guild,
    } = scope;
    if !ordinary_box_request(body)
        || warm_owner_overview_coin_operations(snapshot, row, cache, now)?.is_none()
    {
        return Ok(None);
    }
    let Some(physical) = snapshot.characters.iter().find(|r| *r == row) else {
        return Ok(None);
    };
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let quantity = i32::from_le_bytes(body[5..9].try_into().expect("checked request"));
    let next_data = match purchase(&data, cache.progress.level, quantity)? {
        Purchase::Ready(next) => next,
        Purchase::Denied(reason) => return Ok(Some(declined(&reason)?)),
        Purchase::Unsupported => return Ok(None),
    };
    let state = physical.state()?;
    crate::inventory::validate_fixed_slot_metadata(&state)?;
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let mut raw = crate::inventory::rows(&state)?;
    raw.sort_unstable();
    let mut effective = bag.clone();
    effective.sort_unstable();
    if raw != effective || raw.iter().any(|entry| (363..=374).contains(&entry.0)) {
        return Ok(None);
    }
    let Some((slot, total)) = place(&state, &mut bag) else {
        return Ok(Some(declined(
            "请检查背包对应栏的可用空间和物品锁定状态。",
        )?));
    };
    let Some(candidate) =
        crate::tutorial_flags::write_received_untimed(physical, state, &bag, now, |item| {
            (item == ITEM).then_some(0)
        })?
    else {
        return Ok(None);
    };
    let candidate =
        crate::selection_switch::commit_projection(snapshot, physical, &candidate, now)?;
    let next_data = account_challenges(Some(previous), &next_data, now)?;
    if ChallengeCatalog::pinned()?.has_unclaimed_outside_coin_milestones(&next_data)? {
        return Ok(None);
    }
    let next = globals(snapshot, next_data);
    let mut planned = snapshot.clone();
    planned.globals = next.clone();
    let planned_role = planned
        .characters
        .iter_mut()
        .find(|r| r.id == row.id)
        .ok_or(StoreError::InvalidRecord)?;
    *planned_role = candidate.clone();
    let post = after_tutorial_command(
        &planned,
        &candidate,
        &AdventureCommandContext {
            before: row,
            runtime,
            cache,
            now,
            guild,
        },
    )?;
    let mut expected_progress = cache.progress.clone();
    expected_progress.coins -= PRICE;
    // Reject any path that would need a distinct challenge/reward mutation.
    if post.globals != next || post.cache.progress != expected_progress {
        return Ok(None);
    }
    let mut packets = vec![packet(
        14,
        crate::ordinary3_pickup::item_update(&candidate.state()?, slot, ITEM, total, 0)?,
    )];
    // Direct PublishAdventureAsync remembers the new coin balance; unlike
    // the separate progress-update path it does not send N1337 here.
    packets.extend(post.packets.into_iter().filter(|p| p.opcode != 1337));
    packets.push(EntryPacket {
        class: 1,
        opcode: 1406,
        body: vec![1],
        compressed: false,
    });
    let tab = if (3..=8).contains(&slot) {
        "快捷栏"
    } else {
        "消耗品栏"
    };
    crate::mailbox_commands::activity(
        &mut packets,
        &format!("冒险团商店 · 冒险礼盒 [1阶段] ×1 已放入{tab}"),
        true,
    )?;
    let arad = AradAccountState::read_native(
        next["AdventureAccounts"][&row.account_id]["AradState"].as_str(),
    )?;
    if super::warm_arad_reward::login_due(&arad, crate::journey::service_day(now)?) > 0 {
        return Ok(None);
    }
    let saved = match store.save_native_world_stage(snapshot, &candidate, &next, true) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(Some(declined("商品或角色状态已变化，请重新打开商店。")?));
        }
        Err(error) => return Err(error),
    };
    Ok(Some(PreparedWarmBoxShop {
        saved: Some((saved.snapshot, saved.character, post.cache)),
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sealed_item_spends_only_earned_balance_and_respects_limit() {
        let data = json!({"Coins":100,"Purchases":null});
        let Purchase::Ready(next) = purchase(&data, 1, 1).unwrap() else {
            panic!("ordinary purchase");
        };
        assert_eq!(next["Coins"], 40);
        assert_eq!(next["Purchases"][ITEM.to_string()], 1);
        assert!(matches!(
            purchase(&next, 1, 1).unwrap(),
            Purchase::Denied(_)
        ));
        assert!(matches!(
            purchase(&data, 1, 0).unwrap(),
            Purchase::Denied(_)
        ));
        assert!(matches!(
            purchase(&data, 1, 11).unwrap(),
            Purchase::Denied(_)
        ));
        let mut future = next.clone();
        future["Coins"] = json!(100);
        future["Purchases"][ITEM.to_string()] = json!(10);
        assert!(matches!(
            purchase(&future, 1, 1).unwrap(),
            Purchase::Denied(_)
        ));
    }

    #[test]
    fn sealed_item_respects_slots_locks_and_full_bag() {
        let empty = json!({});
        let mut bag = vec![];
        assert_eq!(place(&empty, &mut bag), Some((65, 1)));
        assert_eq!(place(&empty, &mut bag), Some((65, 2)));
        let locked = json!({"inventory_locks":{"65":true}});
        assert_eq!(place(&locked, &mut bag), Some((66, 1)));
        let mut full: Vec<_> = (65..=96).chain(3..=8).map(|s| (s, 8474, 1)).collect();
        let before = full.clone();
        assert_eq!(place(&empty, &mut full), None);
        assert_eq!(full, before);
    }
}
