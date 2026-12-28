//! Ordinary shop-3 account summoning gem, paid only by existing game coins.
use super::*;
use crate::adventure_session::{AdventureCommandContext, after_tutorial_command};

const ITEM: i32 = 10_316_361;
const PRICE: i32 = 100;
const LIMIT: i32 = 150;
const COIN_LIMIT: i32 = 10_000;

pub fn ordinary_gem_request(body: &[u8]) -> bool {
    body.len() == 9 && body[0] == 3 && body[1..5] == ITEM.to_le_bytes()
}

enum GemPlan {
    Purchased(Value),
    Rejected(String),
}

fn plan(data: &Value, level: u8, quantity: i32) -> Result<GemPlan, StoreError> {
    if !(1..=LIMIT).contains(&quantity) {
        return Ok(GemPlan::Rejected(format!(
            "购买数量无效，这件商品每月限购 {LIMIT} 件。"
        )));
    }
    let number = |value: &Value| {
        value
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)
    };
    let balance = number(&data["Coins"])?;
    let gem = number(&data["Materials"]["Gem"])?;
    if !(0..=COIN_LIMIT).contains(&balance) || gem < 0 {
        return Err(StoreError::InvalidRecord);
    }
    let key = ITEM.to_string();
    let bought = data["Purchases"].get(&key).map_or(Ok(0), number)?;
    if !(0..=LIMIT).contains(&bought)
        || !(data["Purchases"].is_null() || data["Purchases"].is_object())
    {
        return Err(StoreError::InvalidRecord);
    }
    let cost = PRICE * quantity;
    if level < 1 {
        return Ok(GemPlan::Rejected("需要冒险团达到 1 级。".into()));
    }
    if bought > LIMIT - quantity {
        return Ok(GemPlan::Rejected(format!(
            "本月这件商品还可购买 {} 件。",
            LIMIT - bought
        )));
    }
    if cost > balance {
        return Ok(GemPlan::Rejected(format!(
            "冒险硬币不足，需要 {cost}，当前有 {balance}。"
        )));
    }
    let Some(gems) = gem.checked_add(quantity) else {
        return Ok(GemPlan::Rejected("冒险宝石已没有足够的存放空间。".into()));
    };
    let mut next = data.clone();
    if next["Purchases"].is_null() {
        next["Purchases"] = json!({});
    }
    next["Purchases"][key] = json!(bought + quantity);
    next["Coins"] = json!(balance - cost);
    next["Materials"]["Gem"] = json!(gems);
    Ok(GemPlan::Purchased(next))
}

pub struct WarmGemShopScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub body: &'a [u8],
    pub now: i64,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub guild: (u32, u32),
}

pub struct PreparedWarmGemShop {
    pub saved: Option<(NativeAccountSnapshot, AdventureSession)>,
    pub packets: Vec<EntryPacket>,
}

pub fn warm_gem_shop(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmGemShopScope<'_>,
) -> Result<Option<PreparedWarmGemShop>, StoreError> {
    let WarmGemShopScope {
        row,
        cache,
        body,
        now,
        runtime,
        guild,
    } = scope;
    if !ordinary_gem_request(body)
        || warm_owner_overview_coin_operations(snapshot, row, cache, now)?.is_none()
    {
        return Ok(None);
    }
    let quantity = i32::from_le_bytes(body[5..9].try_into().expect("checked shop body"));
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let next_data = match plan(&data, cache.progress.level, quantity)? {
        GemPlan::Purchased(next) => next,
        GemPlan::Rejected(reason) => {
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
            return Ok(Some(PreparedWarmGemShop {
                saved: None,
                packets,
            }));
        }
    };
    let next_data = account_challenges(Some(previous), &next_data, now)?;
    let next = globals(snapshot, next_data);
    let mut planned = snapshot.clone();
    planned.globals = next.clone();
    let post = after_tutorial_command(
        &planned,
        row,
        &AdventureCommandContext {
            before: row,
            runtime,
            cache,
            now,
            guild,
        },
    )?;
    let data = post
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&snapshot.account.id))
        .ok_or(StoreError::InvalidRecord)?;
    if ChallengeCatalog::pinned()?.has_unclaimed_outside_coin_milestones(data)? {
        return Ok(None);
    }
    let state = AradAccountState::read_native(data["AradState"].as_str())?;
    let today = crate::journey::service_day(now)?;
    let mut packets = post.packets;
    packets.push(EntryPacket {
        class: 1,
        opcode: 1406,
        body: vec![1],
        compressed: false,
    });
    crate::mailbox_commands::activity(
        &mut packets,
        &format!("冒险宝石 ×{quantity} 已存入冒险团的召唤材料，账号内共用。"),
        true,
    )?;
    // A purchase can free coin space, but never claims any login reward.
    if cache.progress.coins > post.cache.progress.coins
        && super::warm_arad_reward::login_due(&state, today) > 0
    {
        packets.push(packet(
            1883,
            AradOverview {
                state: &state,
                characters: &snapshot.characters,
                team_level: i32::from(post.cache.progress.level),
                team_coins: post.cache.progress.coins,
                today,
                region: 0,
            }
            .status(),
        ));
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let saved = store.save_ordinary3_adventure(snapshot, physical, &next)?;
    let physical = saved
        .snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let synchronized = store.save_ordinary3_adventure(&saved.snapshot, physical, &post.globals)?;
    Ok(Some(PreparedWarmGemShop {
        saved: Some((synchronized.snapshot, post.cache)),
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_gem_consumes_only_available_coins_and_monthly_quota() {
        let data = json!({"Coins":100,"Materials":{"Gem":2},"Purchases":null});
        let GemPlan::Purchased(next) = plan(&data, 1, 1).unwrap() else {
            panic!("ordinary paid purchase");
        };
        assert_eq!(next["Coins"], 0);
        assert_eq!(next["Materials"]["Gem"], 3);
        assert_eq!(next["Purchases"][ITEM.to_string()], 1);
        assert_eq!(data["Materials"]["Gem"], 2);
        assert!(matches!(plan(&next, 1, 1).unwrap(), GemPlan::Rejected(_)));
        assert!(matches!(plan(&data, 1, 0).unwrap(), GemPlan::Rejected(_)));
        assert!(matches!(plan(&data, 1, 151).unwrap(), GemPlan::Rejected(_)));
        assert!(matches!(plan(&data, 0, 1).unwrap(), GemPlan::Rejected(_)));

        let mut limit = next.clone();
        limit["Coins"] = json!(10_000);
        limit["Purchases"][ITEM.to_string()] = json!(149);
        assert!(matches!(plan(&limit, 1, 2).unwrap(), GemPlan::Rejected(_)));
        let GemPlan::Purchased(last) = plan(&limit, 1, 1).unwrap() else {
            panic!("last monthly purchase");
        };
        assert_eq!(last["Purchases"][ITEM.to_string()], 150);
        assert_eq!(last["Coins"], 9_900);
        assert!(matches!(plan(&last, 1, 1).unwrap(), GemPlan::Rejected(_)));

        let mut overflow = limit;
        overflow["Materials"]["Gem"] = json!(i32::MAX);
        assert!(matches!(
            plan(&overflow, 1, 1).unwrap(),
            GemPlan::Rejected(_)
        ));
        let mut request = vec![3];
        request.extend(ITEM.to_le_bytes());
        request.extend(1i32.to_le_bytes());
        assert!(ordinary_gem_request(&request));
        request[0] = 1;
        assert!(!ordinary_gem_request(&request));
        request[0] = 3;
        request[1] ^= 1;
        assert!(!ordinary_gem_request(&request));
    }
}
