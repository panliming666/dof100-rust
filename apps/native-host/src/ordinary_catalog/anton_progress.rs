//! Character-local progression for the two ordinary Anton selectors only.
//! Gate 28 has four paired Energy/Volcano layouts. Gate 41 is linear.
use crate::store::{CharacterRecord, StoreError};
use serde_json::{Value, json};

const NAMES: [&str; 6] = [
    "黑雾之源",
    "震颤的大地",
    "擎天之柱",
    "能量阻截战",
    "黑色火山",
    "安徒恩的心脏",
];
const KEY: &str = "anton_hunts";

fn stage(dungeon: u32) -> Option<(u32, u8)> {
    Some(match dungeon {
        9595..=9597 => (28, (dungeon - 9595) as u8),
        9599..=9602 => (28, 3),
        9603..=9606 => (28, 4),
        9607 => (28, 5),
        243..=247 => (41, (dungeon - 243) as u8),
        _ => return None,
    })
}

#[derive(Clone, Copy)]
struct Progress {
    cleared: u8,
    branch: u8,
}

impl Progress {
    fn read(state: &Value, day: &str, gate: u32) -> Self {
        let data = &state[KEY];
        let fresh = Self {
            cleared: 0,
            branch: 1,
        };
        if data["day"].as_str() != Some(day) {
            return fresh;
        }
        let cleared = data[if gate == 28 { "normal" } else { "awakening" }]
            .as_u64()
            .unwrap_or(0);
        if cleared > if gate == 28 { 6 } else { 5 } {
            return fresh;
        }
        let branch = if gate == 28 && cleared >= 4 {
            match data["branch"].as_u64() {
                Some(b @ 1..=4) => b as u8,
                _ => return fresh,
            }
        } else {
            1
        };
        Self {
            cleared: cleared as u8,
            branch,
        }
    }
    fn info(self, gate: u32) -> Vec<u8> {
        // CN100 C863 -> N589, as in LukeNormal.Packet. No quota change here.
        let mut body = vec![0; 17];
        body[..4].copy_from_slice(&gate.to_le_bytes());
        body[4] = self.cleared;
        body[5..9].copy_from_slice(&((1u32 << self.cleared) - 1).to_le_bytes());
        body[9] = self.branch;
        body[13] = 1;
        body
    }
    fn matches(self, dungeon: u32) -> bool {
        match dungeon {
            9599..=9602 if self.cleared >= 4 => dungeon - 9598 == u32::from(self.branch),
            9603..=9606 => dungeon - 9602 == u32::from(self.branch),
            _ => true,
        }
    }
}

pub(crate) fn info(
    row: &CharacterRecord,
    gate: u32,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    if !matches!(gate, 28 | 41) || !crate::campaign86::t_profile() {
        return Ok(None);
    }
    let day = crate::period_inventory::calendar(now).day;
    Ok(Some(Progress::read(&row.state()?, &day, gate).info(gate)))
}

pub(crate) fn blocked(
    row: &CharacterRecord,
    dungeon: u32,
    now: i64,
) -> Result<Option<(String, Vec<u8>)>, StoreError> {
    let Some((gate, index)) = stage(dungeon) else {
        return Ok(None);
    };
    if !crate::campaign86::t_profile() {
        return Ok(None);
    }
    let day = crate::period_inventory::calendar(now).day;
    let p = Progress::read(&row.state()?, &day, gate);
    let reason = if index > p.cleared {
        let mode = if gate == 28 { "普通" } else { "暴走" };
        format!(
            "{mode}安徒恩 · 请先通关「{}」。",
            NAMES[usize::from(p.cleared)]
        )
    } else if !p.matches(dungeon) {
        "普通安徒恩 · 请选择与能量阻截战相同的路线。".to_owned()
    } else {
        return Ok(None);
    };
    Ok(Some((reason, p.info(gate))))
}

pub(crate) fn clear(
    row: &mut CharacterRecord,
    dungeon: u32,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some((gate, index)) = stage(dungeon) else {
        return Ok(None);
    };
    if !crate::campaign86::t_profile() {
        return Ok(None);
    }
    let mut state = row.state()?;
    let day = crate::period_inventory::calendar(now).day;
    let mut progress = Progress::read(&state, &day, gate);
    if index != progress.cleared || !progress.matches(dungeon) {
        return Ok(None);
    }
    if state[KEY]["day"].as_str() != Some(day.as_str()) {
        state[KEY] = json!({"day":day});
    }
    if (9599..=9602).contains(&dungeon) {
        progress.branch = (dungeon - 9598) as u8;
        state[KEY]["branch"] = json!(progress.branch);
    }
    progress.cleared += 1;
    state[KEY][if gate == 28 { "normal" } else { "awakening" }] = json!(progress.cleared);
    row.state_json = crate::source_state_json::state(&state)?;
    Ok(Some(progress.info(gate)))
}
