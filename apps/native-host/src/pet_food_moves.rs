//! Ordinary existing pet food stacks. This is a relocation only, not feeding,
//! purchasing, granting, increasing a pet's level, or selecting an artifact.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn food_slot(pos: u16) -> bool {
    (216..=271).contains(&pos)
}
fn slot(v: &Value) -> Option<u16> {
    u16::try_from(v.get("Slot")?.as_u64()?).ok()
}
fn item(v: &Value) -> Option<u32> {
    u32::try_from(v.get("Item")?.as_u64()?)
        .ok()
        .filter(|&n| n > 0)
}
fn count(v: &Value) -> Option<u32> {
    u32::try_from(v.get("Serial")?.as_u64()?)
        .ok()
        .filter(|&n| n > 0)
}
fn creature(pos: u16) -> bool {
    matches!(pos, 0..=159 | 1000 | 1001)
}
fn known_fields(v: &Value) -> bool {
    v.as_object().is_some_and(|m| {
        m.keys().all(|k| {
            matches!(
                k.as_str(),
                "Slot"
                    | "Item"
                    | "Serial"
                    | "Name"
                    | "Level"
                    | "Exp"
                    | "Satiety"
                    | "EnchantCard"
                    | "EnchantStage"
                    | "ExpHundredths"
            )
        })
    }) && v
        .get("ExpHundredths")
        .is_none_or(|v| v.as_u64().is_some_and(|n| n < 100))
}
fn plain_food(v: &Value) -> bool {
    known_fields(v)
        && slot(v).is_some_and(food_slot)
        && item(v)
            .is_some_and(dof100_domain::native_pet_form_metadata::is_original_pet_food_template)
        && count(v).is_some_and(|n| n <= i32::MAX as u32)
        && v.get("Name").is_none_or(|v| v.as_str() == Some(""))
        && [
            ("Level", 1),
            ("Exp", 0),
            ("Satiety", 100),
            ("EnchantCard", 0),
            ("EnchantStage", 0),
            ("ExpHundredths", 0),
        ]
        .iter()
        .all(|(k, w)| v.get(*k).is_none_or(|n| n.as_u64() == Some(*w)))
}
fn valid(rows: &[Value]) -> bool {
    let mut slots = BTreeSet::new();
    let mut serials = BTreeSet::new();
    rows.len() <= 277
        && rows.iter().all(|v| {
            let (Some(pos), Some(_), Some(serial)) = (slot(v), item(v), count(v)) else {
                return false;
            };
            known_fields(v)
                && matches!(pos,0..=271|1000|1001|1027..=1029)
                && slots.insert(pos)
                && (!creature(pos) || serials.insert(serial))
                && (!food_slot(pos) || plain_food(v))
        })
}
fn at(rows: &[Value], pos: u16) -> Option<usize> {
    rows.iter().position(|v| slot(v) == Some(pos))
}
fn free(rows: &[Value]) -> Option<u16> {
    (216..=271).find(|&pos| at(rows, pos).is_none())
}
fn code(code: u32) -> u32 {
    if code == u32::MAX { 0 } else { code }
}
fn unlocked(state: &Value, pos: u16) -> bool {
    ![
        "inventory_locks",
        "equipment_lock",
        "sort_lock",
        "adventure_item_expiry",
        "pet_inventory_locks",
        "pet_locks",
    ]
    .iter()
    .any(|f| {
        state.get(*f).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.keys().any(|k| k.parse::<u16>().ok() == Some(pos)))
        })
    })
}
fn totals(rows: &[Value]) -> Result<BTreeMap<u32, u64>, StoreError> {
    let mut out = BTreeMap::new();
    for v in rows.iter().filter(|v| slot(v).is_some_and(food_slot)) {
        let item = item(v).ok_or_else(invalid)?;
        let count = u64::from(count(v).ok_or_else(invalid)?);
        *out.entry(item).or_default() += count;
    }
    Ok(out)
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub(crate) source: u16,
    pub(crate) first: u32,
    pub(crate) target: u16,
    pub(crate) second: u32,
    pub(crate) count: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 28 || body[0] != 7 || body[11] != 7 {
        return None;
    }
    let source = u16::from_le_bytes(body[1..3].try_into().ok()?);
    let target = u16::from_le_bytes(body[12..14].try_into().ok()?);
    if !food_slot(source) || !(food_slot(target) || target == u16::MAX) {
        return None;
    }
    Some(Request {
        source,
        first: u32::from_le_bytes(body[3..7].try_into().ok()?),
        target,
        second: u32::from_le_bytes(body[14..18].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
    })
}
struct Plan {
    row: CharacterRecord,
    destination: u16,
}
fn plan(row: &CharacterRecord, r: Request) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let original = state.clone();
    let Some(mut rows) = state
        .get("pet_inventory")
        .and_then(Value::as_array)
        .cloned()
    else {
        return Ok(None);
    };
    if !valid(&rows) || crate::pet_inventory::read_pets(row).is_err() || !food_slot(r.source) {
        return Ok(None);
    }
    let old = rows.clone();
    let dst = if r.target == u16::MAX {
        free(&rows).unwrap_or(u16::MAX)
    } else {
        r.target
    };
    if !food_slot(dst) || r.source == dst || !unlocked(&state, r.source) || !unlocked(&state, dst) {
        return Ok(None);
    }
    let Some(src) = at(&rows, r.source) else {
        return Ok(None);
    };
    let Some(id) = item(&rows[src]) else {
        return Ok(None);
    };
    let Some(quantity) = count(&rows[src]) else {
        return Ok(None);
    };
    if r.first != id || r.count > quantity {
        return Ok(None);
    }
    let other = at(&rows, dst).map(|i| rows[i].clone());
    if (r.target != u16::MAX || code(r.second) != 0)
        && code(r.second) != other.as_ref().and_then(item).unwrap_or(0)
    {
        return Ok(None);
    }
    let same = other.as_ref().is_none_or(|v| item(v) == Some(id));
    if r.count > 0 && same {
        let previous = other.as_ref().and_then(count).unwrap_or(0);
        let Some(combined) = previous
            .checked_add(r.count)
            .filter(|&n| n <= i32::MAX as u32)
        else {
            return Ok(None);
        };
        let incoming = rows.remove(src);
        if let Some(index) = at(&rows, dst) {
            rows.remove(index);
        }
        if quantity != r.count {
            let mut left = incoming.clone();
            left["Serial"] = json!(quantity - r.count);
            rows.push(left);
        }
        let mut target = other.unwrap_or(incoming);
        target["Slot"] = json!(dst);
        target["Serial"] = json!(combined);
        rows.push(target);
    } else {
        if r.count != 0 && r.count != quantity {
            return Ok(None);
        }
        let mut incoming = rows.remove(src);
        if let Some(index) = at(&rows, dst) {
            let mut back = rows.remove(index);
            back["Slot"] = json!(r.source);
            rows.push(back);
        }
        incoming["Slot"] = json!(dst);
        rows.push(incoming);
    }
    if !valid(&rows)
        || totals(&rows)? != totals(&old)?
        || rows
            .iter()
            .filter(|v| !slot(v).is_some_and(food_slot))
            .ne(old.iter().filter(|v| !slot(v).is_some_and(food_slot)))
    {
        return Ok(None);
    }
    state["pet_inventory"] = crate::pet_bead::canonical_pet_rows(&rows)?;
    for key in [
        "inventory",
        "gold",
        "equipment",
        "equipment_craft",
        "pet_quest_serial",
        "skill_switch_cn",
    ] {
        if state.get(key) != original.get(key) {
            return Ok(None);
        }
    }
    crate::pet_moves::validate_pet_quest_serial(&state)?;
    let mut updated = row.clone();
    updated.state_json = crate::pet_artifact_moves::source_state(&state)?;
    let pets = crate::pet_inventory::read_pets(&updated)?;
    crate::pet_inventory::pet_details_body(&pets)?;
    crate::pet_inventory::pet_bag_body(&pets)?;
    Ok(Some(Plan {
        row: updated,
        destination: dst,
    }))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn reject(r: Request) -> Outcome {
    let mut body = vec![0, 2, 0, 7, 7];
    body.extend(r.first.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 19, body)],
    }
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn replies(
    snapshot: &NativeAccountSnapshot,
    p: &Plan,
    r: Request,
    c: &Context<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let row = &p.row;
    let pets = crate::pet_inventory::read_pets(row)?;
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, c.now)?;
    let mut ack = vec![1, 7];
    ack.extend(r.source.to_le_bytes());
    ack.extend(r.count.to_le_bytes());
    ack.push(7);
    ack.extend(p.destination.to_le_bytes());
    let mut packets = vec![
        packet(1, 19, ack),
        packet(0, 105, crate::pet_inventory::pet_details_body(&pets)?),
        packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?),
        packet(0, 13, worn),
        packet(0, 14, weapon),
        packet(0, 13, crate::pet_moves::existing_jades(&row.state()?)?),
    ];
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, c.now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let facts = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(c.now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: c.guild.0,
        guild_group: c.guild.1,
    };
    packets.push(packet(
        0,
        2,
        crate::entry_actor::scene_actor(row, &facts, c.now)?,
    ));
    packets.push(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, &facts, true, c.now)?,
    ));
    Ok(packets)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(reject(r));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(reject(r));
    };
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(reject(r));
    }
    let plan = match plan(&runtime, r) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(r)),
        Err(e) => return Err(e),
    };
    let packets = match replies(&snapshot, &plan, r, &c) {
        Ok(v) => v,
        Err(StoreError::InvalidRecord) => return Ok(reject(r)),
        Err(e) => return Err(e),
    };
    let mut next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    next.state_json = crate::pet_artifact_moves::source_state(&next.state()?)?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Outcome {
            prepared: Some(saved),
            packets,
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(reject(r))
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> CharacterRecord {
        let food = |pos, id, n| json!({"Slot":pos,"Item":id,"Serial":n,"Name":"","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0});
        let pets = json!([
            {"Slot":1000,"Item":63000,"Serial":101,"Name":"小龙","Level":10,"Exp":71,"Satiety":50,"EnchantCard":10006119,"EnchantStage":0},
            food(216,24,10),food(217,24,4),food(218,25,7),food(219,26,3),food(221,24,i32::MAX-1)
        ]);
        CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 0,
            state_json: json!({"pet_inventory":pets,"gold":12345}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn req(source: u16, first: u32, target: u16, second: u32, count: u32) -> Request {
        Request {
            source,
            first,
            target,
            second,
            count,
        }
    }
    fn food(st: &Value, pos: u16) -> &Value {
        let rows = st["pet_inventory"].as_array().unwrap();
        &rows[at(rows, pos).unwrap()]
    }
    #[test]
    fn ordinary_food_split_merge_zero_count_swap_and_first_empty_preserve_total() {
        let row = fixture();
        let a = plan(&row, req(216, 24, 220, 0, 3)).unwrap().unwrap().row;
        let st = a.state().unwrap();
        assert_eq!(food(&st, 216)["Serial"], 7);
        assert_eq!(food(&st, 220)["Serial"], 3);
        let b = plan(&a, req(216, 24, 217, 24, 5)).unwrap().unwrap().row;
        let st = b.state().unwrap();
        assert_eq!(food(&st, 216)["Serial"], 2);
        assert_eq!(food(&st, 217)["Serial"], 9);
        let c = plan(&b, req(216, 24, 220, 24, 0)).unwrap().unwrap().row;
        let st = c.state().unwrap();
        assert_eq!(food(&st, 216)["Serial"], 3);
        assert_eq!(food(&st, 220)["Serial"], 2);
        let d = plan(&c, req(218, 25, 219, 26, 7)).unwrap().unwrap().row;
        let st = d.state().unwrap();
        assert_eq!(food(&st, 218)["Item"], 26);
        assert_eq!(food(&st, 219)["Item"], 25);
        let e = plan(&d, req(219, 25, u16::MAX, 0, 0)).unwrap().unwrap();
        assert_eq!(e.destination, 222);
        assert_eq!(food(&e.row.state().unwrap(), 222)["Serial"], 7);
        let before = row.state().unwrap();
        let after = e.row.state().unwrap();
        assert_eq!(before["pet_inventory"][0], after["pet_inventory"][0]);
        assert_eq!(before["gold"], after["gold"]);
        assert_eq!(
            totals(before["pet_inventory"].as_array().unwrap()).unwrap(),
            totals(after["pet_inventory"].as_array().unwrap()).unwrap()
        );
    }
    #[test]
    fn ordinary_food_stale_cross_type_overflow_locked_or_unknown_attributes_closed() {
        let row = fixture();
        for r in [
            req(216, 25, 220, 0, 1),
            req(216, 24, 217, 0, 1),
            req(216, 24, 160, 0, 4),
            req(216, 24, 220, 0, 11),
            req(216, 24, 218, 25, 3),
            req(216, 24, 221, 24, 2),
            req(216, 24, 216, 24, 0),
        ] {
            assert!(plan(&row, r).unwrap().is_none());
        }
        let max = plan(&row, req(216, 24, 221, 24, 1))
            .unwrap()
            .unwrap()
            .row
            .state()
            .unwrap();
        assert_eq!(food(&max, 221)["Serial"], i32::MAX);
        for key in ["pet_inventory_locks", "sort_lock", "adventure_item_expiry"] {
            let mut changed = row.clone();
            let mut st = row.state().unwrap();
            st[key] = json!({"216":true});
            changed.state_json = st.to_string();
            assert!(plan(&changed, req(216, 24, 220, 0, 1)).unwrap().is_none());
        }
        let mut changed = row.clone();
        let mut st = row.state().unwrap();
        st["pet_inventory"][1]["Name"] = json!("unexpected");
        changed.state_json = st.to_string();
        assert!(plan(&changed, req(216, 24, 220, 0, 1)).unwrap().is_none());
        assert_eq!(row, fixture());
    }
}
