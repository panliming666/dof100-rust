//! Draft R025 exact #511 owned ordinary permanent grade-one avatar. This file
//! is not registered in lib/game until the actual native paid C64 prerequisite
//! is verified. No other avatar grade, activity, title or currency mutation.
use crate::{
    avatar_disjoint_grade_one_catalog::{
        Catalog, DRAW_COUNT, OUTER_WEIGHT, POOL_COUNT, ordinary_material,
    },
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde_json::{Value, json};

const ITEM: u32 = 39000;
const SLOT: u16 = 0;
const FIRST: i32 = 289;
const LAST: i32 = 292;
const BAD_TOWN: &str = "请回到城镇重新打开装扮分解窗口。";
const BAD_TARGET: &str = "请从装扮栏重新选择一件未穿戴的永久装扮。";
const SAVE_FAILED: &str = "物品已变化或保存没有完成，请重新打开窗口。";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) struct Outcome {
    pub(crate) saved: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn deny(current: bool, error: &str) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 202, vec![0, 1, 0])];
    if current {
        let text = format!("装扮已保留。{error}");
        crate::ordinary3_entry::feedback(&mut packets, &text)?;
    }
    Ok(Outcome {
        saved: None,
        packets,
    })
}
fn request(body: &[u8]) -> bool {
    body.len() == 6
        && u16::from_le_bytes([body[0], body[1]]) == SLOT
        && u32::from_le_bytes(body[2..6].try_into().expect("validated length")) == ITEM
}
fn ordinary_owned_row(state: &Value, now: i64) -> bool {
    let Some(avatars) = state["avatar_inventory"]
        .as_array()
        .filter(|a| a.len() == 1)
    else {
        return false;
    };
    let Some(row) = avatars[0].as_array().filter(|v| v.len() == 6) else {
        return false;
    };
    row[0].as_u64() == Some(u64::from(SLOT))
        && row[1].as_u64() == Some(u64::from(ITEM))
        && row[2].as_i64() == Some(3)
        && row[3].as_i64().is_some_and(|ts| ts > 0 && ts <= now)
        && row[4].as_i64() == Some(1)
        && row[5].as_i64() == Some(0)
        && state
            .get("worn_avatars")
            .is_none_or(|v| v.as_array().is_some_and(|a| a.is_empty()))
        && state
            .get("avatar_expansion_stage")
            .is_none_or(|v| v.as_i64() == Some(0))
        && [
            "avatar_locks",
            "avatar_dyes",
            "avatar_emblems",
            "avatar_sockets",
        ]
        .iter()
        .all(|k| state.get(*k).is_none_or(Value::is_null))
        && crate::avatar_inventory::extra_slots(state) == 0
}
fn canonical_inventory(state: &Value, now: i64, catalog: &Catalog) -> bool {
    let Some(rows) = state["inventory"].as_array() else {
        return false;
    };
    let mut last = 0;
    let mut canonical = Vec::new();
    for raw in rows {
        let Some(row) = raw.as_array().filter(|v| v.len() == 3) else {
            return false;
        };
        let Some(slot) = row[0].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            return false;
        };
        let Some(item) = row[1]
            .as_i64()
            .filter(|v| *v > 0 && *v <= i64::from(u32::MAX))
        else {
            return false;
        };
        let Some(count) = row[2]
            .as_i64()
            .filter(|v| *v > 0 && *v <= i64::from(i32::MAX))
        else {
            return false;
        };
        // Original verified ordinary fixture has no existing emblem holdings.
        // A full source-compatible canonical ordinary bag is conserved.
        if !(slot == 1 && item == 1 || matches!(slot,3..=8|9..=40|65..=96|121..=152))
            || slot <= last
            || SharedMaterialKind::ALL
                .iter()
                .any(|kind| i64::from(kind.item()) == item)
            || catalog
                .ordered_rows()
                .iter()
                .any(|v| i64::from(v.item) == item)
        {
            return false;
        }
        last = slot;
        canonical.push((slot, item, count));
    }
    crate::period_inventory::effective_inventory(state, now) == canonical
        && crate::inventory::rows_at(state, now).is_ok_and(|v| v == canonical)
}
fn clean_destination_slots(state: &Value) -> bool {
    let destinations = [289, 290, 291, 292];
    if !crate::main_bag_moves::gear_positions_known(state, &destinations)
        || destinations
            .iter()
            .any(|s| crate::tutorial_flags::locked(state, *s))
    {
        return false;
    }
    for key in [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        let Some(v) = state.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = v.as_object() else {
            return false;
        };
        if map.keys().any(|s| {
            s.parse::<i32>().ok().is_none_or(|n| {
                n < 0
                    || s != &n.to_string()
                    || (363..=374).contains(&n)
                    || destinations.contains(&n)
            })
        }) {
            return false;
        }
    }
    true
}
struct Plan {
    row: CharacterRecord,
    packets: Vec<EntryPacket>,
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    if row.job != 0
        || row.level != 1
        || row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|r| r == row)
        || crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id)
        || ordinary_material(row.job, ITEM)? != Some(0)
    {
        return Ok(None);
    };
    let pool = &snapshot.globals["AccountFixedMaterials"][&row.account_id];
    if pool["Version"].as_i64() != Some(1)
        || pool["Revision"].as_i64().is_none_or(|n| n < 0)
        || pool["Counts"]
            .as_array()
            .is_none_or(|v| v.len() != 12 || v.iter().any(|n| n.as_i64() != Some(0)))
    {
        return Ok(None);
    }
    let catalog = Catalog::pinned()?;
    let mut state = row.state()?;
    let balance = state["cera"]
        .as_i64()
        .filter(|n| (0..=i64::from(i32::MAX)).contains(n));
    if state["grow_type"].as_i64() != Some(0)
        || balance.is_none()
        || snapshot.globals["AccountCera"][&row.account_id].as_i64() != balance
        || state
            .get("inventory_expansion_stage")
            .is_some_and(|v| !v.is_null() && v.as_i64() != Some(0))
        || !ordinary_owned_row(&state, now)
        || !canonical_inventory(&state, now, catalog)
        || !clean_destination_slots(&state)
    {
        return Ok(None);
    }
    crate::selection_switch::commit_view(snapshot, row)?;
    crate::craft::NativeCraftView::read(&state)?;
    state["avatar_inventory"] = json!([]);
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    if crate::selection_switch::commit_projection(snapshot, row, &candidate, now)? != candidate {
        return Ok(None);
    }
    // Each source outer draw selects the sole weight-100 child; its inner
    // draw independently selects one of exactly 40 source grade-two emblems.
    // All four potential destination slots were checked BEFORE any draw.
    let mut gains: Vec<(&crate::avatar_disjoint_grade_one_catalog::EmblemRow, u32)> = Vec::new();
    for _ in 0..DRAW_COUNT {
        let outer = random.draw(DrawKind::NextMax, 0, i64::from(OUTER_WEIGHT))?;
        if !(0..i64::from(OUTER_WEIGHT)).contains(&outer) {
            return Err(invalid());
        }
        let inner = random.draw(DrawKind::NextMax, 0, POOL_COUNT as i64)?;
        let item = usize::try_from(inner)
            .ok()
            .and_then(|i| catalog.row_at(i))
            .ok_or_else(invalid)?;
        if let Some(gain) = gains.iter_mut().find(|(v, _)| v.item == item.item) {
            gain.1 += 1;
        } else {
            gains.push((item, 1));
        }
    }
    if gains.is_empty()
        || gains.len() > DRAW_COUNT
        || gains.iter().map(|(_, n)| *n).sum::<u32>() != DRAW_COUNT as u32
    {
        return Err(invalid());
    }
    let bag = state["inventory"].as_array_mut().ok_or_else(invalid)?;
    let mut ack = vec![1];
    ack.extend(SLOT.to_le_bytes());
    ack.extend((gains.len() as u16).to_le_bytes());
    for (i, (row, count)) in gains.iter().enumerate() {
        let slot = FIRST + i as i32;
        if slot > LAST {
            return Err(invalid());
        };
        bag.push(json!([slot, row.item, count]));
        ack.extend((slot as u16).to_le_bytes());
        ack.extend(row.item.to_le_bytes());
        ack.extend(count.to_le_bytes());
    }
    candidate.state_json = state.to_string();
    if crate::selection_switch::commit_projection(snapshot, row, &candidate, now)? != candidate {
        return Ok(None);
    }
    crate::craft::NativeCraftView::read(&state)?;
    let mut packets = vec![
        packet(1, 202, ack),
        packet(
            0,
            14,
            crate::avatar_inventory::bag_delta(&candidate, SLOT, now)?,
        ),
    ];
    for (i, (row, count)) in gains.iter().enumerate() {
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(
                &state,
                FIRST + i as i32,
                i64::from(row.item),
                i64::from(*count),
                0,
            )?,
        ));
    }
    for (row, count) in &gains {
        let text = format!("装扮分解 · {} ×{} 已存入徽章栏。", row.name, count);
        if gains.len() == 1 {
            crate::ordinary3_entry::feedback(&mut packets, &text)?;
        } else {
            packets.push(packet(
                0,
                488,
                crate::town_entry::activity_body(&text, false)?,
            ));
        }
    }
    if gains.len() > 1 {
        packets.push(packet(
            0,
            488,
            crate::town_entry::activity_body("装扮分解 · 4 枚徽章已入徽章栏。", true)?,
        ));
    }
    Ok(Some(Plan {
        row: candidate,
        packets,
    }))
}
pub(crate) struct Context {
    pub(crate) current: bool,
    pub(crate) original_town: bool,
    pub(crate) activities_closed: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context,
) -> Result<Outcome, StoreError> {
    let Some(selected) =
        selected.filter(|_| context.current && context.original_town && context.activities_closed)
    else {
        return deny(context.current, BAD_TOWN);
    };
    if body.len() != 6 {
        return deny(true, BAD_TOWN);
    }
    if !request(body) {
        return deny(true, BAD_TARGET);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return deny(true, BAD_TARGET);
    };
    if !(selected == physical
        || crate::selection_switch::source_selected_physical(&snapshot, selected)
            .ok()
            .as_ref()
            == Some(physical))
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != context.fixed_revision
    {
        return deny(true, BAD_TARGET);
    }
    let planned = match plan(&snapshot, physical, context.now, &mut TrustedLootRandom) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => return deny(true, BAD_TARGET),
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &planned.row) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return deny(true, SAVE_FAILED);
        }
        Err(e) => return Err(e),
    };
    Ok(Outcome {
        saved: Some(saved),
        packets: planned.packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use base64::{Engine, engine::general_purpose::STANDARD};
    struct NoDraw;
    impl LootRandom for NoDraw {
        fn draw(&mut self, _: DrawKind, _: i64, _: i64) -> Result<i64, StoreError> {
            panic!("invalid source shape drew RNG")
        }
    }
    struct Observations {
        inner: [i64; 4],
        next: usize,
    }
    impl LootRandom for Observations {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            let n = self.next;
            self.next += 1;
            if n % 2 == 0 {
                assert_eq!(max, 100);
                Ok(99)
            } else {
                assert_eq!(max, 40);
                Ok(self.inner[n / 2])
            }
        }
    }
    #[test]
    #[ignore = "actual source #511 paid original pre-C202 role; detached guards and RNG bounds only"]
    fn source_grade_one_disjoint_guards() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_AVATAR_DISJOINT_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        assert_eq!(source["PaidOnly"], false);
        assert_eq!(source["ControlledBalanceOnly"], true);
        assert_eq!(source["PaidOrdinaryAvatar"], true);
        let case = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["Label"] == "disjoint")
            .unwrap();
        let before = &case["Before"];
        let row: CharacterRecord =
            serde_json::from_str(before["Characters"][0].as_str().unwrap()).unwrap();
        let account: AccountRecord =
            serde_json::from_str(before["Accounts"][0].as_str().unwrap()).unwrap();
        assert_eq!(row.account_id, account.id);
        assert_eq!(
            row.account_id,
            std::env::var("CN100_TEST_GAME_OWNER").unwrap()
        );
        let globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
        let now = (case["Now"].as_u64().unwrap() / 1000) as i64;
        assert!(request(
            &STANDARD.decode(case["Body"].as_str().unwrap()).unwrap()
        ));
        let actual = row.state().unwrap();
        let snapshot = |r: &CharacterRecord| NativeAccountSnapshot {
            revision: before["Revision"].as_i64().unwrap(),
            globals: globals.clone(),
            account: account.clone(),
            characters: vec![r.clone()],
        };
        // Test-only observed bounds include both ends of the real inner pool
        // and repeated outcomes. Runtime never permits a caller-selected draw.
        for (inner, distinct) in [([0, 0, 0, 0], 1), ([0, 1, 2, 39], 4), ([0, 39, 0, 39], 2)] {
            let mut draws = Observations { inner, next: 0 };
            let p = plan(&snapshot(&row), &row, now, &mut draws)
                .unwrap()
                .unwrap();
            assert_eq!(draws.next, 8);
            let state = p.row.state().unwrap();
            assert_eq!(state["avatar_inventory"], json!([]));
            let before_bag = actual["inventory"].as_array().unwrap();
            let new = state["inventory"].as_array().unwrap();
            assert_eq!(&new[..before_bag.len()], before_bag);
            assert_eq!(new.len(), before_bag.len() + distinct);
            assert_eq!(
                new[before_bag.len()..]
                    .iter()
                    .map(|v| v[2].as_i64().unwrap())
                    .sum::<i64>(),
                4
            );
            assert_eq!(row.state().unwrap(), actual);
        }
        let mut negatives = Vec::new();
        for (i, value) in [
            (0, json!(1)),
            (1, json!(39001)),
            (2, json!(1)),
            (3, json!(now + 1)),
            (3, json!(-1)),
            (4, json!(2)),
            (5, json!(1)),
        ] {
            let mut s = actual.clone();
            s["avatar_inventory"][0][i] = value;
            negatives.push(s);
        }
        for (key, value) in [
            ("avatar_inventory", json!([])),
            ("avatar_inventory", json!([[0, 39000, 3, now, 1, 0, 0]])),
            (
                "avatar_inventory",
                json!([[0, 39000, 3, now, 1, 0], [0, 39000, 3, now, 1, 0]]),
            ),
            ("avatar_locks", json!({"0":true})),
            ("avatar_dyes", json!({"00":{}})),
            ("avatar_emblems", json!({})),
            ("avatar_sockets", json!([])),
            ("worn_avatars", json!([[0, 39000, 3, now, 0]])),
            ("avatar_expansion_stage", json!(1)),
            ("inventory_expansion_stage", json!(1)),
            ("cera", json!(-1)),
            ("grow_type", json!(1)),
            ("inventory", json!([[289, 17, 1]])),
            ("inventory", json!([[65, 1110, 1], [65, 1111, 1]])),
            ("inventory", json!([[2147483648u64, 1110, 1]])),
            ("inventory", json!([[367, 3037, 1]])),
            ("durability", json!({"0289":1})),
            ("inventory_locks", json!({"289":true})),
            ("equipment_craft", json!({"292":{"Item":1110}})),
            ("change_ability", json!({"+290":[1110,0]})),
            (
                "skill_switch_cn",
                json!({"Skill":0,"Parts":[{"Target":11,"List":0,"Slot":10,"Item":12345,"Mark":0,"Period":0,"Ability":0}]}),
            ),
        ] {
            let mut s = actual.clone();
            s[key] = value;
            negatives.push(s);
        }
        for state in &negatives {
            let mut malformed = row.clone();
            malformed.state_json = state.to_string();
            let unchanged = malformed.clone();
            let result = plan(&snapshot(&malformed), &malformed, now, &mut NoDraw);
            assert!(matches!(result, Ok(None) | Err(StoreError::InvalidRecord)));
            assert_eq!(malformed, unchanged);
        }
        println!(
            "GRADE_ONE_DISJOINT_GUARDS_PASS actual-paid=1 source-draw-partitions=3 malformed={} malformed-candidates=0 writes=0",
            negatives.len()
        );
    }
}
