//! Ordinary warm-owner Arad introductory material and daily login receipt.
use super::*;
use crate::adventure_session::{AdventureCommandContext, after_tutorial_command};

const COIN_LIMIT: i32 = 10_000;
const CONNECT_REWARD: i32 = 100;

pub(super) fn login_due(state: &AradAccountState, today: i32) -> i32 {
    if state.connect_day >= today || state.roster.login_partial_day > today {
        0
    } else if state.roster.login_partial_day == today {
        CONNECT_REWARD - state.roster.login_paid.clamp(0, CONNECT_REWARD)
    } else {
        CONNECT_REWARD
    }
}
fn credit_login(state: &mut AradAccountState, today: i32, space: i32) -> i32 {
    let due = login_due(state, today);
    let paid = due.min(space.max(0));
    if paid == 0 {
        return 0;
    }
    if paid == due {
        state.connect_day = today;
        state.roster.login_partial_day = -1;
        state.roster.login_paid = 0;
    } else {
        state.roster.login_partial_day = today;
        state.roster.login_paid = CONNECT_REWARD - due + paid;
    }
    paid
}
pub(super) fn reward_plan(
    data: &Value,
    opcode: u16,
    body: &[u8],
    today: i32,
) -> Result<Option<(Value, AradAccountState, i32)>, StoreError> {
    // The current native UI cache has only its default hero-region view.
    // Do not admit a different region or a campaign timer through this path.
    if !matches!((opcode, body), (1800, [0]) | (1805, [])) {
        return Ok(None);
    }
    let mut next = data.clone();
    let mut state = AradAccountState::read_native(data["AradState"].as_str())?;
    let Some(coins) = data["Coins"].as_i64().and_then(|v| i32::try_from(v).ok()) else {
        return Ok(None);
    };
    if !(0..=COIN_LIMIT).contains(&coins) {
        return Ok(None);
    }
    if !state.tutorial_gift {
        let Some(ticket) = data["Materials"]["Ticket"]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .filter(|v| *v >= 0)
            .and_then(|v| v.checked_add(10))
        else {
            return Ok(None);
        };
        next["Materials"]["Ticket"] = json!(ticket);
        state.tutorial_gift = true;
    }
    let credit = if opcode == 1805 {
        credit_login(&mut state, today, COIN_LIMIT - coins)
    } else {
        0
    };
    next["Coins"] = json!(coins + credit);
    next["AradState"] = json!(state.write_native()?);
    Ok(Some((next, state, credit)))
}

pub struct WarmAradRewardScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub opcode: u16,
    pub body: &'a [u8],
    pub now: i64,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub guild: (u32, u32),
}
pub struct PreparedWarmAradReward {
    pub snapshot: NativeAccountSnapshot,
    pub cache: AdventureSession,
    pub packets: Vec<EntryPacket>,
}

pub fn warm_arad_reward(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmAradRewardScope<'_>,
) -> Result<Option<PreparedWarmAradReward>, StoreError> {
    let WarmAradRewardScope {
        row,
        cache,
        opcode,
        body,
        now,
        runtime,
        guild,
    } = scope;
    if warm_owner_overview_coin_operations(snapshot, row, cache, now)?.is_none() {
        return Ok(None);
    }
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let today = crate::journey::service_day(now)?;
    let Some((next_data, arad, credit)) = reward_plan(&data, opcode, body, today)? else {
        return Ok(None);
    };
    let next_data = account_challenges(Some(previous), &next_data, now)?;
    // Do not silently omit newly eligible challenge awards. Their staged
    // delivery must be supported before admitting that separate case.
    if ChallengeCatalog::pinned()?.has_unclaimed_outside_coin_milestones(&next_data)? {
        return Ok(None);
    }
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
    let post_data = post
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&snapshot.account.id))
        .ok_or(StoreError::InvalidRecord)?;
    if ChallengeCatalog::pinned()?.has_unclaimed_outside_coin_milestones(post_data)? {
        return Ok(None);
    }
    let overview = AradOverview {
        state: &arad,
        characters: &snapshot.characters,
        team_level: i32::from(post.cache.progress.level),
        team_coins: post.cache.progress.coins,
        today,
        region: 0,
    };
    let mut packets = post.packets;
    // This command's source UpdateAdventureProgress sends a coin-only
    // N1337 before PublishAdventure refreshes the challenge/profile.
    // Ordinary C34 uses a different post-dispatch publication order.
    if let Some(index) = packets
        .iter()
        .position(|p| p.class == 0 && p.opcode == 1337)
    {
        let progress = packets.remove(index);
        packets.insert(0, progress);
    }
    if opcode == 1800 {
        packets.push(packet(
            1880,
            overview.members(AradCatalog::pinned()?, true, false)?,
        ));
    }
    packets.push(packet(1883, overview.status()));
    let mut ack = vec![1];
    if opcode == 1805 {
        ack.extend(credit.to_le_bytes());
    }
    packets.push(EntryPacket {
        class: 1,
        opcode,
        body: ack,
        compressed: false,
    });
    let remaining = login_due(&arad, today);
    if opcode == 1805 && credit > 0 && remaining > 0 {
        crate::mailbox_commands::activity(
            &mut packets,
            &format!("冒险硬币已到账 {credit} 枚。余额已满，今天消费后还可领取 {remaining} 枚。"),
            true,
        )?;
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
    Ok(Some(PreparedWarmAradReward {
        snapshot: synchronized.snapshot,
        cache: post.cache,
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_login_remaining_read_only_clamp_and_date_boundaries() {
        // Detached observed counter values; no credit, plan, account
        // lookup, or save operation is performed.
        for (connect_day, partial_day, observed_paid, expected) in [
            (-1, -1, 0, 100),
            (-1, 999, 99, 100),
            (-1, 1000, -1, 100),
            (-1, 1000, 0, 100),
            (-1, 1000, 1, 99),
            (-1, 1000, 99, 1),
            (-1, 1000, 100, 0),
            (-1, 1000, 101, 0),
            (-1, 1001, 0, 0),
            (1000, -1, 0, 0),
            (1001, 999, 99, 0),
        ] {
            let observed = AradAccountState {
                connect_day,
                roster: crate::arad_state::AradRosterState {
                    login_partial_day: partial_day,
                    login_paid: observed_paid,
                    ..Default::default()
                },
                ..Default::default()
            };
            let before = observed.clone();
            assert_eq!(login_due(&observed, 1000), expected);
            assert_eq!(observed, before);
        }
    }

    #[test]
    fn original_daily_receipt_conserves_capacity_and_future_markers() {
        let mut state = AradAccountState::default();
        assert_eq!(credit_login(&mut state, 1000, 40), 40);
        assert_eq!(state.roster.login_partial_day, 1000);
        assert_eq!(state.roster.login_paid, 40);
        assert_eq!(credit_login(&mut state, 1000, 0), 0);
        assert_eq!(credit_login(&mut state, 999, 100), 0);
        assert_eq!(credit_login(&mut state, 1000, 100), 60);
        assert_eq!(state.connect_day, 1000);
        assert_eq!(state.roster.login_partial_day, -1);
        assert_eq!(state.roster.login_paid, 0);
        assert_eq!(credit_login(&mut state, 1000, 100), 0);
        assert_eq!(credit_login(&mut state, 1001, 100), 100);
    }

    #[test]
    fn introduction_is_once_and_overflow_is_rejected() {
        let data = json!({"Coins":9950,"AradState":"","Materials":{"Ticket":0}});
        let (first, state, credit) = reward_plan(&data, 1800, &[0], 1000).unwrap().unwrap();
        assert!(state.tutorial_gift);
        assert_eq!(credit, 0);
        assert_eq!(first["Materials"]["Ticket"], 10);
        let (next, state, credit) = reward_plan(&first, 1805, &[], 1000).unwrap().unwrap();
        assert_eq!(credit, 50);
        assert_eq!(state.roster.login_paid, 50);
        assert_eq!(next["Materials"]["Ticket"], 10);
        assert_eq!(next["Coins"], 10_000);
        for (op, body) in [(1800, &[1][..]), (1800, &[0, 0]), (1805, &[0])] {
            assert!(reward_plan(&data, op, body, 1000).unwrap().is_none());
        }
        let (via_login, state, credit) = reward_plan(&data, 1805, &[], 1000).unwrap().unwrap();
        assert!(state.tutorial_gift);
        assert_eq!(credit, 50);
        assert_eq!(via_login["Materials"]["Ticket"], 10);
        let mut capped = data.clone();
        capped["Coins"] = json!(10_000);
        let (capped, state, credit) = reward_plan(&capped, 1805, &[], 1000).unwrap().unwrap();
        assert_eq!(credit, 0);
        assert_eq!(state.connect_day, -1);
        assert_eq!(capped["Materials"]["Ticket"], 10);
        let mut full = data;
        full["Materials"]["Ticket"] = json!(i32::MAX);
        assert!(reward_plan(&full, 1800, &[0], 1000).unwrap().is_none());
    }
}
