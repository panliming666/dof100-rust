//! Ordinary permanent guardian pearl insertion into an existing empty socket.
//! Uses only the current legally worn medal and a pearl already in its own bag.
use crate::{
    craft::{CraftState, NativeCraftView},
    entry_actor::ActorContext,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    medals: BTreeSet<u32>,
    gems: BTreeMap<u32, Vec<String>>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/medal-gem-ordinary.json"
        ))
        .map_err(|_| invalid())?;
        if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || c.medals.len() != 47
            || c.gems.len() != 52
            || c.medals
                .iter()
                .any(|id| !(100380017..=100380063).contains(id))
            || c.gems.iter().any(|(id, v)| {
                !(90000..=122766).contains(id) || v.is_empty() || v.iter().any(String::is_empty)
            })
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
/// Existing ordinary medal categories only; no new asset or compatibility inference.
pub(crate) fn ordinary_medal(item: u32) -> Result<bool, StoreError> {
    Ok(catalog()?.medals.contains(&item)
        && !crate::medal_rune::MedalRuneCatalog::pinned()?.hidden(i64::from(item)))
}
pub(crate) fn ordinary_gem(item: u32) -> Result<bool, StoreError> {
    Ok(catalog()?.gems.contains_key(&item)
        && crate::period_inventory::classify(i64::from(item)) == 0)
}
/// Old empty storage is valid for relocating an existing medal, not for opening
/// a socket. Reject unknown or duplicate existing attributes without changing it.
pub(crate) fn ordinary_gems(value: &str) -> Result<bool, StoreError> {
    if value.is_empty() {
        return Ok(true);
    }
    let Some(bytes) = crate::medal_rune::hex8(value) else {
        return Ok(false);
    };
    let mut seen = BTreeSet::new();
    for chunk in bytes.chunks_exact(2) {
        let n = i16::from_le_bytes(chunk.try_into().map_err(|_| invalid())?);
        if n == 0 {
            continue;
        }
        if n < 0 {
            return Ok(false);
        }
        let Some(attributes) = catalog()?.gems.get(&(89999 + n as u32)) else {
            return Ok(false);
        };
        if attributes.iter().any(|v| !seen.insert(v)) {
            return Ok(false);
        }
    }
    Ok(true)
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<Value, StoreError> {
    catalog()?;
    serde_json::from_str(include_str!(
        "../resources/native-entry/medal-gem-ordinary.json"
    ))
    .map_err(|_| invalid())
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub(crate) medal: u32,
    pub(crate) material: u16,
    pub(crate) gem: u32,
    pub(crate) socket: u8,
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 11 {
        return None;
    }
    Some(Request {
        medal: u32::from_le_bytes(body[..4].try_into().ok()?),
        material: u16::from_le_bytes(body[4..6].try_into().ok()?),
        gem: u32::from_le_bytes(body[6..10].try_into().ok()?),
        socket: body[10],
    })
}
fn reserved(state: &Value, slot: i32) -> bool {
    [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "adventure_item_expiry",
    ]
    .iter()
    .any(|field| {
        state.get(*field).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.keys().any(|k| k.parse::<i32>().ok() == Some(slot)))
        })
    })
}
fn plan(
    row: &CharacterRecord,
    r: Request,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let c = catalog()?;
    let Some(attributes) = c.gems.get(&r.gem) else {
        return Ok(None);
    };
    if r.socket >= 4
        || !(56..112).contains(&r.material)
        || row.level < 50
        || !c.medals.contains(&r.medal)
        || crate::medal_rune::MedalRuneCatalog::pinned()?.hidden(i64::from(r.medal))
        || crate::period_inventory::classify(i64::from(r.gem)) != 0
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let original = state.clone();
    if reserved(&state, 65568) || reserved(&state, 32) || reserved(&state, i32::from(r.material)) {
        return Ok(None);
    }
    let worn = crate::roster::equipment_for_client(&state, now)?;
    let actual = worn
        .iter()
        .filter(|v| v.0 == 32)
        .copied()
        .collect::<Vec<_>>();
    if actual != [(32, r.medal)]
        || original
            .get("equipment")
            .and_then(Value::as_array)
            .is_none_or(|rows| {
                rows.iter()
                    .filter(|v| v.get(0).and_then(Value::as_i64) == Some(32))
                    .count()
                    != 1
            })
    {
        return Ok(None);
    }
    let view = NativeCraftView::read(&state)?;
    let Some(old) = view.states.get(&65568) else {
        return Ok(None);
    };
    let expected_old = CraftState {
        item: i64::from(r.medal),
        upgrade: old.upgrade,
        gems: old.gems.clone(),
        ..Default::default()
    };
    if *old != expected_old
        || !(0..=20).contains(&old.upgrade)
        || original.get("equipment_craft").and_then(|v| v.get("65568"))
            != Some(&serde_json::to_value(&expected_old).map_err(|_| invalid())?)
    {
        return Ok(None);
    }
    // An absent or empty historical storage value is NOT an already opened slot.
    let Some(mut bytes) = crate::medal_rune::hex8(&old.gems) else {
        return Ok(None);
    };
    let at = usize::from(r.socket) * 2;
    if bytes[at..at + 2] != [0, 0] {
        return Ok(None);
    }
    let mut known = BTreeSet::new();
    for chunk in bytes.chunks_exact(2) {
        let id = i16::from_le_bytes(chunk.try_into().map_err(|_| invalid())?);
        if id == 0 {
            continue;
        }
        if id < 0 {
            return Ok(None);
        }
        let Some(prior) = c.gems.get(&(89999 + id as u32)) else {
            return Ok(None);
        };
        for k in prior {
            if attributes.contains(k) || !known.insert(k) {
                return Ok(None);
            }
        }
    }
    let Some(bag) = state
        .get_mut("medal_inventory")
        .and_then(Value::as_array_mut)
    else {
        return Ok(None);
    };
    let mut unique = BTreeSet::new();
    let mut found = None;
    for (i, entry) in bag.iter().enumerate() {
        let (Some(slot), Some(item), Some(count)) = (
            entry.get("Slot").and_then(Value::as_i64),
            entry.get("Item").and_then(Value::as_i64),
            entry.get("Count").and_then(Value::as_i64),
        ) else {
            return Ok(None);
        };
        if !(0..112).contains(&slot)
            || item <= 0
            || !(1..=i64::from(i32::MAX)).contains(&count)
            || !unique.insert(slot)
        {
            return Ok(None);
        }
        if slot == i64::from(r.material) {
            if item != i64::from(r.gem)
                || entry.get("Gems").and_then(Value::as_str) != Some("")
                || entry.get("Upgrade").and_then(Value::as_i64) != Some(0)
                || entry.as_object().is_none_or(|m| m.len() != 5)
            {
                return Ok(None);
            }
            found = Some((i, count));
        }
    }
    let Some((index, count)) = found else {
        return Ok(None);
    };
    let mut spent = bag.remove(index);
    if count > 1 {
        spent["Count"] = json!(count - 1);
        bag.push(spent);
    }
    let expected_bag = Value::Array(bag.clone());
    let next_id = i16::try_from(r.gem - 89999).map_err(|_| invalid())?;
    bytes[at..at + 2].copy_from_slice(&next_id.to_le_bytes());
    let next_hex = bytes.iter().map(|b| format!("{b:02X}")).collect::<String>();
    let Some(map) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    if map
        .keys()
        .any(|k| k != "65568" && k.parse::<i32>().ok() == Some(65568))
    {
        return Ok(None);
    }
    let Some(saved) = map.get_mut("65568").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    saved.insert("Gems".into(), json!(next_hex));
    let expected = CraftState {
        gems: next_hex,
        ..old.clone()
    };
    let nextview = NativeCraftView::read(&state)?;
    if nextview.states.get(&65568) != Some(&expected)
        || state["medal_inventory"] != expected_bag
        || state.get("equipment") != original.get("equipment")
        || state.get("inventory") != original.get("inventory")
        || state.get("gold") != original.get("gold")
    {
        return Ok(None);
    }
    let mut result = row.clone();
    result.state_json = state.to_string();
    Ok(Some(result))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(packets: &mut Vec<EntryPacket>, reason: &str) -> Result<(), StoreError> {
    for short in [false, true] {
        packets.push(packet(
            0,
            488,
            crate::town_entry::activity_body(reason, short)?,
        ));
    }
    Ok(())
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
fn reject(current: bool) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 823, vec![0, 1, 0])];
    if current {
        feedback(
            &mut packets,
            "守护珠未消耗。请检查已佩戴的勋章、孔位及重复属性。",
        )?;
    }
    Ok(Outcome {
        prepared: None,
        packets,
    })
}
fn replies(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    r: Request,
    c: &Context<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, c.now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let facts = ActorContext {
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
    let mut packets = vec![
        packet(0, 13, crate::medal_rune::medal_inventory(row)?),
        packet(
            0,
            14,
            crate::worn_inventory::worn_update(&row.state()?, 32, 32, r.medal)?,
        ),
        packet(
            0,
            2,
            crate::entry_actor::detailed_actor(row, &facts, true, c.now)?,
        ),
        packet(1, 823, vec![1]),
    ];
    feedback(
        &mut packets,
        &format!("守护珠已镶嵌到当前勋章的第 {} 孔。", r.socket + 1),
    )?;
    Ok(packets)
}
pub(crate) fn handle(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    if let Some(r) = parse(body) {
        execute(store, selected, r, c)
    } else {
        reject(c.current && selected.is_some())
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let rejection = || reject(c.current && selected.is_some());
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return rejection();
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return rejection();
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
        return rejection();
    }
    let updated = match plan(&runtime, r, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return rejection(),
        Err(e) => return Err(e),
    };
    let packets = match replies(&snapshot, &updated, r, &c) {
        Ok(v) => v,
        Err(StoreError::InvalidRecord) => return rejection(),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &updated)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Outcome {
            prepared: Some(saved),
            packets,
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            rejection()
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> CharacterRecord {
        let medal = 100380017u32;
        let craft = CraftState {
            item: i64::from(medal),
            upgrade: 5,
            gems: "0000000000000000".into(),
            ..Default::default()
        };
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:100,job:0,state_json:json!({
            "gold":12345,"equipment":[[32,medal]],"inventory":[[121,10319635,2]],
            "medal_inventory":[{"Slot":56,"Item":90000,"Count":2,"Gems":"","Upgrade":0},{"Slot":57,"Item":90010,"Count":1,"Gems":"","Upgrade":0}],
            "equipment_craft":{"65568":craft}
        }).to_string(),favorite_slot:0,other:Default::default()}
    }
    fn req(gem: u32, material: u16, socket: u8) -> Request {
        Request {
            medal: 100380017,
            material,
            gem,
            socket,
        }
    }
    #[test]
    fn existing_empty_pearl_slot_preserves_medal_and_other_assets() {
        let row = fixture();
        let now = 1790000000;
        let next = plan(&row, req(90000, 56, 2), now).unwrap().unwrap();
        let state = next.state().unwrap();
        assert_eq!(
            state["equipment_craft"]["65568"]["Gems"],
            "0000000001000000"
        );
        assert_eq!(state["medal_inventory"][1]["Count"], 1);
        let old = row.state().unwrap();
        for k in ["equipment", "inventory", "gold"] {
            assert_eq!(state[k], old[k]);
        }
        assert_eq!(state["equipment_craft"]["65568"]["Upgrade"], 5);
        assert!(plan(&next, req(90000, 56, 0), now).unwrap().is_none());
        assert!(plan(&next, req(90010, 57, 2), now).unwrap().is_none());
        let done = plan(&next, req(90010, 57, 0), now)
            .unwrap()
            .unwrap()
            .state()
            .unwrap();
        assert_eq!(done["medal_inventory"].as_array().unwrap().len(), 1);
        assert_eq!(done["equipment_craft"]["65568"]["Gems"], "0B00000001000000");
    }
    #[test]
    fn malformed_missing_locked_and_unknown_slots_never_change() {
        let row = fixture();
        let now = 1790000000;
        for r in [
            req(90001, 56, 0),
            req(90000, 55, 0),
            req(90000, 56, 4),
            req(500000000, 56, 1),
        ] {
            assert!(plan(&row, r, now).unwrap().is_none());
        }
        for (key, value) in [
            ("inventory_locks", json!({"56":true})),
            ("equipment_lock", json!({"65568":true})),
            ("equipment", json!([])),
        ] {
            let mut changed = row.clone();
            let mut state = row.state().unwrap();
            state[key] = value;
            changed.state_json = state.to_string();
            assert!(plan(&changed, req(90000, 56, 0), now).unwrap().is_none());
        }
        for raw in ["", "FFFFFFFFFFFFFFFF", "FE7F000000000000"] {
            let mut changed = row.clone();
            let mut state = row.state().unwrap();
            state["equipment_craft"]["65568"]["Gems"] = json!(raw);
            changed.state_json = state.to_string();
            assert!(plan(&changed, req(90000, 56, 2), now).unwrap().is_none());
        }
        assert_eq!(row, fixture());
    }
}

/// Static already-pinned ordinary source attribute lookup for detached
/// numerical observation only. No current item, slot or eligibility check.
pub(crate) fn observed_ordinary_gem_attributes(
    item: u32,
) -> Result<Option<&'static [String]>, StoreError> {
    Ok(catalog()?.gems.get(&item).map(Vec::as_slice))
}
