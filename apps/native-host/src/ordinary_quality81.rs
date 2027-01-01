//! C81. The 86 campaign supports the ordinary quality box on owned gear.
//! Outside that campaign retain the exact #495 paid source fixture.
use crate::ordinary_starter_disassembly::{canonical_inventory, canonical_position_metadata};
use crate::{
    craft::CraftState,
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
const GEAR: u32 = 31001;
const TOOL: u32 = 15;
struct Request {
    target: u16,
    item: u32,
    material: u16,
}
fn request(body: &[u8]) -> Option<Request> {
    if body.len() != 10 {
        return None;
    }
    let target = u16::from_le_bytes(body[..2].try_into().ok()?);
    let item = u32::from_le_bytes(body[2..6].try_into().ok()?);
    let material = u16::try_from(u32::from_le_bytes(body[6..10].try_into().ok()?)).ok()?;
    ((9..=64).contains(&target)
        && ((3..=8).contains(&material) || (65..=120).contains(&material))
        && target != material)
        .then_some(Request {
            target,
            item,
            material,
        })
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
    if r.item != GEAR
        || row.job != 2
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
        || !canonical_inventory(&state, now, false)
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
    receipt(candidate, &state, r, GEAR, TOOL, 0)
}

fn receipt(
    candidate: CharacterRecord,
    state: &Value,
    r: Request,
    gear: u32,
    tool: u32,
    remaining: u32,
) -> Result<Option<Plan>, StoreError> {
    let mut ack = vec![1];
    ack.extend(r.material.to_le_bytes());
    ack.extend(remaining.to_le_bytes());
    ack.extend(2u16.to_le_bytes());
    let mut deltas = [
        (
            r.target,
            crate::ordinary3_pickup::item_update(
                state,
                i32::from(r.target),
                i64::from(gear),
                1,
                crate::repair_catalog::max_durability(gear)?,
            )?,
        ),
        (
            r.material,
            crate::ordinary3_pickup::item_update(
                state,
                i32::from(r.material),
                i64::from(if remaining == 0 { u32::MAX } else { tool }),
                i64::from(remaining),
                0,
            )?,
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

// Match C# EquipmentAdjustments and growth [fixed probability kaleido].
// Starter weapons have new IDs. The starter catalog also covers all 30-day
// armor and accessory choices. Only this rental family allows live GrowthUntil.
fn stage_quality_target(item: i64, tool: u32) -> Result<bool, StoreError> {
    let starter = crate::starter86::wear_rule(item, None);
    let level = if starter.is_some_and(|rule| matches!(rule.internal,11..=16|18..=23)) {
        85
    } else if let Some([11..=16 | 18..=23, level, 9, 64, _]) =
        crate::skill_switch_projection::SkillSwitchCatalog::pinned()?.known_equipment_rule(item)
    {
        level
    } else {
        return Ok(false);
    };
    Ok(match tool {
        TOOL | 897 => true,
        490711025 | 490025786 | 490710318 => {
            (1..=100).contains(&level)
                && !crate::game::item_categories::custody_contains("myth", item as u32)
        }
        490025682 => (1..=100).contains(&level),
        _ => false,
    })
}
fn stage_quality(tool: u32, random: &mut impl LootRandom) -> Result<u32, StoreError> {
    match tool {
        TOOL | 897 => quality(random),
        490711025 | 490025786 | 490710318 => {
            let value = random.draw(DrawKind::NextRange, 80, 100)?;
            if !(80..=99).contains(&value) {
                return Err(invalid());
            }
            Ok(999_999_893 + value as u32)
        }
        490025682 => Ok(999_999_998),
        _ => Err(invalid()),
    }
}
fn story_plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    r: Request,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let target = i32::from(r.target);
    let material = i32::from(r.material);
    let extra = crate::tutorial_flags::expansion(&state);
    if row.level < 1
        || row.account_id != snapshot.account.id
        || !snapshot.characters.contains(row)
        || crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id)
        || !canonical_inventory(&state, now, true)
        || !canonical_position_metadata(&state)
        || state
            .get("inventory_expansion_stage")
            .is_some_and(|v| !v.is_null() && !matches!(v.as_i64(), Some(0..=3)))
        || !(9..=40 + extra).contains(&target)
        || !((3..=8).contains(&material) || (65..=96 + extra).contains(&material))
        || crate::tutorial_flags::locked(&state, target)
        || crate::tutorial_flags::locked(&state, material)
        || !crate::main_bag_moves::gear_positions_known(&state, &[target, material])
    {
        return Ok(None);
    }
    let items = crate::tutorial_flags::inventory(&state, now);
    let Some(&(_, item, _)) = items.iter().find(|t| t.0 == target && t.2 == 1) else {
        return Ok(None);
    };
    let Some((index, &(_, tool, count))) = items.iter().enumerate().find(|(_, t)| t.0 == material)
    else {
        return Ok(None);
    };
    let gear = u32::try_from(item).map_err(|_| invalid())?;
    let tool = u32::try_from(tool).map_err(|_| invalid())?;
    if (r.item != 0 && r.item != gear)
        || !stage_quality_target(item, tool)?
        || crate::period_inventory::classify(item) != 0
        || crate::main_bag_moves::durable_charm(item)
        || !state["adventure_item_expiry"][target.to_string()].is_null()
        || [
            "unsealed",
            "equipment_craft",
            "durability",
            "change_ability",
            "adventure_item_expiry",
        ]
        .iter()
        .any(|f| !state[*f][material.to_string()].is_null())
    {
        return Ok(None);
    }
    crate::selection_switch::commit_view(snapshot, row)?;
    let existing = crate::craft::NativeCraftView::read(&state)?;
    if existing.states.get(&target).is_some_and(|c| {
        c.item != item
            || c.privilege_lease != 0
            || c.growth_until != 0
                && (c.growth_until <= now || crate::starter86::wear_rule(item, None).is_none())
    }) {
        return Ok(None);
    }
    let remaining = u32::try_from(count - 1).map_err(|_| invalid())?;
    let bag = state["inventory"].as_array_mut().ok_or_else(invalid)?;
    if bag.get(index) != Some(&json!([material, tool, count])) {
        return Ok(None);
    }
    if remaining == 0 {
        bag.remove(index);
    } else {
        bag[index][2] = json!(remaining);
    }
    if state["equipment_craft"].is_null() {
        state["equipment_craft"] = json!({});
    }
    let key = target.to_string();
    let value = stage_quality(tool, random)?;
    if existing.states.contains_key(&target) {
        state["equipment_craft"][key]["Quality"] = json!(value);
    } else {
        // No unrelated default fields. In particular, empty Myth or
        // lease fields would turn a transferable item into a special one.
        state["equipment_craft"][key] = json!({"Item":item, "Quality":value});
    }
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    if crate::selection_switch::commit_projection(snapshot, row, &candidate, now)? != candidate {
        return Ok(None);
    }
    receipt(candidate, &state, r, gear, tool, remaining)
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
    let candidate = if crate::campaign86::configured()?.is_some() {
        story_plan(&snapshot, physical, request, c.now, &mut TrustedLootRandom)
    } else {
        plan(&snapshot, physical, request, c.now, &mut TrustedLootRandom)
    };
    let planned = match candidate {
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
    fn fixture(state: Value) -> NativeAccountSnapshot {
        let row = CharacterRecord {
            id: 7,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 86,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        NativeAccountSnapshot {
            revision: 1,
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row],
            globals: json!({"AccountFixedMaterials":{"synthetic":{"Version":1,"Revision":12,"Counts":[3,4,0,0,95,0,0,0,8,0,0,0]}}}),
        }
    }
    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_adjust_rental_ordinary_and_silver_keep_instance() {
        struct Silver;
        impl LootRandom for Silver {
            fn draw(&mut self, k: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
                assert_eq!((k.name(), min, max), ("NextRange", 80, 100));
                Ok(99)
            }
        }
        let now = 1_798_300_800;
        for (slot, gear) in [(22, 498100004), (23, 400230082)] {
            let k = slot.to_string();
            let mut s = fixture(
                json!({"inventory":[[slot,gear,1],[65,15,10026],[74,490711025,3]],
                "equipment_craft":{(k.clone()):{"Item":gear,"Upgrade":10,"Forge":5,"NoDisassembly":true,"NoEpicExchange":true,"GrowthUntil":now+1800}},
                "durability":{(k.clone()):23},"quest_clear_counts":{"22":23,"65":74}}),
            );
            let req = |material| Request {
                item: gear,
                target: slot,
                material,
            };
            let p = story_plan(&s, &s.characters[0], req(74), now, &mut Silver)
                .unwrap()
                .unwrap();
            let state = p.row.state().unwrap();
            assert_eq!(state["equipment_craft"][&k]["Quality"], 999999992);
            assert_eq!(state["inventory"][2], json!([74, 490711025, 2]));
            assert_eq!(&p.packets[2].body[5..9], &490711025u32.to_le_bytes());
            s.characters[0] = p.row;
            let p = story_plan(&s, &s.characters[0], req(65), now, &mut Fixed(100))
                .unwrap()
                .unwrap();
            let state = p.row.state().unwrap();
            assert_eq!(state["inventory"][1], json!([65, 15, 10025]));
            assert_eq!(state["equipment_craft"][&k]["Quality"], 999999998);
            assert_eq!(state["equipment_craft"][&k]["GrowthUntil"], now + 1800);
            assert_eq!(state["equipment_craft"][&k]["Forge"], 5);
            assert_eq!(state["durability"][&k], 23);
            assert!(
                story_plan(&s, &s.characters[0], req(74), now + 1800, &mut NoDraw)
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn c81_stage_repeated_adjustments_use_one_box_and_keep_other_fields() {
        const NOW: i64 = 1_798_300_800;
        let mut s = fixture(
            json!({"inventory":[[10,101030473,1],[11,400080187,1],[65,15,12]],"durability":{"10":23,"11":40},"equipment_craft":{"10":{"Item":101030473,"Quality":5,"Upgrade":7,"Extra":9}},"worn_avatars":[[0,106501054,15,NOW,0]]}),
        );
        let weapon = [10, 0, 73, 154, 5, 6, 65, 0, 0, 0];
        let coat = [11, 0, 59, 189, 216, 23, 65, 0, 0, 0];
        for remaining in (0..12u32).rev() {
            let body = if remaining % 2 == 1 { weapon } else { coat };
            let p = story_plan(
                &s,
                &s.characters[0],
                request(&body).unwrap(),
                NOW,
                &mut Fixed(100),
            )
            .unwrap()
            .unwrap();
            let next = p.row.state().unwrap();
            let craft = &next["equipment_craft"];
            assert_eq!(craft[body[0].to_string()]["Quality"], 999999998);
            assert_eq!(craft["10"]["Upgrade"], 7);
            assert_eq!(craft["10"]["Extra"], 9);
            assert_eq!(next["durability"]["10"], 23);
            assert_eq!(
                next["inventory"].as_array().unwrap().len(),
                if remaining == 0 { 2 } else { 3 }
            );
            if remaining > 0 {
                assert_eq!(next["inventory"][2], json!([65, 15, remaining]));
            }
            assert_eq!(
                p.packets[0].body,
                vec![1, 65, 0, remaining as u8, 0, 0, 0, 2, 0]
            );
            assert_eq!(&p.packets[1].body[9..13], &999999998u32.to_le_bytes());
            assert_eq!(
                &p.packets[2].body[5..9],
                &if remaining == 0 { u32::MAX } else { 15 }.to_le_bytes()
            );
            assert_eq!(&p.packets[2].body[9..13], &remaining.to_le_bytes());
            s.characters[0] = p.row;
        }
        assert!(
            story_plan(
                &s,
                &s.characters[0],
                request(&weapon).unwrap(),
                NOW,
                &mut NoDraw
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    fn c81_stage_rejects_invalid_target_or_tool_before_draw() {
        let body = [10, 0, 73, 154, 5, 6, 65, 0, 0, 0];
        for delta in [
            json!({"inventory":[[10,400080187,1],[65,15,1]]}),
            json!({"inventory":[[10,101030473,1],[65,16,1]]}),
            json!({"equipment_craft":{"10":{"Item":400080187}}}),
            json!({"equipment_craft":{"10":{"Item":101030473,"GrowthUntil":2000000000}}}),
            json!({"sort_lock":{"65":true}}),
            json!({"equipment_lock":{"10":true}}),
            json!({"durability":{"010":45}}),
        ] {
            let mut state = json!({"inventory":[[10,101030473,1],[65,15,12]]});
            state
                .as_object_mut()
                .unwrap()
                .extend(delta.as_object().unwrap().clone());
            let s = fixture(state.clone());
            assert!(
                story_plan(
                    &s,
                    &s.characters[0],
                    request(&body).unwrap(),
                    1_798_300_800,
                    &mut NoDraw
                )
                .unwrap()
                .is_none()
            );
            assert_eq!(s.characters[0].state().unwrap(), state);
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
        assert!(canonical_inventory(&actual, now, false) && canonical_position_metadata(&actual));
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
