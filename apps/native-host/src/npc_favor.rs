//! Read-only original N733 complete character relationship projection.
//! Source NpcFavorCN.Pvf.cs Leaders and CharStore.NpcFavor.cs NpcRelationships,
//! pinned C# 68d38fbd5e2a26e6cbef6a500325a27299ddac1f.
//! No gift, color mutation, or account challenge credit is authorized here.
use crate::store::{CharacterRecord, StoreError};
use serde_json::Value;

// Original leaders only: shared location aliases do not own separate records.
const CEILINGS: &[(i32, i32)] = &[
    (1, 40000),
    (2, 40000),
    (3, 40000),
    (4, 40000),
    (5, 40000),
    (6, 40000),
    (7, 40000),
    (9, 40000),
    (11, 50000),
    (12, 40000),
    (17, 40000),
    (18, 50000),
    (19, 40000),
    (26, 40000),
    (27, 50000),
    (28, 50000),
    (29, 40000),
    (30, 40000),
    (36, 40000),
    (39, 40000),
    (41, 40000),
    (45, 40000),
    (57, 40000),
    (58, 50000),
    (59, 55000),
    (60, 40000),
    (64, 40000),
    (65, 40000),
    (66, 40000),
    (72, 40000),
    (76, 50000),
    (77, 40000),
    (78, 110000),
    (79, 40000),
    (123, 40000),
    (124, 40000),
    (125, 65000),
    (126, 50000),
    (133, 65000),
    (144, 40000),
    (146, 40000),
    (149, 40000),
    (150, 40000),
    (155, 55000),
    (157, 40000),
    (303, 65000),
    (304, 65000),
    (305, 55000),
    (308, 55000),
    (309, 40000),
    (310, 55000),
    (311, 55000),
    (313, 50000),
    (318, 40000),
    (331, 50000),
    (332, 40000),
    (333, 40000),
    (334, 40000),
    (335, 50000),
    (336, 55000),
    (338, 40000),
    (342, 55000),
    (344, 55000),
    (345, 55000),
    (346, 65000),
    (347, 50000),
    (348, 40000),
    (349, 50000),
    (352, 55000),
    (353, 40000),
    (357, 65000),
    (384, 45000),
    (385, 40000),
    (444, 40000),
    (469, 55000),
    (470, 50000),
    (471, 40000),
    (472, 55000),
    (473, 65000),
    (481, 50000),
    (486, 50000),
    (564, 55000),
    (599, 60000),
    (605, 50000),
    (609, 55000),
    (610, 50000),
    (611, 55000),
    (8000, 50000),
    (100000051, 70000),
    (100000052, 60000),
    (100000179, 40000),
    (100000180, 55000),
    (100000181, 70000),
    (100000299, 70000),
    (100000301, 70000),
    (100000302, 70000),
    (100000303, 70000),
    (100000310, 65000),
    (100000326, 60000),
    (100000327, 50000),
    (100000328, 70000),
    (100000329, 40000),
    (100000368, 70000),
    (100000534, 40000),
    (100000606, 50000),
    (100000636, 70000),
    (100000671, 70000),
    (100000805, 70000),
];

fn int(v: &Value) -> Option<i32> {
    i32::try_from(v.as_i64()?).ok()
}

fn relation(npc: i32, entry: &Value, today: i32) -> Option<Vec<u8>> {
    let ceiling = CEILINGS[CEILINGS.binary_search_by_key(&npc, |(id, _)| *id).ok()?].1;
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
