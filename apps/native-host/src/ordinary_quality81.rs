//! Exact source #495 owned ordinary 31001 and one existing paid tool15.
//! No acquisition, generic adjustment catalog, event or extra asset effect.
use crate::{
    craft::CraftState,
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde_json::{Value, json};
const GEAR: u32 = 31001;
const TOOL: u32 = 15;
struct Request {
    target: u16,
    material: u16,
}
fn request(body: &[u8]) -> Option<Request> {
    if body.len() != 10 || u32::from_le_bytes(body[2..6].try_into().ok()?) != GEAR {
        return None;
    }
    let target = u16::from_le_bytes(body[..2].try_into().ok()?);
    let material = u16::try_from(u32::from_le_bytes(body[6..10].try_into().ok()?)).ok()?;
    ((9..=40).contains(&target)
        && ((3..=8).contains(&material) || (65..=96).contains(&material))
        && target != material)
        .then_some(Request { target, material })
}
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
fn denied() -> Outcome {
    Outcome {
        saved: None,
        packets: vec![packet(1, 81, vec![0, 19, 0])],
    }
}

// Original GetInventory empties on overflow; WriteReceivedItems requires
// unique slots and WithInventory emits sorted triples. No hidden sibling.
fn canonical_inventory(state: &Value, now: i64) -> bool {
    let Some(rows) = state["inventory"].as_array() else {
        return false;
    };
    let mut canonical = Vec::with_capacity(rows.len());
    let mut last = 0;
    for raw in rows {
        let Some(r) = raw.as_array().filter(|r| r.len() == 3) else {
            return false;
        };
        let Some(slot) = r[0].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            return false;
        };
        let Some(item) = r[1]
            .as_i64()
            .filter(|n| *n > 0 && *n <= i64::from(u32::MAX))
        else {
            return false;
        };
        let Some(count) = r[2]
            .as_i64()
            .filter(|n| *n > 0 && *n <= i64::from(i32::MAX))
        else {
            return false;
        };
        if !(slot == 1 && item == 1 || matches!(slot,3..=8|9..=40|65..=96|121..=152))
            || slot <= last
            || SharedMaterialKind::ALL
                .iter()
                .any(|kind| i64::from(kind.item()) == item)
        {
            return false;
        }
        last = slot;
        canonical.push((slot, item, count));
    }
    crate::period_inventory::effective_inventory(state, now) == canonical
        && crate::inventory::rows_at(state, now).is_ok_and(|rows| rows == canonical)
}
fn canonical_position_metadata(state: &Value) -> bool {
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
            s.parse::<i32>()
                .ok()
                .is_none_or(|n| n < 0 || s != &n.to_string() || (363..=374).contains(&n))
        }) {
            return false;
        }
    }
    true
}
fn quality(random: &mut impl LootRandom) -> Result<u32, StoreError> {
    // fd72 Quality15 Kind0: RandomNumberGenerator.GetInt32(101).
    // equipment-adjustments.json deb935625f826763dc43afc0d6f159b835682735
    let n = random.draw(DrawKind::NextMax, 0, 101)?;
    if !(0..=100).contains(&n) {
        return Err(invalid());
    }
    Ok(if n == 100 {
        999_999_998
    } else {
        999_999_893 + n as u32
    })
}
struct Plan {
    row: CharacterRecord,
    packets: Vec<EntryPacket>,
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    r: Request,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    if row.job != 2
        || row.level != 1
        || row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|v| v == row)
        || crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id)
        || crate::ordinary_armor_catalog::lookup(i64::from(GEAR)).is_none_or(|v| v.internal != 11)
        || crate::repair_catalog::max_durability(GEAR)? != 45
        || crate::repair_catalog::max_durability(TOOL)? != 0
        || crate::period_inventory::voucher_days(i64::from(TOOL)) != 0
        || crate::period_inventory::classify(i64::from(TOOL)) != 0
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    if state["grow_type"].as_i64() != Some(1)
        || state
            .get("inventory_expansion_stage")
            .is_some_and(|v| !v.is_null() && v.as_i64() != Some(0))
        || !canonical_inventory(&state, now)
        || !canonical_position_metadata(&state)
    {
        return Ok(None);
    }
    let target = i32::from(r.target);
    let material = i32::from(r.material);
    if !crate::personal_cargo_sort::exact_triple(&state, false, (target, i64::from(GEAR), 1))
        || !crate::personal_cargo_sort::exact_triple(&state, false, (material, i64::from(TOOL), 1))
        || state["inventory"].as_array().is_none_or(|rows| {
            rows.iter()
                .filter(|v| v[1].as_u64() == Some(u64::from(TOOL)))
                .count()
                != 1
                || rows
                    .iter()
                    .filter(|v| v[1].as_u64() == Some(u64::from(GEAR)))
                    .count()
                    != 1
        })
        || crate::tutorial_flags::locked(&state, target)
        || crate::tutorial_flags::locked(&state, material)
        || !crate::main_bag_moves::gear_positions_known(&state, &[target, material])
    {
        return Ok(None);
    }
    let target_key = r.target.to_string();
    let material_key = r.material.to_string();
    for field in [
        "unsealed",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if state[field].get(&target_key).is_some() || state[field].get(&material_key).is_some() {
            return Ok(None);
        }
    }
    // Exact original initially held 31001 has durability45 and no craft
    // record. Existing other gear/craft records are outside this operation.
    if state["durability"].get(&target_key).and_then(Value::as_i64) != Some(45)
        || state["durability"].get(&material_key).is_some()
    {
        return Ok(None);
    }
    let pool = &snapshot.globals["AccountFixedMaterials"][&row.account_id];
    if pool["Version"].as_i64() != Some(1)
        || pool["Revision"].as_i64().is_none_or(|n| n < 0)
        || pool["Counts"]
            .as_array()
            .is_none_or(|counts| counts.len() != 12 || counts.iter().any(|v| v.as_i64() != Some(0)))
    {
        return Ok(None);
    }
    crate::selection_switch::commit_view(snapshot, row)?;
    let bag = state
        .get_mut("inventory")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?;
    let Some(index) = bag.iter().position(|v| v == &json!([r.material, TOOL, 1])) else {
        return Ok(None);
    };
    bag.remove(index);
    // No unrelated stale switch pruning, including before drawing.
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    if crate::selection_switch::commit_projection(snapshot, row, &candidate, now)? != candidate {
        return Ok(None);
    }
    crate::craft::NativeCraftView::read(&state)?;
    let value = quality(random)?;
    let craft = serde_json::to_value(CraftState {
        item: i64::from(GEAR),
        quality: value,
        ..CraftState::default()
    })
    .map_err(|_| invalid())?;
    if state.get("equipment_craft").is_none_or(Value::is_null) {
        state["equipment_craft"] = json!({});
    }
    state["equipment_craft"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(target_key, craft);
    candidate.state_json = state.to_string();
    if crate::selection_switch::commit_projection(snapshot, row, &candidate, now)? != candidate {
        return Ok(None);
    }
    let mut ack = vec![1];
    ack.extend(r.material.to_le_bytes());
    ack.extend(0u32.to_le_bytes());
    ack.extend(2u16.to_le_bytes());
    let mut deltas = vec![
        (
            r.target,
            crate::ordinary3_pickup::item_update(&state, target, i64::from(GEAR), 1, 45)?,
        ),
        (
            r.material,
            crate::ordinary3_pickup::item_update(&state, material, i64::from(u32::MAX), 0, 0)?,
        ),
    ];
    deltas.sort_by_key(|x| x.0);
    let mut packets = vec![packet(1, 81, ack)];
    packets.extend(deltas.into_iter().map(|(_, body)| packet(0, 14, body)));
    Ok(Some(Plan {
        row: candidate,
        packets,
    }))
}
pub(crate) struct Context {
    pub(crate) current: bool,
    pub(crate) original_town: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| c.current && c.original_town) else {
        return Ok(denied());
    };
    let Some(request) = request(body) else {
        return Ok(denied());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == selected.id && v.account_id == selected.account_id)
    else {
        return Ok(denied());
    };
    if !(selected == physical
        || crate::selection_switch::source_selected_physical(&snapshot, selected)
            .ok()
            .as_ref()
            == Some(physical))
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(denied());
    }
    let planned = match plan(&snapshot, physical, request, c.now, &mut TrustedLootRandom) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(denied()),
        Err(e) => return Err(e),
    };
    // One existing source character CAS for exact held tool destruction
    // plus existing gear's quality. No Cera change or grant API.
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &planned.row) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(denied());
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
            panic!("malformed source must reject before draw")
        }
    }
    struct Fixed(i64);
    impl LootRandom for Fixed {
        fn draw(&mut self, k: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((k.name(), min, max), ("NextMax", 0, 101));
            Ok(self.0)
        }
    }
    #[test]
    #[ignore = "actual #495 paid source pre-C81 row, detached malformed checks only"]
    fn source_owned_quality81_guards() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ARAD_BOX_SHOP_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        assert_eq!(source["OrdinaryQuality81"], true);
        assert_eq!(source["ControlledPriorGear"], true);
        assert_eq!(source["ControlledPriorBalance"], true);
        let case = source["Steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["Name"] == "quality-confirm")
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
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let r = request(&body).unwrap();
        let actual = row.state().unwrap();
        assert!(canonical_inventory(&actual, now) && canonical_position_metadata(&actual));
        let snapshot = |row: &CharacterRecord| NativeAccountSnapshot {
            revision: before["Revision"].as_i64().unwrap(),
            globals: globals.clone(),
            account: account.clone(),
            characters: vec![row.clone()],
        };
        for (roll, expected) in [(0, 999_999_893u32), (99, 999_999_992), (100, 999_999_998)] {
            let p = plan(
                &snapshot(&row),
                &row,
                request(&body).unwrap(),
                now,
                &mut Fixed(roll),
            )
            .unwrap()
            .unwrap();
            assert_eq!(
                p.row.state().unwrap()["equipment_craft"][r.target.to_string()]["Quality"],
                expected
            );
            assert_eq!(row.state().unwrap(), actual);
        }
        assert!(quality(&mut Fixed(-1)).is_err());
        assert!(quality(&mut Fixed(101)).is_err());
        let mut negatives = Vec::new();
        for sibling in [
            json!([2147483648u64, 1110, 1]),
            json!([65, 9223372036854775808u64, 1]),
            json!([65, 1110, 9223372036854775808u64]),
            json!([65, 1110, 0]),
            json!([65, 1110, 1, 0]),
            json!([65, "1110", 1]),
            json!([367, 3037, 1]),
        ] {
            let mut s = actual.clone();
            s["inventory"].as_array_mut().unwrap().push(sibling);
            negatives.push(s);
        }
        let mut s = actual.clone();
        s["inventory"]
            .as_array_mut()
            .unwrap()
            .extend([json!([65, 1110, 1]), json!([65, 1111, 1])]);
        negatives.push(s);
        let mut s = actual.clone();
        s["inventory"]
            .as_array_mut()
            .unwrap()
            .extend([json!([66, 1111, 1]), json!([65, 1110, 1])]);
        negatives.push(s);
        for (map, key, v) in [
            ("durability", format!("0{}", r.target), json!(45)),
            ("unsealed", format!("+{}", r.target), json!({"count":1})),
            (
                "equipment_craft",
                format!(" {} ", r.target),
                json!({"Item":GEAR}),
            ),
            ("change_ability", "0367".into(), json!([3037, 0])),
            ("equipment_lock", r.target.to_string(), json!(true)),
            ("sort_lock", r.material.to_string(), json!(true)),
            ("adventure_item_expiry", r.material.to_string(), json!(1)),
            (
                "equipment_craft",
                r.target.to_string(),
                json!({"Item":GEAR,"Quality":1}),
            ),
            ("durability", r.target.to_string(), json!(44)),
        ] {
            let mut s = actual.clone();
            if !s[map].is_object() {
                s[map] = json!({});
            }
            s[map][key] = v;
            negatives.push(s);
        }
        let mut s = actual.clone();
        s["inventory"]
            .as_array_mut()
            .unwrap()
            .retain(|v| v[1] != TOOL);
        negatives.push(s);
        let mut s = actual.clone();
        let stale_slot = if r.target == 10 { 11 } else { 10 };
        s["skill_switch_cn"] = json!({"Skill":0,"Parts":[{"Target":11,"List":0,"Slot":stale_slot,"Item":12345,"Mark":0,"Period":0,"Ability":0}]});
        negatives.push(s);
        assert_eq!(negatives.len(), 20);
        for s in negatives {
            let mut m = row.clone();
            m.state_json = s.to_string();
            let baseline = snapshot(&m);
            assert!(matches!(
                plan(&baseline, &m, request(&body).unwrap(), now, &mut NoDraw),
                Ok(None) | Err(StoreError::InvalidRecord)
            ));
            assert_eq!(baseline.characters[0], m);
            assert_eq!(baseline.globals, globals);
        }
        println!(
            "QUALITY81_GUARDS_PASS actual-paid=1 source-draw-bounds=5 malformed=20 malformed-candidates=0 writes=0"
        );
    }
}
