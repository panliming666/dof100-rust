//! Local CAP-RAID-01 store adapter. Input is the selected physical character,
//! not a view containing projected shared material slots. The ordinary-mode
//! channel, enabled stage and party authority are checked by the caller.
use super::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError};
use crate::{inventory, period_inventory, source_state_json, town_entry::EntryPacket};
use dof100_domain::anton86::{AntonRaid, AntonState, TICKET, WEEKLY_CLEAR_LIMIT};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Access {
    pub(crate) quest: bool,
    pub(crate) grow: u8,
    pub(crate) weekly: u8,
    pub(crate) tickets: u16,
    pub(crate) can_enter: bool,
}

fn seconds(now: u64) -> Result<i64, StoreError> {
    // Calendar input must be a Unix second, never a .NET tick or millisecond.
    u32::try_from(now)
        .map(i64::from)
        .map_err(|_| StoreError::InvalidRecord)
}

const LUKE_TICKET: u32 = 10159649;
const LUKE_BOXES: &[(u32, u32, u32)] = &[
    (10161938, 4500, 0),
    (10161939, 2500, 0),
    (10161940, 2000, 0),
    (10161941, 500, 1),
    (10160384, 10, 1),
    (10160380, 125, 1),
    (10160381, 125, 1),
    (10160382, 240, 1),
];
fn round_name(row: &CharacterRecord) -> &'static str {
    if row.level == 90 {
        "luke90_round"
    } else {
        "anton86_round"
    }
}
fn ticket_slots(state: &Value, now: i64, luke: bool) -> Result<Vec<i32>, StoreError> {
    let mut slots = BTreeSet::new();
    let mut tickets = Vec::new();
    let rows = inventory::rows(state)?;
    if rows.len()
        != state
            .get("inventory")
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    {
        return Err(StoreError::InvalidRecord);
    }
    for (slot, id, count) in rows {
        if !slots.insert(slot) {
            return Err(StoreError::InvalidRecord);
        }
        if id != i64::from(if luke { LUKE_TICKET } else { TICKET }) {
            continue;
        }
        // Phase pack stackable/490014001/chn_490014758.stk stack limit 1.
        if count <= 0 || (!luke && count != 1) || !(9..=362).contains(&slot) {
            return Err(StoreError::InvalidRecord);
        }
        if !crate::tutorial_flags::locked(state, slot)
            && period_inventory::visible(state, slot, id, false, now)
        {
            tickets.push(slot);
        }
    }
    tickets.sort_unstable();
    Ok(tickets)
}

pub(crate) fn inspect(row: &CharacterRecord, now: u64) -> Result<Access, StoreError> {
    let now = seconds(now)?;
    let state = row.state()?;
    let invalid = StoreError::InvalidRecord;
    let value = |key: &str| match state.get(key) {
        None => Ok(0),
        Some(v) => v.as_u64().and_then(|n| u8::try_from(n).ok()).ok_or(invalid),
    };
    let mut grow = value("grow_type")?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 240;
    }
    let luke = row.level == 90;
    let (week, clears) = if luke {
        ("luke_week", "luke_week_clears")
    } else {
        ("anton_week", "anton_week_clears")
    };
    let quest = match state.get("completed_quests") {
        None => false,
        Some(q) => q
            .as_array()
            .ok_or(invalid)?
            .iter()
            .any(|v| v.as_u64() == Some(if luke { 4872 } else { 12829 })),
    };
    let weekly = match state.get(week) {
        None if state.get(clears).is_none() => 0,
        Some(v) => {
            let date = v.as_str().ok_or(invalid)?;
            let this_week = period_inventory::calendar(now).thursday;
            if period_inventory::date_ordinal(date).is_none_or(|d| d.rem_euclid(7) != 0)
                || date > this_week.as_str()
            {
                return Err(invalid);
            }
            if date == this_week { value(clears)? } else { 0 }
        }
        _ => return Err(invalid),
    };
    let slots = ticket_slots(&state, now, luke)?;
    let tickets = inventory::rows(&state)?
        .into_iter()
        .filter(|(slot, _, _)| slots.contains(slot))
        .try_fold(0u16, |n, (_, _, count)| {
            n.checked_add(u16::try_from(count).ok()?)
        })
        .ok_or(invalid)?;
    Ok(Access {
        quest,
        grow,
        weekly,
        tickets,
        can_enter: row.level >= 86 && quest && tickets > 0 && weekly < WEEKLY_CLEAR_LIMIT,
    })
}

fn paid(
    row: &CharacterRecord,
    raid: &mut AntonRaid,
    now: u64,
) -> Result<CharacterRecord, StoreError> {
    if raid.is_luke() != (row.level == 90)
        || raid.state() != AntonState::Recruiting
        || !inspect(row, now)?.can_enter
    {
        return Err(StoreError::RevisionConflict);
    }
    let mut receipt = [0u8; 16];
    getrandom::fill(&mut receipt).map_err(|_| StoreError::Unavailable)?;
    let mut preparing = raid.clone();
    preparing
        .prepare_paid(now, receipt)
        .map_err(|_| StoreError::RevisionConflict)?;
    let mut state = row.state()?;
    inventory::validate_fixed_slot_metadata(&state)?;
    let slot = *ticket_slots(&state, seconds(now)?, raid.is_luke())?
        .first()
        .ok_or(StoreError::InvalidRecord)?;
    // Preserve every unrelated raw item, expiry and slot, even if not currently visible.
    let items = state["inventory"]
        .as_array_mut()
        .ok_or(StoreError::InvalidRecord)?;
    let token = items
        .iter_mut()
        .find(|r| r[0] == slot)
        .ok_or(StoreError::InvalidRecord)?;
    let count = token[2].as_i64().ok_or(StoreError::InvalidRecord)?;
    if count == 1 {
        items.retain(|r| r[0] != slot);
    } else {
        token[2] = json!(count - 1);
    }
    let rolls = if raid.is_luke() {
        json!(weighted(LUKE_BOXES)?)
    } else {
        json!([draws(0)?, draws(1)?])
    };
    state[round_name(row)] = json!({"receipt":receipt,"stage":0,"cards":[],"draws":rolls});
    let mut next = row.clone();
    next.state_json = source_state_json::state(&state)?;
    *raid = preparing;
    Ok(next)
}

impl NativeMysqlStore {
    /// The existing transactional session writer checks exact physical row,
    /// account and world revision before exposing a new snapshot and N13.
    pub(crate) fn commit_anton86_start(
        &self,
        expected: &CharacterRecord,
        raid: &mut AntonRaid,
        now: u64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let mut candidate = raid.clone();
        let result = self.prepare_session_command(expected, |snapshot, row| {
            let next = paid(row, &mut candidate, now)?;
            let body = inventory::main_bag_body(snapshot, &next, seconds(now)?)?;
            Ok((
                snapshot.globals.clone(),
                next,
                vec![EntryPacket {
                    class: 0,
                    opcode: 13,
                    body,
                    compressed: false,
                }],
            ))
        })?;
        *raid = candidate;
        Ok(result)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Loot {
    pub(crate) kind: u8,
    pub(crate) card: u8,
    pub(crate) item: u32,
    pub(crate) count: u32,
    pub(crate) flags: u8,
}

pub(crate) fn rewards(row: &CharacterRecord) -> Result<Vec<Loot>, StoreError> {
    let state = row.state()?;
    if state.get(round_name(row)).is_none() {
        return Ok(Vec::new());
    }
    serde_json::from_value(state[round_name(row)]["cards"].clone())
        .map_err(|_| StoreError::InvalidRecord)
}

// A21 server, not the client's different weights. No PC-room entitlement.
pub(crate) fn pool(phase: u8, kind: u8) -> &'static [(u32, u32, u32)] {
    match (phase, kind) {
        (0, 1) => &[(10094735, 1, 0)],
        (0, 3) => &[
            (10157773, 50, 0),
            (10157774, 31, 0),
            (10157775, 3, 1),
            (10157776, 1, 1),
            (10157777, 15, 1),
        ],
        (1, 1) => &[
            (10157778, 65, 0),
            (10157779, 31, 0),
            (10157780, 3, 1),
            (10157781, 1, 1),
        ],
        (1, 3) => &[
            (10157782, 775, 0),
            (10157783, 145, 1),
            (10157784, 50, 1),
            (10157785, 25, 1),
            (10157786, 5, 1),
        ],
        _ => &[],
    }
}

pub(crate) fn weighted(rows: &[(u32, u32, u32)]) -> Result<usize, StoreError> {
    let total: u32 = rows.iter().map(|row| row.1).sum();
    if total == 0 {
        return Err(StoreError::InvalidRecord);
    }
    let limit = u32::MAX - u32::MAX % total;
    let mut value = loop {
        let roll = getrandom::u32().map_err(|_| StoreError::Unavailable)?;
        if roll < limit {
            break roll % total;
        }
    };
    for (index, row) in rows.iter().enumerate() {
        if value < row.1 {
            return Ok(index);
        }
        value -= row.1;
    }
    Err(StoreError::InvalidRecord)
}

// Freeze both levels of the draw in the entry transaction. Store indices,
// never trust a stored template ID or client-supplied count as an award.
fn draws(phase: u8) -> Result<[[usize; 2]; 2], StoreError> {
    let draw = |kind| {
        let candidates = pool(phase, kind);
        let outer = weighted(candidates)?;
        let inner = weighted(contents(candidates[outer].0))?;
        Ok::<_, StoreError>([outer, inner])
    };
    Ok([draw(1)?, draw(3)?])
}

fn resolve(phase: u8, kind: u8, card: u8, rank: u8, round: &Value) -> Result<Loot, StoreError> {
    let invalid = StoreError::InvalidRecord;
    let (item, count, flags) = if kind == 0 {
        // Exact [STATE REWARD] rank if present, otherwise -1.
        let gold = match rank {
            2 => 70000,
            3 => 80000,
            _ if phase == 1 => 60000,
            _ => 50000,
        };
        (0, gold * (u32::from(phase) + 1), 0)
    } else {
        let index = usize::from(kind == 3);
        let [outer, inner]: [usize; 2] =
            serde_json::from_value(round["draws"][usize::from(phase)][index].clone())
                .map_err(|_| invalid)?;
        let &(id, _, flags) = pool(phase, kind).get(outer).ok_or(invalid)?;
        let &(item, _, count) = contents(id).get(inner).ok_or(invalid)?;
        (item, count, flags as u8)
    };
    Ok(Loot {
        kind,
        card,
        item,
        count,
        flags,
    })
}

pub(crate) fn award(
    snapshot: &super::NativeAccountSnapshot,
    row: &CharacterRecord,
    loot: &Loot,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let mut state = row.state()?;
    let mut next = row.clone();
    let item = i64::from(loot.item);
    let count = i64::from(loot.count);
    match item {
        0 => {
            let current = match state.get("gold") {
                None => 0,
                Some(gold) => gold.as_u64().ok_or(StoreError::InvalidRecord)?,
            };
            let sum = current
                .checked_add(u64::from(loot.count))
                .filter(|&n| n <= i32::MAX as u64)
                .ok_or(StoreError::InvalidRecord)?;
            state["gold"] = json!(sum);
        }
        10308807
        | 10161938..=10161941
        | 10160384
        | 10160380..=10160382
        | 3330
        | 10093974
        | 10095702
        | 10094747..=10094783
        | 10095701 => {
            let start = if matches!(item,10161938..=10161941|10160384|10160380..=10160382|3330 | 10093974 | 10095702)
            {
                121
            } else {
                233
            };
            let end = start + 31 + crate::tutorial_flags::expansion(&state);
            let mut rows = inventory::rows(&state)?;
            let free = |slot| !crate::tutorial_flags::locked(&state, slot);
            if let Some(old) = rows.iter_mut().find(|r| {
                let (slot, id, n) = **r;
                id == item
                    && (start..=end).contains(&slot)
                    && free(slot)
                    && n <= (if id == 10308807 {
                        4000
                    } else {
                        i64::from(i32::MAX)
                    }) - count
            }) {
                old.2 += count;
            } else {
                let slot = (start..=end)
                    .find(|&slot| free(slot) && rows.iter().all(|r| r.0 != slot))
                    .ok_or(StoreError::InvalidRecord)?;
                rows.push((slot, item, count));
            }
            rows.sort_by_key(|r| r.0);
            state["inventory"] = json!(rows);
        }
        _ => {
            let next_state = crate::ordinary3_pickup::receive_gear(snapshot, row, item, now)?
                .ok_or(StoreError::InvalidRecord)?;
            return crate::ordinary3_pickup::commit_candidate(snapshot, row, next_state, now);
        }
    }
    next.state_json = source_state_json::state(&state)?;
    Ok(next)
}

fn settlement(
    row: &CharacterRecord,
    raid: &mut AntonRaid,
    kind: u8,
    card: u8,
    now: u64,
) -> Result<(Value, Vec<Loot>), StoreError> {
    let reject = StoreError::RevisionConflict;
    let access = inspect(row, now)?;
    if raid.is_luke() != (row.level == 90)
        || kind > 1
        || !access.quest
        || access.weekly >= WEEKLY_CLEAR_LIMIT
        || row.level < 86
    {
        return Err(reject);
    }
    let mut state = row.state()?;
    let mut round = state[round_name(row)].clone();
    let receipt = raid.receipt().ok_or(reject)?;
    let phase = raid.phase();
    if round["receipt"] != json!(receipt) || round["stage"] != phase {
        return Err(reject);
    }
    if round["cards_phase"] != phase {
        round["cards"] = json!([]);
        round["cards_phase"] = json!(phase);
    }
    let mut cards: Vec<Loot> =
        serde_json::from_value(round["cards"].clone()).map_err(|_| reject)?;
    if cards.len() > 1
        || cards
            .iter()
            .any(|c| c.kind > 1 || raid.selected_card(c.kind) != Some(c.card))
        || cards.len()
            != [0, 1]
                .iter()
                .filter(|&&k| raid.selected_card(k).is_some())
                .count()
    {
        return Err(reject);
    }
    let mut grants = Vec::new();
    for (k, c) in [(kind, card), (3, 1)] {
        if k == 3 && cards.len() != 2 {
            break;
        }
        raid.reward_granted(k, c).map_err(|_| reject)?;
        let prize = if raid.is_luke() {
            // Party boosters contain 25/100 of 10308807. Keep the final
            // weighted squad booster intact. No extra PC-room or Anton gold.
            let (item, count, flags) = match (phase, k) {
                (0, 1) => (10308807, 25, 0),
                (1, 1) => (10308807, 100, 0),
                (1, 3) => {
                    let index = round["draws"].as_u64().ok_or(reject)?;
                    let &(code, _, flag) = LUKE_BOXES.get(index as usize).ok_or(reject)?;
                    (code, 1, flag as u8)
                }
                _ => (0, 0, 0),
            };
            Loot {
                kind: k,
                card: c,
                item,
                count,
                flags,
            }
        } else {
            resolve(phase, k, c, raid.rank(), &round)?
        };
        cards.push(prize.clone());
        if prize.count > 0 {
            grants.push(prize);
        }
    }
    if raid.rewards_complete() {
        raid.finish_rewards(now).map_err(|_| reject)?;
        round["stage"] = json!(phase + 1);
        if raid.state() == AntonState::Finished {
            state[if raid.is_luke() {
                "luke_week"
            } else {
                "anton_week"
            }] = json!(period_inventory::calendar(seconds(now)?).thursday);
            state[if raid.is_luke() {
                "luke_week_clears"
            } else {
                "anton_week_clears"
            }] = json!(access.weekly + 1);
        }
    }
    round["cards"] = json!(cards);
    state[round_name(row)] = round;
    Ok((state, grants))
}

impl NativeMysqlStore {
    /// Apply the two selected cards and automatic squad reward at most once
    /// each. The final card, squad prize and weekly credit commit together.
    pub(crate) fn commit_anton86_card(
        &self,
        expected: &CharacterRecord,
        raid: &mut AntonRaid,
        kind: u8,
        card: u8,
        now: u64,
    ) -> Result<PreparedSessionCommand, StoreError> {
        let mut candidate = raid.clone();
        let result = self.prepare_session_command(expected, |snapshot, row| {
            let (state, grants) = settlement(row, &mut candidate, kind, card, now)?;
            let now = seconds(now)?;
            let mut next = row.clone();
            next.state_json = source_state_json::state(&state)?;
            let mut globals = snapshot.globals.clone();
            for loot in grants {
                if loot.item == 0 {
                    globals = crate::ordinary3_pickup::credit_gold(
                        snapshot,
                        row,
                        loot.count as i32,
                        now,
                    )?;
                }
                next = award(snapshot, &next, &loot, now)?;
            }
            let body = inventory::main_bag_body(snapshot, &next, now)?;
            Ok((
                globals,
                next,
                vec![EntryPacket {
                    class: 0,
                    opcode: 13,
                    body,
                    compressed: false,
                }],
            ))
        })?;
        *raid = candidate;
        Ok(result)
    }
}

// A21 server etc/raid/anton.etc and stackable/*.stk [int data]. Identical
// boxes share one table. Preserve duplicate entries and source weights.
pub(crate) fn contents(id: u32) -> &'static [(u32, u32, u32)] {
    match id {
        10094735 => &[(10093974, 100, 3), (10093974, 100, 4)],
        10157773 | 10157778 => &[
            (3330, 100, 100),
            (3330, 100, 110),
            (3330, 100, 120),
            (3330, 100, 130),
            (3330, 100, 140),
            (3330, 100, 150),
        ],
        10157774 => &[(10093974, 100, 3), (10093974, 100, 4), (10093974, 100, 5)],
        10157775 | 10157780 => &[
            (108040274, 100, 1),
            (108040274, 100, 1),
            (100180388, 100, 1),
            (100180388, 100, 1),
            (100260419, 100, 1),
            (100260419, 100, 1),
            (106010306, 100, 1),
            (106010306, 100, 1),
            (108030319, 100, 1),
            (108030319, 100, 1),
            (108000314, 100, 1),
            (108000314, 100, 1),
            (109010250, 100, 1),
            (109010250, 100, 1),
            (106000278, 100, 1),
            (106000278, 100, 1),
            (100090289, 100, 1),
            (100090289, 100, 1),
            (114000106, 100, 1),
            (114000106, 100, 1),
            (100150425, 100, 1),
            (100150425, 100, 1),
            (100100439, 100, 1),
            (100100439, 100, 1),
            (109040090, 100, 1),
            (109040090, 100, 1),
            (104020322, 100, 1),
            (104020322, 100, 1),
            (102030330, 100, 1),
            (102030330, 100, 1),
            (106020367, 100, 1),
            (106020367, 100, 1),
            (104040342, 100, 1),
            (104040342, 100, 1),
            (100290275, 100, 1),
            (100290275, 100, 1),
            (100210414, 100, 1),
            (100210414, 100, 1),
            (109030147, 100, 1),
            (109030147, 100, 1),
            (100140284, 100, 1),
            (100140284, 100, 1),
            (100220421, 100, 1),
            (100220421, 100, 1),
            (101040331, 100, 1),
            (101040331, 100, 1),
            (100250415, 100, 1),
            (100250415, 100, 1),
            (100070443, 100, 1),
            (100070443, 100, 1),
            (114010092, 100, 1),
            (114010092, 100, 1),
            (101010652, 100, 1),
            (101010652, 100, 1),
            (100200408, 100, 1),
            (100200408, 100, 1),
            (104030326, 100, 1),
            (104030326, 100, 1),
            (102020299, 100, 1),
            (102020299, 100, 1),
            (100321947, 100, 1),
            (100321947, 100, 1),
            (109000261, 100, 1),
            (109000261, 100, 1),
            (102010391, 100, 1),
            (102010391, 100, 1),
            (100230389, 100, 1),
            (100230389, 100, 1),
            (108010284, 100, 1),
            (108010284, 100, 1),
            (100160392, 100, 1),
            (100160392, 100, 1),
            (100050518, 100, 1),
            (100050518, 100, 1),
            (100120436, 100, 1),
            (100120436, 100, 1),
            (101000496, 100, 1),
            (101000496, 100, 1),
            (101030516, 100, 1),
            (101030516, 100, 1),
            (104010321, 100, 1),
            (104010321, 100, 1),
            (108020260, 100, 1),
            (108020260, 100, 1),
            (104000340, 100, 1),
            (104000340, 100, 1),
            (100240274, 100, 1),
            (100240274, 100, 1),
            (100352104, 100, 1),
            (100352104, 100, 1),
            (100080411, 100, 1),
            (100080411, 100, 1),
            (102000326, 100, 1),
            (102000326, 100, 1),
            (100190265, 100, 1),
            (100190265, 100, 1),
            (106040283, 100, 1),
            (106040283, 100, 1),
            (100312092, 100, 1),
            (100312092, 100, 1),
            (102040363, 100, 1),
            (102040363, 100, 1),
            (100300209, 100, 1),
            (100300209, 100, 1),
            (100170427, 100, 1),
            (100170427, 100, 1),
            (100270412, 100, 1),
            (100270412, 100, 1),
            (100110433, 100, 1),
            (100110433, 100, 1),
            (101020458, 100, 1),
            (101020458, 100, 1),
            (100343174, 100, 1),
            (100343174, 100, 1),
            (106030402, 100, 1),
            (106030402, 100, 1),
            (100280374, 100, 1),
            (100280374, 100, 1),
            (100130404, 100, 1),
            (100130404, 100, 1),
            (100060446, 100, 1),
            (100060446, 100, 1),
        ],
        10157776 | 10157781 => &[
            (10094769, 10, 1),
            (10094771, 10, 1),
            (10094759, 10, 1),
            (10094767, 10, 1),
            (10094749, 10, 1),
            (10094779, 10, 1),
            (10094755, 50, 1),
            (10094775, 50, 1),
            (10094763, 50, 1),
            (10094765, 50, 1),
            (10094773, 100, 1),
            (10094761, 100, 1),
            (10094777, 100, 1),
            (10094781, 100, 1),
            (10094757, 100, 1),
            (10094751, 100, 1),
            (10094753, 100, 1),
            (10094747, 150, 1),
            (10094783, 150, 1),
        ],
        10157777 | 10157782 => &[
            (31128, 150, 1),
            (31710, 150, 1),
            (32324, 150, 1),
            (29133, 150, 1),
            (29377, 150, 1),
            (29716, 150, 1),
            (30024, 150, 1),
            (37375, 150, 1),
            (37676, 150, 1),
            (33092, 150, 1),
            (33385, 150, 1),
            (33692, 150, 1),
            (33991, 150, 1),
            (35076, 150, 1),
            (35089, 150, 1),
            (35384, 150, 1),
            (35686, 150, 1),
            (35981, 150, 1),
            (27730, 150, 1),
            (28282, 150, 1),
            (28297, 150, 1),
            (31425, 150, 1),
            (31722, 150, 1),
            (32019, 150, 1),
            (29728, 150, 1),
            (30292, 150, 1),
            (37081, 150, 1),
            (36285, 150, 1),
            (28026, 150, 1),
            (27582, 150, 1),
            (34271, 150, 1),
            (27130, 150, 1),
            (109040079, 150, 1),
            (440023, 150, 1),
            (440024, 150, 1),
            (440025, 150, 1),
            (440026, 150, 1),
            (440027, 150, 1),
            (440028, 150, 1),
            (440029, 150, 1),
            (440046, 150, 1),
            (440189, 150, 1),
            (440371, 150, 1),
            (100340340, 150, 1),
            (100340329, 150, 1),
            (100340464, 150, 1),
            (440194, 150, 1),
            (440004, 150, 1),
            (440063, 150, 1),
            (440064, 150, 1),
            (440065, 150, 1),
            (440066, 150, 1),
            (440067, 150, 1),
            (440068, 150, 1),
            (440069, 150, 1),
            (440116, 150, 1),
            (440117, 150, 1),
            (440118, 150, 1),
            (440119, 150, 1),
            (440120, 150, 1),
            (440121, 150, 1),
            (440122, 150, 1),
            (440123, 150, 1),
            (440124, 150, 1),
            (440125, 150, 1),
            (440126, 150, 1),
            (440127, 150, 1),
            (440128, 150, 1),
            (440129, 150, 1),
            (440130, 150, 1),
            (440131, 150, 1),
            (440132, 150, 1),
            (440133, 150, 1),
            (440134, 150, 1),
            (440135, 150, 1),
            (440136, 150, 1),
            (440137, 150, 1),
            (440138, 150, 1),
            (440139, 150, 1),
            (440140, 150, 1),
            (440141, 150, 1),
            (440142, 150, 1),
            (440143, 150, 1),
            (440144, 150, 1),
            (440145, 150, 1),
            (440146, 150, 1),
            (440223, 150, 1),
            (440224, 150, 1),
            (440225, 150, 1),
            (440226, 150, 1),
            (440228, 150, 1),
            (440229, 150, 1),
            (440230, 150, 1),
            (440231, 150, 1),
            (440232, 150, 1),
            (440233, 150, 1),
            (440234, 150, 1),
            (440263, 150, 1),
            (440264, 150, 1),
            (440265, 150, 1),
            (440266, 150, 1),
            (440318, 150, 1),
            (440319, 150, 1),
            (440320, 150, 1),
            (440321, 150, 1),
            (440334, 150, 1),
            (440335, 150, 1),
            (440336, 150, 1),
            (440337, 150, 1),
            (440358, 150, 1),
            (440362, 150, 1),
            (440435, 150, 1),
            (440436, 150, 1),
            (440444, 150, 1),
            (440445, 150, 1),
            (440447, 150, 1),
            (100340430, 150, 1),
            (100340431, 150, 1),
            (100340684, 150, 1),
            (100340685, 150, 1),
            (20187, 150, 1),
            (22179, 150, 1),
            (24208, 150, 1),
            (100341737, 150, 1),
            (100341738, 150, 1),
            (100342904, 150, 1),
            (100342914, 150, 1),
            (100342915, 150, 1),
            (100343047, 150, 1),
            (100343048, 150, 1),
            (440227, 150, 1),
            (100342946, 150, 1),
            (100343153, 150, 1),
            (100343184, 150, 1),
            (100343185, 150, 1),
            (100344287, 150, 1),
            (100344284, 150, 1),
            (100343210, 150, 1),
            (450004, 100, 1),
            (450013, 100, 1),
            (450014, 100, 1),
            (450015, 100, 1),
            (450016, 100, 1),
            (450039, 100, 1),
            (450125, 100, 1),
            (450024, 100, 1),
            (450025, 100, 1),
            (450026, 100, 1),
            (450027, 100, 1),
            (450028, 100, 1),
            (450029, 100, 1),
            (450030, 100, 1),
            (450058, 100, 1),
            (450059, 100, 1),
            (450060, 100, 1),
            (450061, 100, 1),
            (450062, 100, 1),
            (450063, 100, 1),
            (450064, 100, 1),
            (450065, 100, 1),
            (450066, 100, 1),
            (450067, 100, 1),
            (450068, 100, 1),
            (450069, 100, 1),
            (450070, 100, 1),
            (450071, 100, 1),
            (450072, 100, 1),
            (450073, 100, 1),
            (450074, 100, 1),
            (450080, 100, 1),
            (450081, 100, 1),
            (450082, 100, 1),
            (450083, 100, 1),
            (450110, 100, 1),
            (450111, 100, 1),
            (450112, 100, 1),
            (450113, 100, 1),
            (450122, 100, 1),
            (450138, 100, 1),
            (450139, 100, 1),
            (100350323, 100, 1),
            (100350324, 100, 1),
            (100350790, 100, 1),
            (100350791, 100, 1),
            (100351956, 100, 1),
            (100352085, 100, 1),
            (100352111, 100, 1),
            (100344385, 150, 1),
            (100344386, 150, 1),
            (100344391, 150, 1),
            (100344392, 150, 1),
            (100344382, 150, 1),
            (100352719, 100, 1),
            (100352726, 100, 1),
            (114000091, 150, 1),
            (114010077, 150, 1),
            (100352632, 100, 1),
            (104030021, 75, 1),
            (104040021, 75, 1),
            (102010090, 75, 1),
            (102020024, 75, 1),
            (109000019, 75, 1),
            (109010018, 75, 1),
            (106000021, 75, 1),
            (106020019, 75, 1),
            (106030022, 75, 1),
            (108010019, 75, 1),
            (108000021, 75, 1),
            (108030020, 75, 1),
            (108040019, 75, 1),
            (101020023, 75, 1),
            (104010018, 75, 1),
            (104020019, 75, 1),
            (104000022, 75, 1),
            (102000028, 75, 1),
            (102030023, 75, 1),
            (102040024, 75, 1),
            (109020018, 75, 1),
            (106040020, 75, 1),
            (108020019, 75, 1),
            (101030018, 75, 1),
            (101040019, 75, 1),
            (101010021, 75, 1),
            (106010021, 75, 1),
            (101000004, 75, 1),
            (109040080, 75, 1),
            (100320004, 75, 1),
            (100300002, 75, 1),
            (100310002, 75, 1),
            (100340347, 75, 1),
            (100340311, 75, 1),
            (100340312, 75, 1),
            (100340313, 75, 1),
            (100340314, 75, 1),
            (100340315, 75, 1),
            (100340316, 75, 1),
            (100340317, 75, 1),
            (100340318, 75, 1),
            (100340319, 75, 1),
            (100340322, 75, 1),
            (100340336, 75, 1),
            (100340467, 75, 1),
            (100340418, 75, 1),
            (100340419, 75, 1),
            (100340105, 75, 1),
            (100340106, 75, 1),
            (100340107, 75, 1),
            (100340108, 75, 1),
            (100340109, 75, 1),
            (100340110, 75, 1),
            (100340111, 75, 1),
            (100340112, 75, 1),
            (100340113, 75, 1),
            (100340114, 75, 1),
            (100340115, 75, 1),
            (100340116, 75, 1),
            (100340117, 75, 1),
            (100340118, 75, 1),
            (100340119, 75, 1),
            (100340120, 75, 1),
            (100340121, 75, 1),
            (100340122, 75, 1),
            (100340123, 75, 1),
            (100340124, 75, 1),
            (100340125, 75, 1),
            (100340126, 75, 1),
            (100340127, 75, 1),
            (100340128, 75, 1),
            (100340129, 75, 1),
            (100340130, 75, 1),
            (100340131, 75, 1),
            (100340132, 75, 1),
            (100340133, 75, 1),
            (100340134, 75, 1),
            (100340135, 75, 1),
            (100340136, 75, 1),
            (100340040, 75, 1),
            (100340042, 75, 1),
            (100340043, 75, 1),
            (100340044, 75, 1),
            (100340045, 75, 1),
            (100340047, 75, 1),
            (100340048, 75, 1),
            (100340049, 75, 1),
            (100340051, 75, 1),
            (100340052, 75, 1),
            (100340053, 75, 1),
            (100340054, 75, 1),
            (100340056, 75, 1),
            (100340057, 75, 1),
            (100340058, 75, 1),
            (100340061, 75, 1),
            (100340062, 75, 1),
            (100340063, 75, 1),
            (100340064, 75, 1),
            (100340065, 75, 1),
            (100340067, 75, 1),
            (100340068, 75, 1),
            (100340069, 75, 1),
            (100340070, 75, 1),
            (100340071, 75, 1),
            (100340046, 75, 1),
            (100340050, 75, 1),
            (100340059, 75, 1),
            (100340060, 75, 1),
            (100340066, 75, 1),
            (100340072, 75, 1),
            (100340321, 75, 1),
            (100340327, 75, 1),
            (100340680, 75, 1),
            (100340681, 75, 1),
            (100340310, 75, 1),
            (100340320, 75, 1),
            (100341745, 75, 1),
            (100341746, 75, 1),
            (100342913, 75, 1),
            (100342916, 75, 1),
            (100342917, 75, 1),
            (100343049, 75, 1),
            (100343050, 75, 1),
            (100340041, 75, 1),
            (100340055, 75, 1),
            (100342947, 75, 1),
            (100343154, 75, 1),
            (100343186, 75, 1),
            (100343187, 75, 1),
            (100344387, 75, 1),
            (100344390, 75, 1),
            (100344393, 75, 1),
            (100344396, 75, 1),
            (100344384, 75, 1),
            (114000092, 75, 1),
            (114010078, 75, 1),
            (100344285, 75, 1),
            (100344288, 75, 1),
            (101020254, 50, 1),
            (101040144, 50, 1),
            (102020123, 50, 1),
            (104010134, 50, 1),
            (104020141, 50, 1),
            (106000088, 50, 1),
            (106030124, 50, 1),
            (108010087, 50, 1),
            (108040103, 50, 1),
            (108000101, 50, 1),
            (108030081, 50, 1),
            (109000102, 50, 1),
            (109010094, 50, 1),
            (104030147, 50, 1),
            (106020089, 50, 1),
            (102000132, 50, 1),
            (102010188, 50, 1),
            (104040153, 50, 1),
            (109020084, 50, 1),
            (106040093, 50, 1),
            (102030149, 50, 1),
            (106010123, 50, 1),
            (104000150, 50, 1),
            (101030211, 50, 1),
            (102040096, 50, 1),
            (101010325, 50, 1),
            (108020083, 50, 1),
            (101000196, 50, 1),
            (101000320, 50, 1),
            (109040081, 50, 1),
            (100320585, 50, 1),
            (100320586, 50, 1),
            (100320587, 50, 1),
            (100320588, 50, 1),
            (100310869, 50, 1),
            (100310605, 50, 1),
            (100320696, 50, 1),
            (100341670, 50, 1),
            (100350007, 50, 1),
            (100350013, 50, 1),
            (100350014, 50, 1),
            (100350015, 50, 1),
            (100350016, 50, 1),
            (100350577, 50, 1),
            (100350017, 50, 1),
            (100350050, 50, 1),
            (100350051, 50, 1),
            (100350052, 50, 1),
            (100350053, 50, 1),
            (100350054, 50, 1),
            (100350055, 50, 1),
            (100350056, 50, 1),
            (100350057, 50, 1),
            (100350058, 50, 1),
            (100350059, 50, 1),
            (100350060, 50, 1),
            (100350061, 50, 1),
            (100350062, 50, 1),
            (100350063, 50, 1),
            (100350064, 50, 1),
            (100350065, 50, 1),
            (100350066, 50, 1),
            (100350067, 50, 1),
            (100350068, 50, 1),
            (100350069, 50, 1),
            (100350070, 50, 1),
            (100350071, 50, 1),
            (100350072, 50, 1),
            (100350073, 50, 1),
            (100350074, 50, 1),
            (100350075, 50, 1),
            (100350076, 50, 1),
            (100350077, 50, 1),
            (100350078, 50, 1),
            (100350079, 50, 1),
            (100350080, 50, 1),
            (100350081, 50, 1),
            (100350082, 50, 1),
            (100350083, 50, 1),
            (100350084, 50, 1),
            (100350327, 50, 1),
            (100350328, 50, 1),
            (100350794, 50, 1),
            (100350795, 50, 1),
            (100351957, 50, 1),
            (100350719, 50, 1),
            (100350720, 50, 1),
            (100350722, 50, 1),
            (100350767, 50, 1),
            (100350123, 50, 1),
            (100350131, 50, 1),
            (100350129, 50, 1),
            (100350133, 50, 1),
            (100352086, 50, 1),
            (100352112, 50, 1),
            (100352720, 50, 1),
            (100352727, 50, 1),
            (114000093, 50, 1),
            (114010079, 50, 1),
            (104010031, 50, 1),
            (104020032, 50, 1),
            (104040035, 50, 1),
            (104000036, 50, 1),
            (104030037, 50, 1),
            (102020036, 50, 1),
            (102030034, 50, 1),
            (109000033, 50, 1),
            (109010031, 50, 1),
            (109020031, 50, 1),
            (106010034, 50, 1),
            (106020031, 50, 1),
            (106040032, 50, 1),
            (106030036, 50, 1),
            (106000033, 50, 1),
            (108000033, 50, 1),
            (108030032, 50, 1),
            (108010034, 50, 1),
            (108020031, 50, 1),
            (102000043, 50, 1),
            (101020037, 50, 1),
            (101040033, 50, 1),
            (102010102, 50, 1),
            (102040036, 50, 1),
            (101030031, 50, 1),
            (101010035, 50, 1),
            (108040032, 50, 1),
            (101000017, 50, 1),
            (109040082, 50, 1),
            (100340345, 50, 1),
            (100340285, 50, 1),
            (100340295, 50, 1),
            (100340296, 50, 1),
            (100340297, 50, 1),
            (100340298, 50, 1),
            (100340299, 50, 1),
            (100340300, 50, 1),
            (100340301, 50, 1),
            (100340302, 50, 1),
            (100340303, 50, 1),
            (100340309, 50, 1),
            (100340334, 50, 1),
            (100340465, 50, 1),
            (100340436, 50, 1),
            (100340443, 50, 1),
            (100340441, 50, 1),
            (100340445, 50, 1),
            (100340219, 50, 1),
            (100340220, 50, 1),
            (100340221, 50, 1),
            (100340222, 50, 1),
            (100340223, 50, 1),
            (100340224, 50, 1),
            (100340225, 50, 1),
            (100340226, 50, 1),
            (100340227, 50, 1),
            (100340228, 50, 1),
            (100340229, 50, 1),
            (100340230, 50, 1),
            (100340231, 50, 1),
            (100340232, 50, 1),
            (100340233, 50, 1),
            (100340234, 50, 1),
            (100340235, 50, 1),
            (100340236, 50, 1),
            (100340237, 50, 1),
            (100340238, 50, 1),
            (100340239, 50, 1),
            (100340240, 50, 1),
            (100340241, 50, 1),
            (100340242, 50, 1),
            (100340243, 50, 1),
            (100340244, 50, 1),
            (100340245, 50, 1),
            (100340246, 50, 1),
            (100340247, 50, 1),
            (100340248, 50, 1),
            (100340249, 50, 1),
            (100340250, 50, 1),
            (100340251, 50, 1),
            (100340252, 50, 1),
            (100340253, 50, 1),
            (100340254, 50, 1),
            (100340255, 50, 1),
            (100340256, 50, 1),
            (100340257, 50, 1),
            (100340258, 50, 1),
            (100340259, 50, 1),
            (100340260, 50, 1),
            (100340261, 50, 1),
            (100340262, 50, 1),
            (100340263, 50, 1),
            (100340264, 50, 1),
            (100340265, 50, 1),
            (100340266, 50, 1),
            (100340267, 50, 1),
            (100340268, 50, 1),
            (100340269, 50, 1),
            (100340270, 50, 1),
            (100340271, 50, 1),
            (100340272, 50, 1),
            (100340274, 50, 1),
            (100340275, 50, 1),
            (100340276, 50, 1),
            (100340277, 50, 1),
            (100340278, 50, 1),
            (100340279, 50, 1),
            (100340280, 50, 1),
            (100340281, 50, 1),
            (100340282, 50, 1),
            (100340283, 50, 1),
            (100340305, 50, 1),
            (100340307, 50, 1),
            (100340688, 50, 1),
            (100340689, 50, 1),
            (100340690, 50, 1),
            (100340691, 50, 1),
            (100341747, 50, 1),
            (100341748, 50, 1),
            (100341749, 50, 1),
            (100341750, 50, 1),
            (100342907, 50, 1),
            (100342918, 50, 1),
            (100342919, 50, 1),
            (100341652, 50, 1),
            (100341653, 50, 1),
            (100341655, 50, 1),
            (100341707, 50, 1),
            (100340273, 50, 1),
            (100343155, 50, 1),
            (100343156, 50, 1),
            (100343188, 50, 1),
            (100343189, 50, 1),
            (100310007, 50, 1),
            (100320009, 50, 1),
            (100300007, 50, 1),
            (100344388, 50, 1),
            (100344389, 50, 1),
            (100344394, 50, 1),
            (100344395, 50, 1),
            (100344383, 50, 1),
            (114000094, 50, 1),
            (114010080, 50, 1),
            (100352100, 50, 1),
            (100352101, 50, 1),
            (100352102, 50, 1),
            (100352103, 50, 1),
            (100352124, 50, 1),
            (100352125, 50, 1),
            (100352126, 50, 1),
            (100352127, 50, 1),
            (100352138, 50, 1),
            (100352139, 50, 1),
            (100352140, 50, 1),
            (100352141, 50, 1),
            (100352603, 50, 1),
            (100352604, 50, 1),
            (100352605, 50, 1),
            (100352606, 50, 1),
            (100352651, 50, 1),
            (100352653, 50, 1),
            (100352655, 50, 1),
            (100352657, 50, 1),
            (100352661, 50, 1),
            (100352663, 50, 1),
            (100352666, 50, 1),
            (100352668, 50, 1),
            (100352671, 50, 1),
            (100352673, 50, 1),
            (100352675, 50, 1),
            (100352677, 50, 1),
            (100352679, 50, 1),
            (100352681, 50, 1),
            (100352684, 50, 1),
            (100352686, 50, 1),
            (100352765, 50, 1),
            (100352767, 50, 1),
            (100352633, 50, 1),
            (101040146, 25, 1),
            (101020256, 25, 1),
            (102000135, 25, 1),
            (102010191, 25, 1),
            (102020126, 25, 1),
            (102030152, 25, 1),
            (104030143, 25, 1),
            (104040154, 25, 1),
            (104000153, 25, 1),
            (106000090, 25, 1),
            (106030126, 25, 1),
            (106040094, 25, 1),
            (106010125, 25, 1),
            (106040095, 25, 1),
            (108010089, 25, 1),
            (108020084, 25, 1),
            (108000102, 25, 1),
            (108030082, 25, 1),
            (109000104, 25, 1),
            (109010095, 25, 1),
            (109010096, 25, 1),
            (102010190, 25, 1),
            (104010135, 25, 1),
            (104020146, 25, 1),
            (106020091, 25, 1),
            (108040108, 25, 1),
            (109020087, 25, 1),
            (101020258, 25, 1),
            (101040148, 25, 1),
            (101020259, 25, 1),
            (102020127, 25, 1),
            (102000136, 25, 1),
            (104010138, 25, 1),
            (104020145, 25, 1),
            (104000154, 25, 1),
            (104030145, 25, 1),
            (104040156, 25, 1),
            (106020090, 25, 1),
            (106040096, 25, 1),
            (106030128, 25, 1),
            (106010128, 25, 1),
            (106040097, 25, 1),
            (108000104, 25, 1),
            (108030084, 25, 1),
            (108010091, 25, 1),
            (108040107, 25, 1),
            (108020086, 25, 1),
            (109000106, 25, 1),
            (109010097, 25, 1),
            (109020086, 25, 1),
            (106000093, 25, 1),
            (102030153, 25, 1),
            (102010193, 25, 1),
            (101030212, 25, 1),
            (102040097, 25, 1),
            (102040100, 25, 1),
            (101030215, 25, 1),
            (101010327, 25, 1),
            (102040099, 25, 1),
            (101000200, 25, 1),
            (101010328, 25, 1),
            (101000199, 25, 1),
            (109040083, 25, 1),
            (109040084, 25, 1),
            (100310785, 25, 1),
            (100310786, 25, 1),
            (100310527, 25, 1),
            (100310528, 25, 1),
            (100320591, 25, 1),
            (100310790, 25, 1),
            (100320595, 25, 1),
            (100310606, 25, 1),
            (100320697, 25, 1),
            (100310532, 25, 1),
            (100310870, 25, 1),
            (100341668, 25, 1),
            (100341669, 25, 1),
            (100350657, 25, 1),
            (114000095, 25, 1),
            (114000088, 25, 1),
            (114010124, 25, 1),
            (114010081, 25, 1),
            (100343170, 25, 1),
            (100343171, 25, 1),
            (100343172, 25, 1),
            (100343173, 25, 1),
            (100343198, 25, 1),
            (100343199, 25, 1),
            (100343200, 25, 1),
            (100343201, 25, 1),
            (100343215, 25, 1),
            (100343216, 25, 1),
            (100343217, 25, 1),
            (100343218, 25, 1),
            (100344246, 25, 1),
            (100344247, 25, 1),
            (100344248, 25, 1),
            (100344249, 25, 1),
            (100344293, 25, 1),
            (100344295, 25, 1),
            (100344297, 25, 1),
            (100344299, 25, 1),
            (100344302, 25, 1),
            (100344304, 25, 1),
            (100344307, 25, 1),
            (100344309, 25, 1),
            (100344312, 25, 1),
            (100344314, 25, 1),
            (100344316, 25, 1),
            (100344318, 25, 1),
            (100344320, 25, 1),
            (100344322, 25, 1),
            (100344325, 25, 1),
            (100344327, 25, 1),
            (100344428, 25, 1),
            (100344430, 25, 1),
            (100344286, 25, 1),
            (100344289, 25, 1),
        ],
        10157779 => &[(10093974, 100, 1), (10093974, 100, 2)],
        10157783 => &[(10095702, 100, 1)],
        10157784 => &[
            (101000497, 10, 1),
            (101010653, 10, 1),
            (101020459, 10, 1),
            (101030517, 10, 1),
            (101040332, 10, 1),
            (102000327, 10, 1),
            (102010392, 10, 1),
            (102020300, 10, 1),
            (102030331, 10, 1),
            (102040364, 10, 1),
            (104000341, 10, 1),
            (104010322, 10, 1),
            (104020323, 10, 1),
            (104030327, 10, 1),
            (104040343, 10, 1),
            (106000279, 10, 1),
            (106010307, 10, 1),
            (106020368, 10, 1),
            (106030403, 10, 1),
            (106040284, 10, 1),
            (108000315, 10, 1),
            (108010285, 10, 1),
            (108020261, 10, 1),
            (108030320, 10, 1),
            (108040275, 10, 1),
            (109000262, 10, 1),
            (109010251, 10, 1),
            (109030148, 10, 1),
            (109040091, 10, 1),
            (114000096, 10, 1),
            (114010082, 10, 1),
        ],
        10157785 => &[
            (100300212, 50, 1),
            (100312095, 50, 1),
            (100321954, 50, 1),
            (100300213, 100, 1),
            (100312096, 100, 1),
            (100321955, 100, 1),
            (100343175, 50, 1),
            (100352106, 50, 1),
            (100343176, 100, 1),
            (100352107, 100, 1),
        ],
        10157786 => &[(10095701, 1000, 1)],
        _ => &[],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn role() -> CharacterRecord {
        CharacterRecord {id:1,slot:0,job:9,favorite_slot:0,level:86,name:"Example".into(),account_id:"example".into(),other:Default::default(),state_json:json!({"grow_type":33,"completed_quests":[12829],"inventory":[[121,TICKET,1],[123,3330,11]],"anton_week":"19700101","anton_week_clears":1,"extra":"untouched"}).to_string()}
    }
    #[test]
    fn spend_one_only_for_first_start_and_after_qualification() {
        let mut raid = AntonRaid::default();
        let mut row = role();
        let access = inspect(&row, 1).unwrap();
        assert_eq!(
            access,
            Access {
                quest: true,
                grow: 32,
                weekly: 1,
                tickets: 1,
                can_enter: true
            }
        );
        let after = paid(&row, &mut raid, 1).unwrap();
        assert_eq!(
            after.state().unwrap()["inventory"],
            json!([[123, 3330, 11]])
        );
        assert_eq!(after.state().unwrap()["extra"], "untouched");
        assert_eq!(inspect(&after, 1).unwrap().tickets, 0);
        assert!(paid(&after, &mut raid, 1).is_err());
        row.level = 85;
        assert!(paid(&row, &mut raid, 1).is_err());
        assert!(raid.receipt().is_some());
        assert!(paid(&role(), &mut raid, 1).is_err());
    }
    #[test]
    fn thursday_reset_and_invalid_source_refusal() {
        let mut row = role();
        let mut value = row.state().unwrap();
        value["anton_week_clears"] = json!(2);
        row.state_json = value.to_string();
        let boundary = 7 * 86400 - 7200;
        assert!(!inspect(&row, boundary - 1).unwrap().can_enter);
        assert!(inspect(&row, boundary).unwrap().can_enter);
        for edit in [
            json!({"inventory_locks":{"121":true}}),
            json!({"completed_quests":[]}),
            json!({"inventory":[[121,TICKET,2]]}),
            json!({"inventory":[[121,TICKET,1],[121,3330,2]]}),
            json!({"anton_week":"junk"}),
        ] {
            let mut bad = value.clone();
            bad.as_object_mut()
                .unwrap()
                .extend(edit.as_object().unwrap().clone());
            row.state_json = bad.to_string();
            assert!(paid(&row, &mut AntonRaid::default(), boundary).is_err());
        }
    }
    #[test]
    fn round_receipt_freezes_both_draws_and_credit_only_follows_final_cards() {
        let mut raid = AntonRaid::default();
        let mut row = paid(&role(), &mut raid, 1).unwrap();
        let mut other = AntonRaid::default();
        let wrong = paid(&role(), &mut other, 1).unwrap();
        for d in [210, 210, 210, 210, 213, 213, 215, 215] {
            let v = raid.enter(d, 4).unwrap();
            raid.clear(v, 4).unwrap();
        }
        for phase in 0..=1 {
            let now = if phase == 0 { 5 } else { 10 };
            if phase == 1 {
                raid.prepare(6).unwrap();
                let v = raid.enter(218, 9).unwrap();
                raid.change_barrier(0, 0, 9).unwrap();
                raid.clear(v, 9).unwrap();
                for d in [219, 220, 220, 220, 220, 220] {
                    let v = raid.enter(d, 9).unwrap();
                    raid.clear(v, 9).unwrap();
                }
            }
            raid.movie_done().unwrap();
            assert!(settlement(&wrong, &mut raid, 0, 2, now).is_err());
            let prior = raid.clone();
            let (first, grants) = settlement(&row, &mut raid, 1, 3, now).unwrap();
            let retry = settlement(&row, &mut prior.clone(), 1, 3, now).unwrap();
            assert_eq!(grants, retry.1);
            row.state_json = first.to_string();
            assert!(settlement(&row, &mut prior.clone(), 1, 3, now).is_err());
            assert_eq!(inspect(&row, now).unwrap().weekly, 1);
            let (last, grants) = settlement(&row, &mut raid, 0, 0, now).unwrap();
            row.state_json = last.to_string();
            assert_eq!(grants.len(), 2);
            assert_eq!(grants[0].count, if phase == 0 { 50000 } else { 120000 });
            assert_eq!(grants[1].kind, 3);
            assert_eq!(rewards(&row).unwrap().len(), 3);
            assert_eq!(inspect(&row, now).unwrap().weekly, 1 + phase);
        }
        assert_eq!(raid.state(), AntonState::Finished);
    }
    #[test]
    fn reward_catalog_exact_86_server_pools() {
        let mut unique = BTreeSet::new();
        for (phase, kind, total) in [(0, 1, 1), (0, 3, 100), (1, 1, 100), (1, 3, 1000)] {
            let options = pool(phase, kind);
            assert_eq!(options.iter().map(|r| r.1).sum::<u32>(), total);
            for &(id, _, _) in options {
                assert!(!contents(id).is_empty());
                for &(item, weight, count) in contents(id) {
                    assert!(weight > 0 && count > 0 && item > 0);
                    unique.insert(item);
                }
            }
        }
        assert_eq!(unique.len(), 855);
        assert!(contents(490016352).is_empty());
    }
}
