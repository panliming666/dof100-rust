//! Ordinary first grade-one mercenary capsule upgrade. Only the existing
//! warm owner's single, genuinely recruited mercenary and fixed first
//! milestone are admitted; no hero, other grade, later milestone, purchase,
//! or new source of capsules is opened. No host dispatch in this candidate.
use super::*;
use crate::adventure_session::{AdventureCommandContext, after_tutorial_command};

const CAPSULE_EXPERIENCE: i64 = 50_000;
const CAPSULE_LIMIT: i32 = 10_000;
const COIN_LIMIT: i32 = 10_000;
const FIRST_LEVEL: i32 = 10;
const FIRST_REWARD: i32 = 50;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn request(body: &[u8]) -> Option<(i32, i32)> {
    // Original ReadAradMember: region, own character, mercenary. Current
    // verified ordinary UI is region0, only mercenary identity (not hero).
    let body: &[u8; 13] = body.try_into().ok()?;
    if body[0] != 0
        || !matches!(
            u32::from_le_bytes(body[1..5].try_into().ok()?),
            0 | u32::MAX
        )
    {
        return None;
    }
    let merc = i32::try_from(u32::from_le_bytes(body[5..9].try_into().ok()?)).ok()?;
    let count = i32::from_le_bytes(body[9..13].try_into().ok()?);
    (merc > 0 && count > 0 && count <= CAPSULE_LIMIT).then_some((merc, count))
}
fn source_gain(exp: i32, max: i32, count: i32) -> Option<i32> {
    if count <= 0
        || count > CAPSULE_LIMIT
        || exp < 0
        || exp >= max
        || i64::from(count - 1) * CAPSULE_EXPERIENCE >= i64::from(max - exp)
    {
        return None;
    }
    i32::try_from(i64::from(max).min(i64::from(exp) + i64::from(count) * CAPSULE_EXPERIENCE)).ok()
}
fn first_reward(level: i32, old: i32, coins: i32) -> Option<(i32, i32)> {
    if !(1..=FIRST_LEVEL).contains(&level)
        || !matches!(old, 0 | FIRST_LEVEL)
        || old > level
        || !(0..=COIN_LIMIT).contains(&coins)
    {
        return None;
    }
    if level == FIRST_LEVEL && old == 0 && COIN_LIMIT - coins >= FIRST_REWARD {
        Some((FIRST_LEVEL, FIRST_REWARD))
    } else {
        // Original ClaimLevelRewards never partially consumes a milestone;
        // keep its prior reward level when the wallet has insufficient room.
        Some((old, 0))
    }
}
struct UpgradePlan {
    data: Value,
    state: AradAccountState,
    credit: i32,
}
fn ordinary_upgrade(
    data: &Value,
    body: &[u8],
    catalog: &AradCatalog,
) -> Result<Option<UpgradePlan>, StoreError> {
    let Some((merc, count)) = request(body) else {
        return Ok(None);
    };
    let mut state = AradAccountState::read_native(data["AradState"].as_str())?;
    let roster = &mut state.roster;
    // The real F184 ordinary intro and single-recruit receipt already
    // establishes the current owner and capsule inventory. Neither is made by
    // this planner; no hero/preset/foreign actor can be targeted.
    if !state.tutorial_gift
        || !state.recruited
        || roster.mercenaries.len() != 1
        || !(0..=CAPSULE_LIMIT).contains(&roster.capsules)
        || count > roster.capsules
    {
        return Ok(None);
    }
    let Some(unit) = roster
        .mercenaries
        .iter_mut()
        .find(|u| u.id == merc && u.grade == 1)
    else {
        return Ok(None);
    };
    if catalog.template(unit).is_none() {
        return Ok(None);
    }
    // Source AradRoster.Pvf.cs 8fb2ec32, AradRoster.cs f1c04682,
    // CharStore.Arad.cs a1e75fb7 (identical fd72/68). Original grade-one
    // curve and first level-ten reward; never fabricate a threshold.
    let thresholds = catalog.arad_roster.thresholds.first().ok_or_else(invalid)?;
    if thresholds.get(8) != Some(&259328)
        || thresholds.get(9) != Some(&308006)
        || catalog.arad_roster.rewards.first().map(Vec::as_slice)
            != Some(&[10, 50, 100, 150, 200, 200][..])
    {
        return Err(invalid());
    }
    let max = *thresholds.last().ok_or_else(invalid)?;
    let Some(exp) = source_gain(unit.exp, max, count) else {
        return Ok(None);
    };
    let level_before = catalog.unit_level(unit);
    if !(1..=FIRST_LEVEL).contains(&level_before) || unit.reward_level > level_before {
        return Ok(None);
    }
    unit.exp = exp;
    let level = catalog.unit_level(unit);
    let Some(coins) = data["Coins"].as_i64().and_then(|n| i32::try_from(n).ok()) else {
        return Err(invalid());
    };
    let Some((reward_level, credit)) = first_reward(level, unit.reward_level, coins) else {
        return Ok(None);
    };
    unit.reward_level = reward_level;
    roster.capsules -= count;
    let mut next = data.clone();
    next["AradState"] = json!(state.write_native()?);
    next["Coins"] = json!(coins + credit);
    Ok(Some(UpgradePlan {
        data: next,
        state,
        credit,
    }))
}
pub struct WarmAradUpgradeScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub body: &'a [u8],
    pub now: i64,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub guild: (u32, u32),
}
pub struct PreparedWarmAradUpgrade {
    pub saved: Option<(NativeAccountSnapshot, AdventureSession)>,
    pub packets: Vec<EntryPacket>,
}
fn decline() -> PreparedWarmAradUpgrade {
    PreparedWarmAradUpgrade {
        saved: None,
        packets: vec![EntryPacket {
            class: 1,
            opcode: 1802,
            body: vec![0, 1, 0],
            compressed: false,
        }],
    }
}
/// No dispatcher yet. The caller must keep the existing authenticated
/// current-owner/solitary/Town/region0 gate as for the real F184 path.
pub fn warm_arad_upgrade(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmAradUpgradeScope<'_>,
) -> Result<Option<PreparedWarmAradUpgrade>, StoreError> {
    let WarmAradUpgradeScope {
        row,
        cache,
        body,
        now,
        runtime,
        guild,
    } = scope;
    if runtime.phase != "Town"
        || !runtime.backpack_init_sent
        || warm_owner_overview_coin_operations(snapshot, row, cache, now)?.is_none()
    {
        return Ok(None);
    }
    let previous = account(snapshot).ok_or_else(invalid)?;
    let data = normalized_account(Some(previous), now)?;
    let catalog = AradCatalog::pinned()?;
    let Some(plan) = ordinary_upgrade(&data, body, catalog)? else {
        return Ok(Some(decline()));
    };
    let committed = globals(
        snapshot,
        account_challenges(Some(previous), &plan.data, now)?,
    );
    let mut planned = snapshot.clone();
    planned.globals = committed.clone();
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
    // The source first reward does not deliver other challenge rewards or
    // mutate another actor. Preserve the existing warm proof; never replace
    // an unsupported post-refresh with a different eligibility assumption.
    if post.globals != committed
        || ChallengeCatalog::pinned()?
            .has_unclaimed_outside_coin_milestones(account(&planned).ok_or_else(invalid)?)?
    {
        return Ok(Some(decline()));
    }
    let overview = AradOverview {
        state: &plan.state,
        characters: &snapshot.characters,
        team_level: i32::from(post.cache.progress.level),
        team_coins: post.cache.progress.coins,
        today: crate::journey::service_day(now)?,
        region: 0,
    };
    let mut packets = post.packets;
    // Original positive coin-only update precedes PublishAdventure.
    if plan.credit > 0
        && let Some(index) = packets
            .iter()
            .position(|p| p.class == 0 && p.opcode == 1337)
    {
        let progress = packets.remove(index);
        packets.insert(0, progress);
    }
    packets.push(packet(1880, overview.members(catalog, true, false)?));
    packets.push(packet(1882, overview.members(catalog, false, false)?));
    packets.push(packet(1883, overview.status()));
    packets.push(EntryPacket {
        class: 1,
        opcode: 1802,
        body: vec![1],
        compressed: false,
    });
    if plan.credit > 0 {
        crate::mailbox_commands::activity(
            &mut packets,
            &format!("队员等级奖励已到账，冒险硬币增加 {} 枚。", plan.credit),
            false,
        )?;
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or_else(invalid)?;
    // Source single account SaveAdventureData: consume real capsule, update
    // exact roster unit, credit its earned milestone together; CAS checks
    // the actual owner physical row and world, no retry on unknown commit.
    let saved = match store.save_ordinary3_adventure(snapshot, physical, &committed) {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict) => {
            let mut result = decline();
            crate::mailbox_commands::activity(
                &mut result.packets,
                "角色信息已变化，请重新打开冒险团后重试。",
                true,
            )?;
            return Ok(Some(result));
        }
        Err(error) => return Err(error),
    };
    Ok(Some(PreparedWarmAradUpgrade {
        saved: Some((saved.snapshot, post.cache)),
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_capsule_bounds_and_first_coin_capacity() {
        // Detached arithmetic only: no fabricated earned capsule or role.
        let max = *AradCatalog::pinned().unwrap().arad_roster.thresholds[0]
            .last()
            .unwrap();
        assert_eq!(source_gain(0, max, 1), Some(50_000));
        assert_eq!(source_gain(50_000, max, 5), Some(300_000));
        assert_eq!(source_gain(max - 1, max, 1), Some(max));
        assert!(source_gain(max - 1, max, 2).is_none());
        assert!(source_gain(max, max, 1).is_none());
        assert!(source_gain(-1, max, 1).is_none());
        assert!(source_gain(0, max, 0).is_none());
        assert!(source_gain(0, max, 10_001).is_none());
        assert_eq!(first_reward(4, 0, 0), Some((0, 0)));
        assert_eq!(first_reward(10, 0, 9950), Some((10, 50)));
        assert_eq!(first_reward(10, 0, 9951), Some((0, 0)));
        assert_eq!(first_reward(10, 0, 10_000), Some((0, 0)));
        assert_eq!(first_reward(10, 10, 0), Some((10, 0)));
        assert!(first_reward(20, 0, 0).is_none());
    }
}
