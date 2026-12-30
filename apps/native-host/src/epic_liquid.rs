//! Deterministic original epic-machine liquid exchange and metadata-only target selection.
//! No machine charging or equipment award is enabled here.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
    fatigue_day,
};
use crate::town_entry::EntryPacket;
use crate::tutorial_flags::{clear_position, expansion, inventory, locked, write_received_untimed};
use dof100_domain::{FatigueDay, native_shared_materials::SharedMaterialKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const KEY: &str = "epic_production";
const NORMAL: i64 = 10163130;
const LEVEL75: i64 = 10163131;
const FIXED: i64 = 10163134;
const SOUL: SharedMaterialKind = SharedMaterialKind::LegendarySoul;
// Intersection of pinned C# EpicProductionCN.Points and existing strict ordinary material metadata.
const POINTS: &[(i64, i64)] = &[
    (3019, 100),
    (3020, 100),
    (3021, 100),
    (3022, 100),
    (3023, 100),
    (3027, 100),
    (3028, 100),
    (3030, 100),
    (3050, 100),
    (3051, 100),
    (3052, 100),
    (3053, 100),
    (3134, 100),
    (3135, 100),
    (3136, 100),
    (3137, 100),
    (3138, 100),
    (3139, 100),
    (3140, 100),
    (3141, 100),
    (3142, 100),
    (3143, 100),
    (3144, 100),
    (3145, 100),
    (3146, 100),
    (3147, 100),
    (3148, 100),
    (3149, 100),
    (3150, 100),
    (3151, 100),
    (3152, 100),
    (3153, 100),
    (3154, 100),
    (3155, 100),
    (3156, 100),
    (3157, 100),
    (3158, 100),
    (3159, 100),
    (3160, 100),
    (3166, 120),
    (3167, 150),
    (3168, 120),
    (3169, 120),
    (3172, 120),
    (3173, 120),
    (3174, 120),
    (3176, 100),
    (3187, 120),
    (3221, 120),
    (3229, 120),
    (3240, 120),
    (3241, 120),
    (3299, 120),
    (3300, 120),
    (3303, 120),
    (3307, 120),
    (3309, 120),
    (3323, 120),
    (3329, 120),
    (3332, 120),
    (3341, 120),
    (10000327, 120),
    (10088324, 120),
    (10088620, 100),
    (10088621, 100),
    (10088622, 100),
    (10088623, 100),
    (10088624, 100),
    (10088625, 100),
    (10088626, 100),
    (10088627, 100),
    (10088628, 100),
    (10088629, 100),
    (10088692, 500),
    (10089565, 120),
    (10093972, 120),
    (10099829, 100),
    (10158699, 100),
    (10161610, 120),
];
const CHOICES: &[&[i64]] = &[
    &[101000747, 101010883, 101020693, 101030760, 101040510],
    &[102000532, 102010595, 102020501, 102030501, 102040566],
    &[104000567, 104010554, 104020551, 104030555, 104040571],
    &[106000518, 106010546, 106020591, 106030623, 106040488],
    &[108000520, 108010509, 108020427, 108030530, 108040478],
    &[104000567, 104010554, 104020551, 104030555, 104040571],
    &[109000488, 109010446, 109030338, 109040321],
    &[102000532, 102010595, 102020501, 102030501, 102040566],
    &[106000518, 106010546, 106020591, 106030623, 106040488],
    &[101000747, 101010883, 101020693, 101030760, 101040510],
    &[106000518, 106010546, 106020591, 106030623, 106040488],
    &[101000747, 101010883, 101020693, 101030760, 101040510],
    &[101000747, 101010883, 101020693, 101030760, 101040510],
    &[114000243, 114010226, 114020124, 114030115],
    &[108000520, 108010509, 108020427, 108030530, 108040478],
    &[116000143, 116010124, 116020124, 116030154],
];
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Machine {
    week: String,
    used: u8,
    target: i64,
    charge: i64,
    since_big: u8,
    special_made: i64,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn machine(row: &CharacterRecord, now: i64) -> Result<Machine, StoreError> {
    let day = FatigueDay::from_unix_seconds(now).ordinal();
    let week = fatigue_day(day - day.rem_euclid(7));
    let state = row.state()?;
    let mut m = match state.get(KEY) {
        None => Machine {
            week: week.clone(),
            used: 0,
            target: 0,
            charge: 0,
            since_big: 0,
            special_made: 0,
        },
        Some(raw) => serde_json::from_value::<Machine>(raw.clone()).map_err(|_| invalid())?,
    };
    if row.level < 55
        || m.used > 7
        || m.since_big > 10
        || !(0..1380000).contains(&m.charge)
        || !(0..i64::from(i32::MAX)).contains(&m.special_made)
        || (m.target == 0 && m.charge != 0)
        || (m.target != 0
            && CHOICES
                .get(usize::from(row.job))
                .is_none_or(|c| !c.contains(&m.target)))
        || (!m.week.is_empty()
            && (m.week.len() != 8 || !m.week.bytes().all(|b| b.is_ascii_digit())))
    {
        return Err(invalid());
    }
    if week > m.week {
        m.week = week;
        m.used = 0;
    }
    Ok(m)
}
pub(crate) fn validate_row(row: &CharacterRecord) -> Result<(), StoreError> {
    if row.state()?.get(KEY).is_some() {
        machine(row, 0)?;
    }
    Ok(())
}
pub(crate) fn view(row: &CharacterRecord, now: i64) -> Option<Vec<u8>> {
    if !row.state().ok()?.get(KEY).is_some_and(Value::is_object) {
        return None;
    }
    let m = machine(row, now).ok()?;
    let mut out = vec![0; 32];
    out[..2].copy_from_slice(&row.id.to_le_bytes());
    let target = if m.target == 0 { -1 } else { m.target as i32 };
    out[8..12].copy_from_slice(&target.to_le_bytes());
    out[12..16].copy_from_slice(&(m.charge as i32).to_le_bytes());
    out[17] = m.used;
    out[20..24].copy_from_slice(&(m.special_made as i32).to_le_bytes());
    Some(out)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Input {
    item: i64,
    slot: i32,
    count: i64,
}
fn decode(body: &[u8]) -> Option<(i64, Vec<Input>)> {
    let output = i32::from_le_bytes(body.get(..4)?.try_into().ok()?) as i64;
    let count = usize::from(u16::from_le_bytes(body.get(4..6)?.try_into().ok()?));
    if !matches!(output, NORMAL | LEVEL75 | FIXED)
        || !(1..=64).contains(&count)
        || body.len() != 6 + count * 12
    {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for r in body[6..].chunks_exact(12) {
        let item = i64::from(i32::from_le_bytes(r[..4].try_into().ok()?));
        let slot = i32::from_le_bytes(r[4..8].try_into().ok()?);
        let count = i64::from(i32::from_le_bytes(r[8..].try_into().ok()?));
        if item <= 0 || slot < 3 || count <= 0 || !seen.insert(slot) {
            return None;
        }
        rows.push(Input { item, slot, count });
    }
    Some((output, rows))
}
fn eligible(level: u8, output: i64, rows: &[Input]) -> bool {
    if level < 55 || rows.is_empty() {
        return false;
    }
    match output {
        NORMAL => {
            let mut total = 0;
            let mut smallest = i64::MAX;
            for x in rows {
                let Ok(at) = POINTS.binary_search_by_key(&x.item, |r| r.0) else {
                    return false;
                };
                let weight = POINTS[at].1;
                if !(1..=750).contains(&x.count) {
                    return false;
                }
                total += weight * x.count;
                smallest = smallest.min(weight);
            }
            total >= 75000 && total - smallest < 75000
        }
        LEVEL75 if level >= 75 => {
            rows.iter().all(|x| {
                matches!(x.item, 3137 | 3141 | 3146 | 3150 | 3155 | 3160)
                    && (1..=50).contains(&x.count)
            }) && rows.iter().map(|x| x.count).sum::<i64>() == 50
        }
        FIXED if level >= 86 => matches!(
            rows,
            [Input {
                item: 10163136,
                count: 1,
                ..
            }]
        ),
        _ => false,
    }
}
type Bag = Vec<(i32, i64, i64)>;
fn canonical(state: &Value, now: i64) -> Option<Bag> {
    let raw = state.get("inventory")?.as_array()?;
    let physical = raw
        .iter()
        .map(|r| {
            let r = r.as_array().filter(|r| r.len() == 3)?;
            let slot = i32::try_from(r[0].as_i64()?).ok()?;
            let item = r[1].as_i64()?;
            let count = r[2].as_i64()?;
            (slot > 0
                && item > 0
                && item < i64::from(u32::MAX)
                && (1..=i64::from(i32::MAX)).contains(&count))
            .then_some((slot, item, count))
        })
        .collect::<Option<Bag>>()?;
    let mut expected = physical.clone();
    expected.sort_unstable();
    let mut effective = inventory(state, now);
    effective.sort_unstable();
    (expected == effective
        && physical.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() == physical.len())
    .then_some(physical)
}
fn plain_position(state: &Value, x: Input) -> Option<i64> {
    let known = crate::plain_material_catalog::lookup(x.item)?;
    let last = known.start + 31 + expansion(state);
    if !(known.start..=last).contains(&x.slot)
        || x.count > known.capacity
        || crate::period_inventory::classify(x.item) != 0
        || crate::period_inventory::voucher_days(x.item) != 0
    {
        return None;
    }
    Some(known.capacity)
}
fn spend(bag: &mut Bag, next: &mut Value, state: &Value, x: Input, now: i64, cap: i64) -> bool {
    if locked(state, x.slot) {
        return false;
    }
    let Some(at) = bag
        .iter()
        .position(|r| r.0 == x.slot && r.1 == x.item && r.2 >= x.count && r.2 <= cap)
    else {
        return false;
    };
    // Source ConsumeCraft removes then appends remainder. This order is used by PlaceInBag.
    let old = bag.remove(at);
    if old.2 > x.count {
        bag.push((old.0, old.1, old.2 - x.count));
        true
    } else {
        clear_position(next, state, x.slot, false, now)
    }
}
struct Plan {
    next: CharacterRecord,
    globals: Value,
    changed: Vec<i32>,
}
fn plan(
    expected: &NativeAccountSnapshot,
    live: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    output: i64,
    inputs: &[Input],
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    if !eligible(selected.level, output, inputs) {
        return Ok(None);
    }
    let old = crate::quest_shared_cube::physical_selected(expected, live, selected)?;
    let runtime = crate::selection_switch::source_selected_runtime(live, &old)?;
    let state = runtime.state()?;
    // The normal liquid path is independent of the unfinished quest/charging workflow.
    if crate::quests::accepted_ids(&state)?
        .iter()
        .any(|id| (10023..=10026).contains(id))
    {
        return Ok(None);
    }
    let Some(mut bag) = canonical(&state, now) else {
        return Ok(None);
    };
    let before = bag.clone();
    let mut next = state.clone();
    let m = machine(&runtime, now)?;
    let mut globals = live.globals.clone();
    if output == FIXED {
        let soul = Input {
            item: i64::from(SOUL.item()),
            slot: i32::from(SOUL.slot()),
            count: 1,
        };
        if !spend(&mut bag, &mut next, &state, soul, now, i64::from(i32::MAX)) {
            return Ok(None);
        }
        let owner = &selected.account_id;
        let remain = bag.iter().find(|r| r.0 == soul.slot).map_or(0, |r| r.2);
        globals["AccountFixedMaterials"][owner]["Counts"][usize::from(SOUL.slot() - 363)] =
            json!(remain);
        let rev = globals["AccountFixedMaterials"][owner]["Revision"]
            .as_i64()
            .and_then(|r| r.checked_add(1))
            .ok_or_else(invalid)?;
        globals["AccountFixedMaterials"][owner]["Revision"] = json!(rev);
    }
    for &x in inputs {
        let Some(cap) = plain_position(&state, x) else {
            return Ok(None);
        };
        if !spend(&mut bag, &mut next, &state, x, now, cap) {
            return Ok(None);
        }
    }
    // Original known output liquids belong to the material bag; source
    // metadata has int.MaxValue stack limit, no period or separate copies.
    let allowed = 121..=152 + expansion(&state);
    let cap = i64::from(i32::MAX);
    if bag
        .iter()
        .any(|r| r.1 == output && (!allowed.contains(&r.0) || r.2 > cap))
    {
        return Ok(None);
    }
    if let Some(at) = bag
        .iter()
        .position(|r| r.1 == output && r.2 < cap && !locked(&state, r.0))
    {
        bag[at].2 += 1;
    } else {
        let Some(slot) = allowed
            .into_iter()
            .find(|&slot| !locked(&state, slot) && !bag.iter().any(|r| r.0 == slot))
        else {
            return Ok(None);
        };
        bag.push((slot, output, 1));
    }
    next[KEY] = serde_json::to_value(m).map_err(|_| invalid())?;
    let Some(logical) = write_received_untimed(&runtime, next, &bag, now, |item| {
        (item == output).then_some(0)
    })?
    else {
        return Ok(None);
    };
    let next = crate::quest_shared_cube::physical_after(&old, &logical, live, &globals, now)?;
    let changed = before
        .iter()
        .chain(&bag)
        .map(|r| r.0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|slot| before.iter().find(|r| r.0 == *slot) != bag.iter().find(|r| r.0 == *slot))
        .collect();
    Ok(Some(Plan {
        next,
        globals,
        changed,
    }))
}
pub(crate) struct Outcome {
    pub(crate) saved: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn deny() -> Outcome {
    Outcome {
        saved: None,
        packets: vec![packet(1, 1412, vec![0, 3, 0])],
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: crate::epic_catalog::Scope<'_>,
    receipts: &mut crate::epic_catalog::Receipts,
    body: &[u8],
) -> Result<Outcome, StoreError> {
    let Some((row, expected)) = scope
        .selected
        .zip(scope.expected)
        .filter(|_| scope.ordinary_owner)
    else {
        return Ok(deny());
    };
    let Some((output, inputs)) = decode(body) else {
        return Ok(deny());
    };
    if receipts.contains(row.id, scope.sequence) {
        return Ok(deny());
    }
    let live = match store.account_snapshot(&row.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let p = match plan(expected, &live, row, output, &inputs, scope.now) {
        Ok(Some(p)) => p,
        Ok(None) | Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_world_stage(&live, &p.next, &p.globals, true) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    receipts.committed(row.id, scope.sequence);
    let state =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?
            .state()?;
    let bag = inventory(&state, scope.now);
    let mut packets = Vec::new();
    for slot in p.changed {
        let (item, count) = bag
            .iter()
            .find(|r| r.0 == slot)
            .map_or((i64::from(u32::MAX), 0), |r| (r.1, r.2));
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, 0)?,
        ));
    }
    packets.push(packet(1, 1412, vec![1, 1, 0, 0, 0, 0, 0, 0, 0, 0]));
    Ok(Outcome {
        saved: Some(saved),
        packets,
    })
}
// Original C1409 only chooses the future production target. Source 1411
// charging and its eventual equipment result are not part of this service.
fn target_plan(
    expected: &NativeAccountSnapshot,
    live: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    target: i64,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if selected.level < 55
        || CHOICES
            .get(usize::from(selected.job))
            .is_none_or(|items| !items.contains(&target))
    {
        return Ok(None);
    }
    let before = crate::quest_shared_cube::physical_selected(expected, live, selected)?;
    let runtime = crate::selection_switch::source_selected_runtime(live, &before)?;
    let state = runtime.state()?;
    let mut m = machine(&runtime, now)?;
    if m.target != 0 {
        return Ok(None);
    }
    // Source uses WithInventory even on this metadata-only operation. Limit
    // this path to intact already-held inventory whose source write changes
    // nothing except the machine record; never discard malformed/expired rows.
    let Some(bag) = canonical(&state, now) else {
        return Ok(None);
    };
    m.target = target;
    let mut next_state = state.clone();
    next_state[KEY] = serde_json::to_value(m).map_err(|_| invalid())?;
    let Some(logical) = write_received_untimed(&runtime, next_state, &bag, now, |_| None)? else {
        return Ok(None);
    };
    let next =
        crate::quest_shared_cube::physical_after(&before, &logical, live, &live.globals, now)?;
    let mut unaffected = next.state()?;
    let mut original = before.state()?;
    unaffected.as_object_mut().ok_or_else(invalid)?.remove(KEY);
    original.as_object_mut().ok_or_else(invalid)?.remove(KEY);
    if unaffected != original {
        return Ok(None);
    }
    if machine(&next, now)?.target != target {
        return Ok(None);
    }
    Ok(Some(next))
}

fn deny_target() -> Outcome {
    Outcome {
        saved: None,
        packets: vec![packet(1, 1409, vec![0, 3, 0])],
    }
}

/// Current ordinary owner, existing snapshot and actual state CAS are shared
/// with C1412. This independent command never edits a wallet, bag, material
/// pool or another role, and its success does not grant the selected item.
pub(crate) fn execute_target(
    store: &NativeMysqlStore,
    scope: crate::epic_catalog::Scope<'_>,
    receipts: &mut crate::epic_catalog::Receipts,
    body: &[u8],
) -> Result<Outcome, StoreError> {
    let Some((row, expected)) = scope
        .selected
        .zip(scope.expected)
        .filter(|_| scope.ordinary_owner && body.len() == 4)
    else {
        return Ok(deny_target());
    };
    if receipts.contains(row.id, scope.sequence) {
        return Ok(deny_target());
    }
    let target = i32::from_le_bytes(body.try_into().map_err(|_| invalid())?) as i64;
    let live = match store.account_snapshot(&row.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny_target());
        }
        Err(e) => return Err(e),
    };
    let next = match target_plan(expected, &live, row, target, scope.now) {
        Ok(Some(next)) => next,
        Ok(None) | Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            return Ok(deny_target());
        }
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_world_stage(&live, &next, &live.globals, true) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny_target());
        }
        Err(e) => return Err(e),
    };
    receipts.committed(row.id, scope.sequence);
    let mut ack = vec![1];
    ack.extend((target as u32).to_le_bytes());
    ack.extend([0; 4]);
    Ok(Outcome {
        saved: Some(saved),
        packets: vec![packet(1, 1409, ack)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_three_fixed_recipes() {
        let x = |item, count| Input {
            item,
            slot: 121,
            count,
        };
        let n = POINTS.iter().find(|r| r.1 == 100).unwrap().0;
        assert_eq!(POINTS.len(), 79);
        assert!(eligible(55, NORMAL, &[x(n, 750)]));
        assert!(!eligible(54, NORMAL, &[x(n, 750)]));
        assert!(!eligible(55, NORMAL, &[x(n, 749)]));
        assert!(!eligible(55, NORMAL, &[x(n, 751)]));
        assert!(eligible(75, LEVEL75, &[x(3137, 50)]));
        assert!(!eligible(74, LEVEL75, &[x(3137, 50)]));
        assert!(eligible(86, FIXED, &[x(10163136, 1)]));
        assert!(!eligible(85, FIXED, &[x(10163136, 1)]));
        assert!(!eligible(100, 10163132, &[x(10163136, 1)]));
        assert!(!eligible(100, 10163133, &[x(10163136, 1)]));
    }
    fn input(item: i64, slot: i32, count: i64) -> Input {
        Input { item, slot, count }
    }
    #[test]
    fn exact_weight_threshold_not_overpayment() {
        assert!(eligible(
            55,
            NORMAL,
            &[input(3019, 121, 500), input(3020, 122, 250)]
        ));
        assert!(!eligible(
            55,
            NORMAL,
            &[input(3019, 121, 500), input(3020, 122, 251)]
        ));
        assert!(!eligible(55, NORMAL, &[input(3012, 121, 750)]));
        assert!(
            POINTS
                .iter()
                .all(|&(id, _)| crate::plain_material_catalog::lookup(id).is_some())
        );
        assert!(POINTS.windows(2).all(|r| r[0].0 < r[1].0));
    }
    #[test]
    fn fixed_recipe_never_accepts_unrelated_cost() {
        assert!(eligible(
            75,
            LEVEL75,
            &[input(3137, 121, 25), input(3141, 122, 25)]
        ));
        assert!(!eligible(
            100,
            LEVEL75,
            &[input(3137, 121, 25), input(3142, 122, 25)]
        ));
        assert!(!eligible(100, FIXED, &[input(10163136, 121, 2)]));
        assert!(!eligible(100, FIXED, &[input(10099775, 373, 1)]));
    }
    fn request(product: i32, rows: &[Input]) -> Vec<u8> {
        let mut b = product.to_le_bytes().to_vec();
        b.extend((rows.len() as u16).to_le_bytes());
        for x in rows {
            for v in [x.item as i32, x.slot, x.count as i32] {
                b.extend(v.to_le_bytes());
            }
        }
        b
    }
    #[test]
    fn duplicate_slots_and_malformed_inputs_are_denied() {
        let one = input(3137, 121, 50);
        let good = request(LEVEL75 as i32, &[one]);
        assert_eq!(decode(&good), Some((LEVEL75, vec![one])));
        assert!(decode(&good[..good.len() - 1]).is_none());
        assert!(decode(&request(LEVEL75 as i32, &[one, one])).is_none());
        assert!(decode(&request(LEVEL75 as i32, &[input(3137, 121, 0)])).is_none());
        assert!(decode(&request(10163132, &[one])).is_none());
    }
    #[test]
    fn physical_shape_position_and_lock_are_authoritative() {
        let state = json!({"inventory":[[121,3137,50],[122,3019,500]],"inventory_locks":{"121":1}});
        let mut bag = canonical(&state, 0).unwrap();
        let mut next = state.clone();
        assert!(!spend(
            &mut bag,
            &mut next,
            &state,
            input(3137, 121, 50),
            0,
            i64::from(i32::MAX)
        ));
        assert_eq!(next, state);
        assert_eq!(bag.len(), 2);
        assert!(plain_position(&state, input(3137, 121, 50)).is_some());
        assert!(plain_position(&state, input(3137, 153, 50)).is_none());
        assert!(canonical(&json!({"inventory":[[121,3137,1],[121,3019,2]]}), 0).is_none());
        assert!(canonical(&json!({"inventory":[[121,3137,0]]}), 0).is_none());
    }
    fn row(state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 7,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 86,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    #[test]
    fn existing_machine_read_rolls_week_but_preserves_imported_facts() {
        let r = row(
            json!({KEY:{"Week":"20200102","Used":7,"Target":101000747,"Charge":500,"SinceBig":2,"SpecialMade":3}}),
        );
        let m = machine(&r, 1_798_300_800).unwrap();
        assert_eq!(m.used, 0);
        assert_eq!(m.target, 101000747);
        let p = view(&r, 1_798_300_800).unwrap();
        assert_eq!(p.len(), 32);
        assert_eq!(p[17], 0);
        assert_eq!(&p[20..24], &3i32.to_le_bytes());
        assert_eq!(r.state().unwrap()[KEY]["Used"], 7);
        assert!(view(&row(json!({})), 1_798_300_800).is_none());
        for bad in [
            json!(null),
            json!({"Week":"bad","Used":0,"Target":0,"Charge":0,"SinceBig":0,"SpecialMade":0}),
            json!({"Week":"20200102","Used":0,"Target":0,"Charge":1,"SinceBig":0,"SpecialMade":0}),
        ] {
            assert!(validate_row(&row(json!({KEY:bad}))).is_err());
        }
    }
    fn snapshot(bag: Value, soul: i64) -> NativeAccountSnapshot {
        let mut row = row(json!({"inventory":bag,"equipment":[],"marker":7}));
        row.level = 100;
        NativeAccountSnapshot {
            revision: 1,
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row],
            globals: json!({"AccountFixedMaterials":{"synthetic":{"Version":1,"Revision":1,"Counts":[0,0,0,0,0,0,0,0,0,0,soul,0]}},"marker":1}),
        }
    }
    #[test]
    fn plans_preserve_costs_and_fail_full_or_stale() {
        let s = snapshot(json!([[121, 3019, 1500], [147, 10163136, 2]]), 2);
        let p = plan(
            &s,
            &s,
            &s.characters[0],
            NORMAL,
            &[input(3019, 121, 750)],
            1_798_300_800,
        )
        .unwrap()
        .expect("normal exchange");
        assert_eq!(p.changed, [121, 122]);
        assert_eq!(p.next.state().unwrap()["marker"], 7);
        assert_eq!(p.globals, s.globals);
        let f = plan(
            &s,
            &s,
            &s.characters[0],
            FIXED,
            &[input(10163136, 147, 1)],
            1_798_300_800,
        )
        .unwrap()
        .expect("fixed exchange");
        assert_eq!(
            f.globals["AccountFixedMaterials"]["synthetic"]["Counts"][10],
            1
        );
        assert_eq!(
            f.globals["AccountFixedMaterials"]["synthetic"]["Revision"],
            2
        );
        let full = snapshot(
            json!(
                (121..=152)
                    .map(|slot| json!([slot, 3019, 1500]))
                    .collect::<Vec<_>>()
            ),
            2,
        );
        assert!(
            plan(
                &full,
                &full,
                &full.characters[0],
                NORMAL,
                &[input(3019, 121, 750)],
                1_798_300_800
            )
            .unwrap()
            .is_none()
        );
        let no_soul = snapshot(json!([[147, 10163136, 2]]), 0);
        assert!(
            plan(
                &no_soul,
                &no_soul,
                &no_soul.characters[0],
                FIXED,
                &[input(10163136, 147, 1)],
                1_798_300_800
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan(
                &s,
                &no_soul,
                &s.characters[0],
                FIXED,
                &[input(10163136, 147, 1)],
                1_798_300_800
            )
            .is_err()
        );
    }

    fn target_snapshot(role: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 3,
            account: crate::store::AccountRecord {
                id: role.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            globals: json!({"AccountFixedMaterials":{(role.account_id.clone()):{
                "Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]
            }},"AccountCera":{(role.account_id.clone()):0}}),
            characters: vec![role.clone()],
        }
    }

    #[test]
    fn first_target_only_preserves_actual_role_and_all_77_source_choices() {
        // Exact direct source rows from fd72 EpicProductionCN.Pvf.cs
        // (all sixteen original job lists, including shared job models).
        let source: &[&[i64]] = &[
            &[101000747, 101010883, 101020693, 101030760, 101040510],
            &[102000532, 102010595, 102020501, 102030501, 102040566],
            &[104000567, 104010554, 104020551, 104030555, 104040571],
            &[106000518, 106010546, 106020591, 106030623, 106040488],
            &[108000520, 108010509, 108020427, 108030530, 108040478],
            &[104000567, 104010554, 104020551, 104030555, 104040571],
            &[109000488, 109010446, 109030338, 109040321],
            &[102000532, 102010595, 102020501, 102030501, 102040566],
            &[106000518, 106010546, 106020591, 106030623, 106040488],
            &[101000747, 101010883, 101020693, 101030760, 101040510],
            &[106000518, 106010546, 106020591, 106030623, 106040488],
            &[101000747, 101010883, 101020693, 101030760, 101040510],
            &[101000747, 101010883, 101020693, 101030760, 101040510],
            &[114000243, 114010226, 114020124, 114030115],
            &[108000520, 108010509, 108020427, 108030530, 108040478],
            &[116000143, 116010124, 116020124, 116030154],
        ];
        assert_eq!(CHOICES, source);
        assert_eq!(source.iter().map(|row| row.len()).sum::<usize>(), 77);
        let now = 1_798_300_800;
        for (job, choices) in source.iter().enumerate() {
            for &target in *choices {
                let mut old =
                    row(json!({"inventory":[[121,3019,7]],"gold":1,"cera":0,"other":"keep"}));
                old.level = 55;
                old.job = job as u8;
                let snap = target_snapshot(&old);
                let next = target_plan(&snap, &snap, &old, target, now)
                    .unwrap()
                    .unwrap();
                let mut state = next.state().unwrap();
                let m = state.as_object_mut().unwrap().remove(KEY).unwrap();
                assert_eq!(state, old.state().unwrap());
                assert_eq!(m["Target"], target);
                assert_eq!(m["Charge"], 0);
                assert_eq!(m["Used"], 0);
                assert_eq!(m["SinceBig"], 0);
                assert_eq!(m["SpecialMade"], 0);
                let p = view(&next, now).unwrap();
                assert_eq!(&p[8..12], &(target as i32).to_le_bytes());
                let next_snap = target_snapshot(&next);
                assert!(
                    target_plan(&next_snap, &next_snap, &next, target, now)
                        .unwrap()
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn target_selection_refuses_stale_wrong_owner_level_and_malformed_machine_or_bag() {
        let now = 1_798_300_800;
        let target = 101000747;
        let mut valid = row(json!({"inventory":[],"gold":0,"cera":0}));
        valid.level = 55;
        let snap = target_snapshot(&valid);
        assert!(
            target_plan(&snap, &snap, &valid, 102000532, now)
                .unwrap()
                .is_none()
        );
        for wrong in [54_u8, 1] {
            let mut low = valid.clone();
            low.level = wrong;
            let snapshot = target_snapshot(&low);
            assert!(
                target_plan(&snapshot, &snapshot, &low, target, now)
                    .unwrap()
                    .is_none()
            );
        }
        let mut wrong = snap.clone();
        wrong.account.id = "fixture-foreign".into();
        assert!(target_plan(&wrong, &snap, &valid, target, now).is_err());
        let mut stale = snap.clone();
        stale.globals["AccountFixedMaterials"]["synthetic"]["Revision"] = json!(1);
        assert!(target_plan(&snap, &stale, &valid, target, now).is_err());
        let mut stale = snap.clone();
        stale.characters[0].state_json = json!({"inventory":[],"gold":1,"cera":0}).to_string();
        assert!(target_plan(&snap, &stale, &valid, target, now).is_err());
        for state in [
            json!({"inventory":[],"epic_production":{"Week":"","Used":0,"Target":0,"Charge":1,"SinceBig":0,"SpecialMade":0}}),
            json!({"inventory":[[121,3019,0]]}),
            json!({"inventory":[[121,3019,1],[121,3019,1]]}),
        ] {
            let mut bad = valid.clone();
            bad.state_json = state.to_string();
            let snapshot = target_snapshot(&bad);
            assert!(!matches!(
                target_plan(&snapshot, &snapshot, &bad, target, now),
                Ok(Some(_))
            ));
        }
    }
}
