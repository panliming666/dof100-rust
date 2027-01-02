//! 61086 settles with the last boss's experience save. The existing world
//! revision check covers the account receipt, inventory and wallet together.
use crate::{
    inventory, ordinary3_entry, ordinary3_pickup, period_inventory, source_state_json,
    store::{
        CharacterRecord, NativeAccountSnapshot, StoreError,
        anton86::{self, Loot},
    },
    town_entry::EntryPacket,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const RECEIPTS: &str = "AccountAnnihilationAnton";
const WEEKLY: u8 = 2;
// A21 unranked gold cards, phase 1 x1 and phase 2 x2. Ordinary dungeons
// don't have the team raid's rank or PC-room draws.
const GOLD: u32 = (50_000 + 60_000 * 2) * 4 / 5;

#[derive(Serialize, Deserialize)]
struct Receipt {
    week: String,
    used: u8,
    last_entry: i64,
}

fn receipt(globals: &Value, account: &str, now: i64) -> Result<Receipt, StoreError> {
    if !globals.is_object() || globals.get(RECEIPTS).is_some_and(|v| !v.is_object()) {
        return Err(StoreError::InvalidRecord);
    }
    let week = period_inventory::calendar(now).thursday;
    let Some(raw) = globals[RECEIPTS].get(account) else {
        return Ok(Receipt {
            week,
            used: 0,
            last_entry: 0,
        });
    };
    let mut old: Receipt =
        serde_json::from_value(raw.clone()).map_err(|_| StoreError::InvalidRecord)?;
    if old.week.len() != 8
        || !old.week.bytes().all(|b| b.is_ascii_digit())
        || old.week > week
        || old.used > WEEKLY
        || old.last_entry <= 0
    {
        return Err(StoreError::InvalidRecord);
    }
    if old.week != week {
        old.week = week;
        old.used = 0;
        // Keep the high-water mark across Thursday for delayed duplicates.
    }
    Ok(old)
}

fn space(row: &CharacterRecord) -> Result<Option<String>, StoreError> {
    let state = row.state()?;
    let gold = state
        .get("gold")
        .map_or(Some(0), Value::as_u64)
        .ok_or(StoreError::InvalidRecord)?;
    if gold > (i32::MAX as u64 - u64::from(GOLD)) {
        return Ok(Some("湮灭安图恩 · 请先为通关奖励预留金币空间。".into()));
    }
    // The first party card always gives material. Up to three other
    // cards can be separate gear / quest items. No more than three distinct
    // materials are possible (10093974, 3330 and 10095702).
    let rows = inventory::rows(&state)?;
    for (start, tab) in [(9, "装备"), (121, "材料"), (233, "任务")] {
        let end = start + 31 + crate::tutorial_flags::expansion(&state);
        if (start..=end)
            .filter(|&slot| {
                !crate::tutorial_flags::locked(&state, slot) && rows.iter().all(|r| r.0 != slot)
            })
            .take(3)
            .count()
            < 3
        {
            return Ok(Some(format!("湮灭安图恩 · 请先在{tab}栏预留 3 个空位。")));
        }
    }
    Ok(None)
}

pub(crate) fn admission_feedback(
    row: &CharacterRecord,
    now: i64,
    globals: &Value,
) -> Result<Option<String>, StoreError> {
    if receipt(globals, &row.account_id, now)?.used == WEEKLY {
        return Ok(None);
    }
    space(row)
}

// Each physical leaf is sampled with its original weight before scaling.
// For a single-copy prize this leaves exactly 1/5 empty probability.
// For stacks stochastic rounding keeps the mean equal to count * 4/5.
fn scaled(item: u32, count: u32, roll: u32) -> u32 {
    if item == 10146499 {
        return 0;
    }
    ((u64::from(count) * 4 + u64::from(roll)) / 5) as u32
}

fn draw() -> Result<Vec<Loot>, StoreError> {
    let mut grants = vec![Loot {
        kind: 0,
        card: 0,
        item: 0,
        count: GOLD,
        flags: 0,
    }];
    for phase in [0, 1] {
        for kind in [1, 3] {
            let boxes = anton86::pool(phase, kind);
            let (id, _, flags) = boxes[anton86::weighted(boxes)?];
            let options = anton86::contents(id);
            let (item, _, count) = options[anton86::weighted(options)?];
            let roll = anton86::weighted(&[(0, 1, 0); 5])? as u32;
            let count = scaled(item, count, roll);
            if count > 0 {
                grants.push(Loot {
                    kind,
                    card: phase,
                    item,
                    count,
                    flags: flags as u8,
                });
            }
        }
    }
    Ok(grants)
}

pub(crate) fn clear(
    snapshot: &NativeAccountSnapshot,
    row: &mut CharacterRecord,
    globals: &mut Value,
    entered: i64,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    if entered <= 0 || row.account_id != snapshot.account.id {
        return Err(StoreError::InvalidRecord);
    }
    let mut packets = Vec::new();
    let mut record = receipt(globals, &row.account_id, now)?;
    if entered <= record.last_entry {
        return Ok(packets);
    }
    if record.used == WEEKLY {
        ordinary3_entry::feedback(
            &mut packets,
            "湮灭安图恩 · 本账号本周已领取两次奖励，本次为练习。",
        )?;
        return Ok(packets);
    }
    if let Some(reason) = space(row)? {
        ordinary3_entry::feedback(&mut packets, &format!("{reason} 本次未扣奖励次数。"))?;
        return Ok(packets);
    }
    let grants = draw()?;
    let mut candidate = row.clone();
    for loot in &grants {
        candidate = anton86::award(snapshot, &candidate, loot, now)?;
    }
    let mut state = candidate.state()?;
    // This is independent of the raid card state and all breakthrough counters.
    state["annihilation_anton_reward"] = json!({"entry": entered, "grants": grants});
    candidate.state_json = source_state_json::state(&state)?;
    let mut projected = snapshot.clone();
    projected.globals = globals.clone();
    projected.globals = ordinary3_pickup::credit_gold(&projected, row, GOLD as i32, now)?;
    record.last_entry = entered;
    record.used += 1;
    projected.globals[RECEIPTS][&row.account_id] = json!(record);
    packets.push(EntryPacket {
        class: 0,
        opcode: 13,
        compressed: false,
        body: inventory::main_bag_body(&projected, &candidate, now)?,
    });
    ordinary3_entry::feedback(
        &mut packets,
        &format!(
            "湮灭安图恩 · 奖励已发放，金币 {GOLD}，物品 {} 份，本账号本周已领取 {}/2 次。",
            grants.len() - 1,
            record.used
        ),
    )?;
    *row = candidate;
    *globals = projected.globals;
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ordinary_hell::tests::fixture;

    const NOW: i64 = 1_798_300_000;

    #[test]
    fn retained_raid_leaves_scale_exactly_with_empty_shares() {
        let mut ids = std::collections::BTreeSet::new();
        for phase in [0, 1] {
            for kind in [1, 3] {
                for &(id, weight, _) in anton86::pool(phase, kind) {
                    assert!(weight > 0);
                    for &(item, weight, count) in anton86::contents(id) {
                        assert!(weight > 0 && count > 0);
                        ids.insert(item);
                        assert_eq!(
                            (0..5).map(|n| scaled(item, count, n)).sum::<u32>(),
                            if item == 10146499 { 0 } else { 4 * count }
                        );
                    }
                }
            }
        }
        assert_eq!(ids.len(), 855);
        assert!((0..5).all(|n| scaled(10146499, 1, n) == 0));
    }

    #[test]
    fn account_limit_and_retry_survive_character_switch_and_week_change() {
        let mut s = fixture(json!([]));
        let mut row = s.characters[0].clone();
        let mut alt = row.clone();
        alt.id += 1;
        alt.slot += 1;
        s.characters.push(alt.clone());
        let mut globals = s.globals.clone();
        let entered = crate::room_session::entered_at_ticks(NOW as u64 * 1000).unwrap();
        for (offset, role) in [(0, &mut row), (1, &mut alt)] {
            let packets = clear(&s, role, &mut globals, entered + offset, NOW).unwrap();
            assert_eq!(packets.iter().filter(|p| p.opcode == 13).count(), 1);
            let state = role.state().unwrap();
            assert_eq!(state["gold"], GOLD);
            assert!(state.get("anton_week_clears").is_none());
            assert!(state.get("anton_round").is_none());
            assert!(
                inventory::rows(&state)
                    .unwrap()
                    .iter()
                    .any(|&(_, item, n)| item == 10093974 && n >= 2)
            );
            assert_eq!(globals[RECEIPTS][&role.account_id]["used"], offset + 1);
            let before = (role.clone(), globals.clone());
            assert!(
                clear(&s, role, &mut globals, entered + offset, NOW)
                    .unwrap()
                    .is_empty()
            );
            assert_eq!((&*role, &globals), (&before.0, &before.1));
            s.globals = globals.clone();
        }
        let before = (row.clone(), globals.clone());
        assert!(
            clear(&s, &mut row, &mut globals, entered + 2, NOW)
                .unwrap()
                .iter()
                .all(|p| p.opcode != 13)
        );
        assert_eq!((&row, &globals), (&before.0, &before.1));
        let next = NOW + 7 * 86400;
        assert!(
            clear(&s, &mut row, &mut globals, entered, next)
                .unwrap()
                .is_empty()
        );
        clear(&s, &mut row, &mut globals, entered + 3, next).unwrap();
        assert_eq!(globals[RECEIPTS][&row.account_id]["used"], 1);
        assert_eq!(row.state().unwrap()["gold"], GOLD * 2);
    }

    #[test]
    fn no_partial_award_or_quota_use_when_inventory_is_full() {
        let s = fixture(json!(
            (9..=40).map(|slot| [slot, 10401, 1]).collect::<Vec<_>>()
        ));
        let mut row = s.characters[0].clone();
        let mut globals = s.globals.clone();
        assert!(admission_feedback(&row, NOW, &globals).unwrap().is_some());
        let packets = clear(&s, &mut row, &mut globals, 1, NOW).unwrap();
        assert!(packets.iter().all(|p| p.opcode == 488));
        assert_eq!(row, s.characters[0]);
        assert_eq!(globals, s.globals);
    }
}
