//! Read-only original N733 complete character relationship projection.
//! Source NpcFavorCN.Pvf.cs Leaders and CharStore.NpcFavor.cs NpcRelationships,
//! pinned C# 68d38fbd5e2a26e6cbef6a500325a27299ddac1f.
//! C806 operation 1 changes only the source owner’s appearance palette.
//! Gift operations and account challenge credit are not authorized here.
use crate::store::{CharacterRecord, StoreError};
use serde_json::Value;

// Original leaders only: shared location aliases do not own separate records.
struct Leader {
    id: i32,
    close: i32,
    ceiling: i32,
    locations: &'static [(u32, u32)],
}
const LEADERS: &[Leader] = &[
    Leader {
        id: 1,
        close: 30000,
        ceiling: 40000,
        locations: &[(38, 0)],
    },
    Leader {
        id: 2,
        close: 30000,
        ceiling: 40000,
        locations: &[(38, 1), (68, 0)],
    },
    Leader {
        id: 3,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 0)],
    },
    Leader {
        id: 4,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 3)],
    },
    Leader {
        id: 5,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 4), (45, 2)],
    },
    Leader {
        id: 6,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 0)],
    },
    Leader {
        id: 7,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 3), (45, 1)],
    },
    Leader {
        id: 9,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 3), (45, 1)],
    },
    Leader {
        id: 11,
        close: 40000,
        ceiling: 50000,
        locations: &[(40, 1), (40, 4), (40, 6)],
    },
    Leader {
        id: 12,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 2)],
    },
    Leader {
        id: 17,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 0)],
    },
    Leader {
        id: 18,
        close: 40000,
        ceiling: 50000,
        locations: &[(39, 0)],
    },
    Leader {
        id: 19,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 1), (40, 4), (40, 6)],
    },
    Leader {
        id: 26,
        close: 30000,
        ceiling: 40000,
        locations: &[(41, 1)],
    },
    Leader {
        id: 27,
        close: 40000,
        ceiling: 50000,
        locations: &[(39, 2), (45, 0)],
    },
    Leader {
        id: 28,
        close: 40000,
        ceiling: 50000,
        locations: &[(40, 2), (43, 0)],
    },
    Leader {
        id: 29,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 0), (40, 3)],
    },
    Leader {
        id: 30,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 0), (40, 3)],
    },
    Leader {
        id: 36,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 1), (40, 3)],
    },
    Leader {
        id: 39,
        close: 30000,
        ceiling: 40000,
        locations: &[(43, 0)],
    },
    Leader {
        id: 41,
        close: 30000,
        ceiling: 40000,
        locations: &[(43, 0)],
    },
    Leader {
        id: 45,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 3), (80, 0), (85, 2), (89, 0)],
    },
    Leader {
        id: 57,
        close: 30000,
        ceiling: 40000,
        locations: &[(6, 3)],
    },
    Leader {
        id: 58,
        close: 40000,
        ceiling: 50000,
        locations: &[(6, 0)],
    },
    Leader {
        id: 59,
        close: 50000,
        ceiling: 55000,
        locations: &[(6, 0)],
    },
    Leader {
        id: 60,
        close: 30000,
        ceiling: 40000,
        locations: &[(6, 3), (40, 1), (40, 6)],
    },
    Leader {
        id: 64,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 2), (41, 1), (42, 0), (45, 0)],
    },
    Leader {
        id: 65,
        close: 30000,
        ceiling: 40000,
        locations: &[(9, 1), (14, 0)],
    },
    Leader {
        id: 66,
        close: 30000,
        ceiling: 40000,
        locations: &[(9, 0)],
    },
    Leader {
        id: 72,
        close: 30000,
        ceiling: 40000,
        locations: &[(38, 5), (44, 0)],
    },
    Leader {
        id: 76,
        close: 40000,
        ceiling: 50000,
        locations: &[(14, 1)],
    },
    Leader {
        id: 77,
        close: 30000,
        ceiling: 40000,
        locations: &[(14, 1)],
    },
    Leader {
        id: 78,
        close: 100000,
        ceiling: 110000,
        locations: &[(14, 1), (76, 0), (79, 0)],
    },
    Leader {
        id: 79,
        close: 30000,
        ceiling: 40000,
        locations: &[(14, 0)],
    },
    Leader {
        id: 123,
        close: 30000,
        ceiling: 40000,
        locations: &[(11, 1)],
    },
    Leader {
        id: 124,
        close: 30000,
        ceiling: 40000,
        locations: &[(11, 1)],
    },
    Leader {
        id: 125,
        close: 60000,
        ceiling: 65000,
        locations: &[(11, 0), (40, 1), (40, 3)],
    },
    Leader {
        id: 126,
        close: 40000,
        ceiling: 50000,
        locations: &[(11, 0)],
    },
    Leader {
        id: 133,
        close: 50000,
        ceiling: 65000,
        locations: &[(6, 2), (20, 2)],
    },
    Leader {
        id: 144,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 0)],
    },
    Leader {
        id: 146,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 0)],
    },
    Leader {
        id: 149,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 0), (39, 1), (40, 3), (41, 0)],
    },
    Leader {
        id: 150,
        close: 30000,
        ceiling: 40000,
        locations: &[(17, 1), (70, 1)],
    },
    Leader {
        id: 155,
        close: 50000,
        ceiling: 55000,
        locations: &[(41, 1)],
    },
    Leader {
        id: 157,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 0)],
    },
    Leader {
        id: 303,
        close: 60000,
        ceiling: 65000,
        locations: &[(42, 2)],
    },
    Leader {
        id: 304,
        close: 60000,
        ceiling: 65000,
        locations: &[(42, 2)],
    },
    Leader {
        id: 305,
        close: 50000,
        ceiling: 55000,
        locations: &[(41, 0)],
    },
    Leader {
        id: 308,
        close: 50000,
        ceiling: 55000,
        locations: &[(38, 0), (39, 4), (45, 2)],
    },
    Leader {
        id: 309,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 3), (40, 4), (43, 0)],
    },
    Leader {
        id: 310,
        close: 50000,
        ceiling: 55000,
        locations: &[(39, 2), (45, 0), (92, 0), (94, 1)],
    },
    Leader {
        id: 311,
        close: 50000,
        ceiling: 55000,
        locations: &[(17, 1), (70, 1)],
    },
    Leader {
        id: 313,
        close: 40000,
        ceiling: 50000,
        locations: &[(17, 1), (70, 1)],
    },
    Leader {
        id: 318,
        close: 30000,
        ceiling: 40000,
        locations: &[(40, 1), (40, 6)],
    },
    Leader {
        id: 331,
        close: 40000,
        ceiling: 50000,
        locations: &[(22, 3), (30, 1), (40, 3), (40, 4)],
    },
    Leader {
        id: 332,
        close: 30000,
        ceiling: 40000,
        locations: &[(20, 1)],
    },
    Leader {
        id: 333,
        close: 30000,
        ceiling: 40000,
        locations: &[(18, 3)],
    },
    Leader {
        id: 334,
        close: 30000,
        ceiling: 40000,
        locations: &[(18, 3)],
    },
    Leader {
        id: 335,
        close: 40000,
        ceiling: 50000,
        locations: &[(20, 2)],
    },
    Leader {
        id: 336,
        close: 50000,
        ceiling: 55000,
        locations: &[(6, 2), (6, 3), (20, 2), (77, 0), (78, 0), (79, 1)],
    },
    Leader {
        id: 338,
        close: 30000,
        ceiling: 40000,
        locations: &[(6, 3), (20, 1)],
    },
    Leader {
        id: 342,
        close: 50000,
        ceiling: 55000,
        locations: &[(22, 1)],
    },
    Leader {
        id: 344,
        close: 50000,
        ceiling: 55000,
        locations: &[(6, 0), (6, 2), (22, 1)],
    },
    Leader {
        id: 345,
        close: 50000,
        ceiling: 55000,
        locations: &[(6, 2), (6, 3), (22, 1), (77, 0), (78, 0), (79, 1)],
    },
    Leader {
        id: 346,
        close: 60000,
        ceiling: 65000,
        locations: &[(6, 2), (6, 3), (22, 1), (30, 1), (77, 0), (78, 0), (79, 1)],
    },
    Leader {
        id: 347,
        close: 40000,
        ceiling: 50000,
        locations: &[(22, 3)],
    },
    Leader {
        id: 348,
        close: 30000,
        ceiling: 40000,
        locations: &[(22, 3), (30, 1)],
    },
    Leader {
        id: 349,
        close: 40000,
        ceiling: 50000,
        locations: &[(22, 4), (30, 1)],
    },
    Leader {
        id: 352,
        close: 50000,
        ceiling: 55000,
        locations: &[(22, 4)],
    },
    Leader {
        id: 353,
        close: 30000,
        ceiling: 40000,
        locations: &[(22, 4)],
    },
    Leader {
        id: 357,
        close: 60000,
        ceiling: 65000,
        locations: &[(39, 1), (40, 3)],
    },
    Leader {
        id: 384,
        close: 40000,
        ceiling: 45000,
        locations: &[(40, 0), (40, 3), (42, 0)],
    },
    Leader {
        id: 385,
        close: 20000,
        ceiling: 40000,
        locations: &[(42, 0)],
    },
    Leader {
        id: 444,
        close: 30000,
        ceiling: 40000,
        locations: &[(39, 3), (45, 1)],
    },
    Leader {
        id: 469,
        close: 50000,
        ceiling: 55000,
        locations: &[(31, 1), (60, 1), (63, 0)],
    },
    Leader {
        id: 470,
        close: 40000,
        ceiling: 50000,
        locations: &[(31, 1)],
    },
    Leader {
        id: 471,
        close: 30000,
        ceiling: 40000,
        locations: &[(31, 1), (54, 0), (54, 1), (60, 1), (63, 0)],
    },
    Leader {
        id: 472,
        close: 50000,
        ceiling: 55000,
        locations: &[(31, 1), (54, 0), (54, 1), (60, 1), (63, 0)],
    },
    Leader {
        id: 473,
        close: 60000,
        ceiling: 65000,
        locations: &[(31, 1)],
    },
    Leader {
        id: 481,
        close: 40000,
        ceiling: 50000,
        locations: &[(20, 1)],
    },
    Leader {
        id: 486,
        close: 40000,
        ceiling: 50000,
        locations: &[(35, 0)],
    },
    Leader {
        id: 564,
        close: 45000,
        ceiling: 55000,
        locations: &[(39, 4), (40, 3), (45, 2)],
    },
    Leader {
        id: 599,
        close: 40000,
        ceiling: 60000,
        locations: &[(39, 4)],
    },
    Leader {
        id: 605,
        close: 30000,
        ceiling: 50000,
        locations: &[(54, 0), (54, 1)],
    },
    Leader {
        id: 609,
        close: 40000,
        ceiling: 55000,
        locations: &[(54, 0), (54, 1)],
    },
    Leader {
        id: 610,
        close: 35000,
        ceiling: 50000,
        locations: &[(54, 0), (54, 1)],
    },
    Leader {
        id: 611,
        close: 50000,
        ceiling: 55000,
        locations: &[(54, 0), (54, 1)],
    },
    Leader {
        id: 8000,
        close: 30000,
        ceiling: 50000,
        locations: &[(54, 1), (60, 1), (63, 0), (68, 1)],
    },
    Leader {
        id: 100000051,
        close: 20000,
        ceiling: 70000,
        locations: &[(60, 1)],
    },
    Leader {
        id: 100000052,
        close: 25000,
        ceiling: 60000,
        locations: &[(60, 1)],
    },
    Leader {
        id: 100000179,
        close: 20000,
        ceiling: 40000,
        locations: &[(60, 1), (63, 0), (67, 1), (68, 1)],
    },
    Leader {
        id: 100000180,
        close: 30000,
        ceiling: 55000,
        locations: &[(31, 1), (60, 1), (63, 0), (67, 2), (68, 1)],
    },
    Leader {
        id: 100000181,
        close: 35000,
        ceiling: 70000,
        locations: &[(63, 0), (67, 1), (68, 1)],
    },
    Leader {
        id: 100000299,
        close: 35000,
        ceiling: 70000,
        locations: &[(6, 0)],
    },
    Leader {
        id: 100000301,
        close: 35000,
        ceiling: 70000,
        locations: &[(6, 0), (78, 0)],
    },
    Leader {
        id: 100000302,
        close: 35000,
        ceiling: 70000,
        locations: &[(6, 3)],
    },
    Leader {
        id: 100000303,
        close: 35000,
        ceiling: 70000,
        locations: &[(6, 2)],
    },
    Leader {
        id: 100000310,
        close: 45000,
        ceiling: 65000,
        locations: &[(80, 0), (92, 0)],
    },
    Leader {
        id: 100000326,
        close: 35000,
        ceiling: 60000,
        locations: &[(89, 0)],
    },
    Leader {
        id: 100000327,
        close: 30000,
        ceiling: 50000,
        locations: &[(39, 1), (40, 3), (89, 2), (92, 0), (93, 2)],
    },
    Leader {
        id: 100000328,
        close: 45000,
        ceiling: 70000,
        locations: &[(40, 3), (80, 0), (89, 1), (92, 0), (93, 1), (94, 1)],
    },
    Leader {
        id: 100000329,
        close: 20000,
        ceiling: 40000,
        locations: &[(40, 3), (81, 1), (89, 0)],
    },
    Leader {
        id: 100000368,
        close: 50000,
        ceiling: 70000,
        locations: &[(40, 0), (40, 3), (80, 0)],
    },
    Leader {
        id: 100000534,
        close: 20000,
        ceiling: 40000,
        locations: &[(39, 1), (77, 0), (79, 1)],
    },
    Leader {
        id: 100000606,
        close: 30000,
        ceiling: 50000,
        locations: &[(92, 0), (93, 1), (94, 1)],
    },
    Leader {
        id: 100000636,
        close: 40000,
        ceiling: 70000,
        locations: &[(80, 0), (92, 0), (93, 1), (94, 1)],
    },
    Leader {
        id: 100000671,
        close: 50000,
        ceiling: 70000,
        locations: &[(80, 0), (85, 1)],
    },
    Leader {
        id: 100000805,
        close: 50000,
        ceiling: 70000,
        locations: &[(80, 0)],
    },
];
fn leader(npc: i32) -> Option<&'static Leader> {
    LEADERS
        .binary_search_by_key(&npc, |v| v.id)
        .ok()
        .map(|i| &LEADERS[i])
}

fn int(v: &Value) -> Option<i32> {
    i32::try_from(v.as_i64()?).ok()
}

fn relation(npc: i32, entry: &Value, today: i32) -> Option<Vec<u8>> {
    let ceiling = leader(npc)?.ceiling;
    let (points, day, sent, colors) = if entry.is_null() {
        (0, today, 0, None)
    } else {
        let e = entry.as_object()?;
        (
            int(e.get("points")?)?,
            int(e.get("day")?)?,
            int(e.get("sent")?)?,
            e.get("colors"),
        )
    };
    if !(0..=ceiling).contains(&points) || day < 0 || !(0..=5).contains(&sent) {
        return None;
    }
    let mut out = Vec::with_capacity(18);
    out.extend_from_slice(&(npc as u32).to_le_bytes());
    out.extend_from_slice(&(points as u32).to_le_bytes());
    out.push(if day < today { 0 } else { sent as u8 });
    out.push(0);
    if let Some(colors) = colors.filter(|v| !v.is_null()) {
        let c = colors.as_array()?;
        if c.len() != 4 {
            return None;
        }
        for (slot, value) in c.iter().enumerate() {
            let color = int(value)?;
            if !(0..=47).contains(&color) {
                return None;
            }
            if color != 0 {
                out.extend_from_slice(&[slot as u8, color as u8]);
                out[9] += 1;
            }
        }
    }
    Some(out)
}

pub fn body(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let root = row.state()?;
    let today = crate::journey::service_day(now)?;
    let mut out = vec![0u8];
    if let Some(records) = root.get("npc_favor_cn").and_then(Value::as_object) {
        // serde_json preserve_order retains the stored JSON object insertion
        // order, just as JsonObject's source enumeration does.
        for (key, value) in records {
            let Ok(npc) = key.parse::<i32>() else {
                continue;
            };
            if npc.to_string() != *key {
                continue;
            }
            if let Some(entry) = relation(npc, value, today) {
                out[0] = out[0].checked_add(1).ok_or(StoreError::InvalidRecord)?;
                out.extend_from_slice(&entry);
            }
        }
    }
    Ok(out)
}

use crate::{
    store::{NativeMysqlStore, PreparedSessionCommand},
    town_entry::EntryPacket,
};
use serde_json::json;

pub struct AppearanceResult {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn rejection(
    row: Option<&CharacterRecord>,
    now: i64,
    wrong_phase: bool,
) -> Result<AppearanceResult, StoreError> {
    let mut packets = vec![packet(1, 806, vec![0, 1, 0])];
    let msg = if wrong_phase {
        "请在城镇中赠礼。 未扣除礼物。"
    } else {
        "外观未更改。请确认已达到亲密阶段，并在原窗口重新选择颜色。"
    };
    crate::mailbox_commands::activity(&mut packets, msg, true)?;
    if !wrong_phase && let Some(row) = row {
        packets.push(packet(0, 733, body(row, now)?));
    }
    Ok(AppearanceResult {
        saved: None,
        packets,
    })
}
fn candidate(
    row: &CharacterRecord,
    town: u32,
    area: u32,
    request: &[u8],
    now: i64,
) -> Option<CharacterRecord> {
    if row.level < 20
        || request.len() < 8
        || request[0] != 1
        || !(1..=4).contains(&request[5])
        || request.len() != 6 + 2 * usize::from(request[5])
    {
        return None;
    }
    let npc = i32::from_le_bytes(request[1..5].try_into().ok()?);
    let rule = leader(npc)?;
    // Aliases are not their leader, even at a legitimate shared location.
    if !rule.locations.contains(&(town, area)) {
        return None;
    }
    let mut state = row.state().ok()?;
    let grow = state.get("grow_type").and_then(int).unwrap_or(0) & 15;
    if matches!(npc, 342 | 345 | 346 | 100000310 | 100000368 | 100000671) && row.job == 11
        || npc == 100000636 && matches!(row.job, 4 | 14) && grow == 4
    {
        return None;
    }
    let entry = state
        .get_mut("npc_favor_cn")?
        .as_object_mut()?
        .get_mut(&npc.to_string())?;
    let current = relation(npc, entry, crate::journey::service_day(now).ok()?)?;
    if i32::from_le_bytes(current[4..8].try_into().ok()?) < rule.close {
        return None;
    }
    let mut colors = [0u8; 4];
    for p in current[10..].chunks_exact(2) {
        colors[usize::from(p[0])] = p[1];
    }
    let mut seen = 0u8;
    for p in request[6..].chunks_exact(2) {
        if p[0] >= 4 || p[1] > 47 || seen & (1 << p[0]) != 0 {
            return None;
        }
        seen |= 1 << p[0];
        colors[usize::from(p[0])] = p[1];
    }
    let entry = entry.as_object_mut()?;
    if colors.iter().all(|&c| c == 0) {
        entry.remove("colors");
    } else {
        entry.insert("colors".to_string(), json!(colors));
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Some(next)
}
/// Source ChangeNpcAppearance has one CommitCharacterState, including an
/// identical requested palette. SQL or stale CAS returns null and the
/// handler refreshes the caller's existing (not newly fetched) N733.
pub fn appearance(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    owner: bool,
    phase: &str,
    (town, area): (u32, u32),
    request: &[u8],
    now: i64,
) -> Result<AppearanceResult, StoreError> {
    let Some(row) = row.filter(|_| owner && phase == "Town") else {
        return rejection(row, now, true);
    };
    let Some(next) = candidate(row, town, area, request, now) else {
        return rejection(Some(row), now, false);
    };
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        // Match the exact selected physical row. Existing verified source
        // projection handles switch pruning; do not turn a stale view into
        // a new write or invent a shared-wallet delta.
        if !snapshot.characters.iter().any(|r| r == row) {
            return Err(StoreError::RevisionConflict);
        }
        let next = crate::selection_switch::commit_projection(&snapshot, row, &next, now)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(saved) => {
            let mut ack = vec![1];
            ack.extend_from_slice(request);
            Ok(AppearanceResult {
                saved: Some(saved),
                packets: vec![packet(1, 806, ack)],
            })
        }
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
            rejection(Some(row), now, false)
        }
        Err(e) => Err(e),
    }
}

fn gift_refusal(
    row: Option<&CharacterRecord>,
    now: i64,
    code: u8,
    text: &str,
    refresh: bool,
) -> Result<AppearanceResult, StoreError> {
    let mut packets = vec![packet(1, 806, vec![0, code, 0])];
    crate::mailbox_commands::activity(&mut packets, &format!("{text} 未扣除礼物。"), code == 1)?;
    if refresh && let Some(row) = row {
        packets.push(packet(0, 733, body(row, now)?));
    }
    Ok(AppearanceResult {
        saved: None,
        packets,
    })
}

/// Source universal quest gift 10157249 for the three supported ordinary
/// owners with no favorability or use-favor-item account challenge. Only
/// canonical untimed gift inventory is supported; other item/owner or
/// account challenge producers stay undispatched, not a fabricated success.
pub fn gift(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    owner: bool,
    phase: &str,
    (town, area): (u32, u32),
    request: &[u8],
    now: i64,
) -> Result<Option<AppearanceResult>, StoreError> {
    let Some(row) = row.filter(|_| owner && phase == "Town") else {
        return gift_refusal(row, now, 1, "请在城镇中赠礼。", false).map(Some);
    };
    if request.len() != 8 || request[0] != 2 || request[5] != 0 {
        return gift_refusal(Some(row), now, 1, "赠礼栏位不正确。", false).map(Some);
    }
    let npc = i32::from_le_bytes(request[1..5].try_into().expect("checked request"));
    if !matches!(npc, 1 | 2 | 308) {
        return Ok(None);
    }
    let rule = leader(npc).ok_or(StoreError::InvalidRecord)?;
    let fail = |code, text| gift_refusal(Some(row), now, code, text, true).map(Some);
    if !rule.locations.contains(&(town, area)) {
        return fail(1, "请在对应的城镇与收礼人交谈。");
    }
    if row.level < 20 {
        return fail(1, "角色需达到 Lv.20，且符合这位 NPC 的职业条件。");
    }
    const STALE: &str = "角色或背包已更改，请重新打开赠礼窗口。";
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(s) => s,
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => return fail(1, STALE),
        Err(e) => return Err(e),
    };
    if !snapshot.characters.iter().any(|r| r == row) {
        return fail(1, STALE);
    }
    let mut state = row.state()?;
    let original = state.clone();
    let today = crate::journey::service_day(now)?;
    // Source's missing/null object and absent relationship default to zero.
    if state.get("npc_favor_cn").is_none_or(Value::is_null) {
        state["npc_favor_cn"] = json!({});
    }
    let Some(relations) = state["npc_favor_cn"].as_object_mut() else {
        return fail(1, STALE);
    };
    let entry = relations.get(&npc.to_string()).unwrap_or(&Value::Null);
    let Some(current) = relation(npc, entry, today) else {
        return fail(1, STALE);
    };
    let points = i32::from_le_bytes(current[4..8].try_into().expect("points"));
    let sent = current[8];
    if sent >= 5 {
        return fail(102, "今天已向这位 NPC 赠礼 5 次，早上 6 点恢复次数。");
    }
    let slot = i32::from(u16::from_le_bytes(request[6..8].try_into().expect("slot")));
    let Ok(mut bag) = crate::inventory::rows(&original) else {
        return fail(1, STALE);
    };
    if bag.iter().filter(|i| i.0 == slot).count() != 1 {
        return fail(1, STALE);
    }
    let at = bag.iter().position(|i| i.0 == slot).expect("one slot");
    let (_, item, held) = bag[at];
    if item != 10157249 {
        return Ok(None);
    }
    if !(177..=208 + crate::tutorial_flags::expansion(&original)).contains(&slot)
        || crate::tutorial_flags::locked(&original, slot)
    {
        return fail(1, "请核对所选礼物的栏位和道具锁。");
    }
    if points == rule.ceiling {
        return fail(1, "好感度已经达到上限。");
    }
    // No hidden expiry, lesson tool, period-stamping or shared-material
    // rewrites may be lost in this deliberately ordinary quest-gift path.
    // All existing rows must be the original untimed quest gift.
    if bag.iter().any(|i| i.1 != 10157249)
        || json!(bag) != original["inventory"]
        || [
            "expert_job",
            "adventure_item_expiry",
            "spirit_stone_inventory_week",
            "raid_ticket_inventory_week",
            "pc_room_inventory_day",
            "special_item_inventory_week",
            "monday_shop_inventory_week",
            "cash_item_inventory_month",
        ]
        .iter()
        .any(|k| original.get(*k).is_some_and(|v| !v.is_null()))
    {
        return Ok(None);
    }
    if crate::inventory::runtime_row(&snapshot, row, now)?.state()?["inventory"] != json!(bag) {
        return Ok(None);
    }
    let Some(account) = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&row.account_id))
    else {
        return Ok(None);
    };
    // Source CommitTeamAndCharacter stages AdventureData then compares
    // character and account together. Restrict to an already-normalized
    // admitted account (no period rollover or pending income fact).
    if crate::adventure_account::normalized_account(Some(account), now)? != *account {
        return Ok(None);
    }
    let delta = 100.min(rule.ceiling - points);
    if held == 1 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &original, slot, false, now) {
            return fail(1, STALE);
        }
    } else {
        bag[at].2 -= 1;
    }
    bag.sort_by_key(|i| i.0);
    state["inventory"] = json!(bag);
    let entry = state["npc_favor_cn"]
        .as_object_mut()
        .expect("validated object")
        .entry(npc.to_string())
        .or_insert(Value::Null);
    if entry.is_null() {
        *entry = json!({});
    }
    entry["points"] = json!(points + delta);
    entry["day"] = json!(today);
    entry["sent"] = json!(sent + 1);
    if crate::inventory::rows_at(&state, now)? != bag {
        return Ok(None);
    }
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    let candidate = crate::selection_switch::commit_projection(&snapshot, row, &candidate, now)?;
    let mut ack = vec![1, 2];
    ack.extend_from_slice(&(npc as u32).to_le_bytes());
    ack.extend_from_slice(&(delta as u16).to_le_bytes());
    ack.extend_from_slice(&((points + delta) as u32).to_le_bytes());
    ack.push(sent + 1);
    let mut packets = vec![
        packet(1, 806, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(
                &candidate.state()?,
                slot,
                if held == 1 { i64::from(u32::MAX) } else { item },
                held - 1,
                0,
            )?,
        ),
    ];
    if !crate::quests::accepted_ids(&candidate.state()?)?.is_empty() {
        let view = crate::inventory::runtime_row(&snapshot, &candidate, now)?;
        let progress = crate::quest_progress::NativeQuestProgressView::new(
            &view,
            crate::quests::NativeQuestCatalog::pinned()?,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            now,
        )?;
        packets.push(packet(0, 561, progress.active561()?));
    }
    crate::mailbox_commands::activity(
        &mut packets,
        &format!(
            "已赠送 1 个物品，好感度 +{delta}，当前 {}。今日已送 {}/5 次。",
            points + delta,
            sent + 1
        ),
        false,
    )?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &candidate) {
        Ok(saved) => Ok(Some(AppearanceResult {
            saved: Some(saved),
            packets,
        })),
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => fail(1, STALE),
        Err(e) => Err(e),
    }
}

/// All direct C806 sends use the same ordered boundary after the durable
/// character has been adopted by the host. A transport error stops the
/// suffix without rolling back a committed gift or replacing its charge.
pub fn publish(
    packets: &[EntryPacket],
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for p in packets {
        send(p)?;
    }
    Ok(())
}
