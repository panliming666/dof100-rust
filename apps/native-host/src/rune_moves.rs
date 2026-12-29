//! Native list-46 stone/rune operations preserve each individual copy and socket set.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Data {
    source_commit: String,
    entries: Vec<[u32; 8]>,
    rarity5: BTreeSet<u32>,
}
struct Catalog {
    data: Data,
    by_id: BTreeMap<u32, [u32; 8]>,
}
impl Catalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static C: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        C.get_or_init(|| {
            let txt = include_str!("../resources/native-entry/rune-moves.b64")
                .lines()
                .collect::<String>();
            let compressed = STANDARD.decode(txt).map_err(|_| invalid())?;
            let mut raw = Vec::new();
            flate2::read::GzDecoder::new(compressed.as_slice())
                .take(2_000_001)
                .read_to_end(&mut raw)
                .map_err(|_| invalid())?;
            if raw.len() > 2_000_000 {
                return Err(invalid());
            }
            let data: Data = serde_json::from_slice(&raw).map_err(|_| invalid())?;
            let by_id = data
                .entries
                .iter()
                .map(|v| (v[0], *v))
                .collect::<BTreeMap<_, _>>();
            if data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || data.entries.len() != 17972
                || by_id.len() != 17972
                || data.rarity5.len() != 24438
                || data
                    .entries
                    .iter()
                    .any(|v| v[0] == 0 || v[1] > 2 || v[3] >= 16 || v[7] > 5)
            {
                return Err(invalid());
            }
            Ok(Self { data, by_id })
        })
        .as_ref()
        .map_err(|e| *e)
    }
    fn entry(&self, id: u32) -> Option<&[u32; 8]> {
        self.by_id.get(&id)
    }
    fn rune(&self, id: u32) -> bool {
        matches!(id,10321814..=10321833|10324860..=10324899|10600191..=10601510|10601706..=10607570|10607586..=10612565|10612806..=10616875|10616896..=10617155|10617436..=10617695)
            || id >= 400000000 && self.entry(id).is_some_and(|v| v[1] == 0)
    }
    fn stone(&self, id: u32) -> bool {
        matches!(id,100400000|100400002..=100400611|100400617..=100401470)
            || (400400000..400401000).contains(&id)
                && self.entry(id).is_some_and(|v| matches!(v[1], 1 | 2))
    }
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<(&'static [[u32; 8]], &'static BTreeSet<u32>), StoreError> {
    let data = &Catalog::pinned()?.data;
    Ok((&data.entries, &data.rarity5))
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
struct CopyRow {
    slot: i32,
    item: u32,
    sockets: Option<String>,
}
impl CopyRow {
    fn bytes(&self) -> Result<Vec<u8>, StoreError> {
        self.sockets.as_ref().map_or_else(
            || Ok(Vec::new()),
            |v| STANDARD.decode(v).map_err(|_| invalid()),
        )
    }
}
fn read(state: &Value, key: &str) -> Result<Vec<CopyRow>, StoreError> {
    state.get(key).filter(|v| !v.is_null()).map_or_else(
        || Ok(Vec::new()),
        |v| serde_json::from_value(v.clone()).map_err(|_| invalid()),
    )
}
fn at(items: &[CopyRow], slot: i32) -> Option<&CopyRow> {
    items.iter().find(|v| v.slot == slot)
}
fn take(items: &mut Vec<CopyRow>, slot: i32) -> Option<CopyRow> {
    items
        .iter()
        .position(|v| v.slot == slot)
        .map(|i| items.remove(i))
}
fn free(items: &[CopyRow], start: i32, end: i32) -> Option<i32> {
    (start..=end).find(|s| at(items, *s).is_none())
}
fn unique(items: &[CopyRow]) -> bool {
    items.iter().map(|v| v.slot).collect::<BTreeSet<_>>().len() == items.len()
}
fn same(a: Option<&CopyRow>, b: Option<&CopyRow>) -> Result<bool, StoreError> {
    match (a, b) {
        (None, None) => Ok(true),
        (Some(a), Some(b)) => Ok(a.item == b.item && a.bytes()? == b.bytes()?),
        _ => Ok(false),
    }
}
fn copies(bag: &[CopyRow], worn: &[CopyRow]) -> Result<Vec<(u32, Vec<u8>)>, StoreError> {
    let mut keys = bag
        .iter()
        .chain(worn)
        .map(|v| Ok((v.item, v.bytes()?)))
        .collect::<Result<Vec<_>, StoreError>>()?;
    keys.sort_unstable();
    Ok(keys)
}
fn code(code: u32, row: Option<&CopyRow>) -> bool {
    (if code == u32::MAX { 0 } else { code }) == row.map_or(0, |r| r.item)
}
fn own(row: &CharacterRecord, rule: &[u32; 8]) -> Result<bool, StoreError> {
    let branch = if matches!(row.job, 9 | 10) {
        0
    } else {
        crate::skills::normalized_grow(row)? & 15
    };
    Ok(u32::from(row.job) == rule[3]
        && u32::from(branch) == rule[4]
        && u32::from(row.level) >= rule[6])
}
fn can_wear(
    row: &CharacterRecord,
    state: &Value,
    cat: &Catalog,
    worn: &[CopyRow],
    item: &CopyRow,
    now: i64,
) -> Result<bool, StoreError> {
    let Some(rule) = cat.entry(item.item).filter(|r| r[1] != 0) else {
        return Ok(false);
    };
    let sockets = item.bytes()?;
    if !own(row, rule)?
        || sockets.len() != 3
        || sockets.iter().any(|v| !(1..=5).contains(v))
        || sockets.iter().collect::<BTreeSet<_>>().len() != 3
    {
        return Ok(false);
    }
    if state
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|v| {
            let Some(slot) = v.get(0).and_then(Value::as_i64) else {
                return false;
            };
            let Some(id) = v
                .get(1)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
            else {
                return false;
            };
            (11..=23).contains(&slot)
                && cat.data.rarity5.contains(&id)
                && !crate::craft::growth_expired(state, 65536 + slot as i32, i64::from(id), now)
        })
    {
        return Ok(false);
    }
    Ok(!worn.iter().any(|v| {
        v.slot != item.slot
            && cat
                .entry(v.item)
                .is_some_and(|other| other[3..6] == rule[3..6])
    }))
}
fn can_set(
    row: &CharacterRecord,
    state: &Value,
    cat: &Catalog,
    bag: &[CopyRow],
    worn: &[CopyRow],
    item: &CopyRow,
    now: i64,
) -> Result<bool, StoreError> {
    let Some(rule) = cat.entry(item.item).filter(|r| r[1] == 0) else {
        return Ok(false);
    };
    if !own(row, rule)? {
        return Ok(false);
    }
    let group = (item.slot - 320) / 3;
    let Some(parent) = at(worn, 34 + group) else {
        return Ok(false);
    };
    if !can_wear(row, state, cat, worn, parent, now)? {
        return Ok(false);
    }
    Ok(!bag.iter().any(|v| {
        v.slot != item.slot
            && v.slot >= 320
            && (v.slot - 320) / 3 == group
            && cat
                .entry(v.item)
                .is_some_and(|r| r[3..6] == rule[3..6] && r[7] == rule[7])
    }))
}
#[derive(Clone, Copy)]
pub(crate) enum Request {
    Move {
        from: u8,
        source: u16,
        first: u32,
        to: u8,
        target: u16,
        second: u32,
        count: u32,
    },
    Socket {
        remove: bool,
        socket: u16,
        bag: u16,
        item: u32,
    },
}
fn u16at(body: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(body.get(i..i + 2)?.try_into().ok()?))
}
fn u32at(body: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(i..i + 4)?.try_into().ok()?))
}
pub(crate) fn parse_move(body: &[u8]) -> Option<Request> {
    if body.len() != 28 {
        return None;
    }
    let (from, to) = (body[0], body[11]);
    let (source, target) = (u16at(body, 1)?, u16at(body, 12)?);
    let supported = match (from, to) {
        (46, 46) => true,
        (46, 3 | 17) => (34..=36).contains(&target) || target == u16::MAX,
        (3 | 17, 46) => (34..=36).contains(&source),
        _ => false,
    };
    if !supported {
        return None;
    }
    Some(Request::Move {
        from,
        source,
        first: u32at(body, 3)?,
        to,
        target,
        second: u32at(body, 14)?,
        count: u32at(body, 7)?,
    })
}
pub(crate) fn parse_socket(op: u16, body: &[u8]) -> Option<Request> {
    let remove = op == 1652;
    if body.len() != if remove { 2 } else { 8 } {
        return None;
    }
    Some(Request::Socket {
        remove,
        socket: u16at(body, 0)?,
        bag: if remove { u16::MAX } else { u16at(body, 2)? },
        item: if remove { 0 } else { u32at(body, 4)? },
    })
}
fn change_bag(
    bag: &mut Vec<CopyRow>,
    source: i32,
    target: i32,
    first: Option<u32>,
    second: Option<u32>,
) -> Option<(i32, u32)> {
    if !(0..=328).contains(&source) || target == source {
        return None;
    }
    let automatic = target == i32::from(u16::MAX);
    let target = if automatic {
        if source < 80 {
            free(bag, 0, 79)?
        } else {
            free(bag, 80, 319)?
        }
    } else {
        target
    };
    if !(0..=328).contains(&target) || (target < 80) != (source < 80) {
        return None;
    }
    let incoming = at(bag, source)?;
    if first.is_some_and(|c| c != incoming.item)
        || !automatic && second.is_some_and(|c| !code(c, at(bag, target)))
    {
        return None;
    }
    let mut incoming = take(bag, source)?;
    let item = incoming.item;
    if let Some(mut old) = take(bag, target) {
        old.slot = source;
        bag.push(old)
    }
    incoming.slot = target;
    bag.push(incoming);
    Some((target, item))
}
fn change_worn(
    bag: &mut Vec<CopyRow>,
    worn: &mut Vec<CopyRow>,
    off: bool,
    source: i32,
    target: i32,
    first: u32,
    second: u32,
) -> Option<(i32, u32)> {
    let automatic = target == i32::from(u16::MAX);
    let target = if automatic {
        if off {
            free(bag, 0, 79)?
        } else {
            free(worn, 34, 36)?
        }
    } else {
        target
    };
    let (slot, body) = if off {
        (target, source)
    } else {
        (source, target)
    };
    if !(0..=79).contains(&slot) || !(34..=36).contains(&body) {
        return None;
    }
    let incoming = at(bag, slot);
    let outgoing = at(worn, body);
    let (a, b) = if off {
        (outgoing, incoming)
    } else {
        (incoming, outgoing)
    };
    let item = a.filter(|v| v.item == first)?.item;
    if !automatic && !code(second, b) {
        return None;
    }
    let incoming = take(bag, slot);
    let outgoing = take(worn, body);
    if let Some(mut old) = outgoing {
        old.slot = slot;
        bag.push(old)
    }
    if let Some(mut old) = incoming {
        old.slot = body;
        worn.push(old)
    } else {
        let attached = bag
            .iter()
            .filter(|r| r.slot >= 320 && (r.slot - 320) / 3 == body - 34)
            .map(|r| r.slot)
            .collect::<Vec<_>>();
        for slot in attached {
            let dest = free(bag, 80, 319)?;
            let mut rune = take(bag, slot)?;
            rune.slot = dest;
            bag.push(rune);
        }
    }
    Some((target, item))
}
struct Plan {
    row: CharacterRecord,
    dest: u16,
    item: u32,
}
fn plan(row: &CharacterRecord, request: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    let cat = Catalog::pinned()?;
    let mut state = row.state()?;
    let old_bag = read(&state, "talisman_inventory")?;
    let old_worn = read(&state, "worn_talisman")?;
    if !unique(&old_bag) || !unique(&old_worn) {
        return Ok(None);
    }
    let mut bag = old_bag.clone();
    let mut worn = old_worn.clone();
    let changed = match request {
        Request::Move {
            from,
            source,
            first,
            to,
            target,
            second,
            count,
        } => {
            if count > 1 {
                return Ok(None);
            }
            if from == 46 && to == 46 {
                change_bag(
                    &mut bag,
                    source.into(),
                    target.into(),
                    Some(first),
                    Some(second),
                )
            } else {
                change_worn(
                    &mut bag,
                    &mut worn,
                    matches!(from, 3 | 17),
                    source.into(),
                    target.into(),
                    first,
                    second,
                )
            }
        }
        Request::Socket {
            remove,
            socket,
            bag: src,
            item,
        } => {
            if !(320..=328).contains(&socket) || !remove && !(80..320).contains(&src) {
                return Ok(None);
            }
            if remove {
                change_bag(&mut bag, socket.into(), u16::MAX.into(), None, None)
            } else {
                change_bag(&mut bag, src.into(), socket.into(), Some(item), None)
            }
        }
    };
    let Some((dest, item)) = changed else {
        return Ok(None);
    };
    if !unique(&bag)
        || !unique(&worn)
        || bag.iter().any(|r| match r.slot {
            0..=79 => !cat.stone(r.item),
            80..=328 => !cat.rune(r.item),
            _ => true,
        })
        || worn
            .iter()
            .any(|r| !(34..=36).contains(&r.slot) || !cat.stone(r.item))
        || copies(&bag, &worn)? != copies(&old_bag, &old_worn)?
    {
        return Ok(None);
    }
    for stone in &worn {
        if !same(Some(stone), at(&old_worn, stone.slot))?
            && !can_wear(row, &state, cat, &worn, stone, now)?
        {
            return Ok(None);
        }
    }
    for rune in bag.iter().filter(|v| v.slot >= 320) {
        let parent = 34 + (rune.slot - 320) / 3;
        if (!same(Some(rune), at(&old_bag, rune.slot))?
            || !same(at(&old_worn, parent), at(&worn, parent))?)
            && !can_set(row, &state, cat, &bag, &worn, rune, now)?
        {
            return Ok(None);
        }
    }
    state["talisman_inventory"] = serde_json::to_value(&bag).map_err(|_| invalid())?;
    state["worn_talisman"] = serde_json::to_value(&worn).map_err(|_| invalid())?;
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(Plan {
        row: next,
        dest: dest as u16,
        item,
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
fn reject(op: u16, request: Option<Request>, invalid_session: bool) -> Outcome {
    let body = match request {
        Some(Request::Move {
            from, to, first, ..
        }) => {
            let mut body = vec![0, 2, 0, from, to];
            body.extend(first.to_le_bytes());
            body
        }
        _ => vec![0, if invalid_session { 20 } else { 23 }, 0],
    };
    Outcome {
        prepared: None,
        packets: vec![packet(1, op, body)],
    }
}
fn worn_empty(slot: u16) -> Vec<u8> {
    let mut body = vec![3, 1, 0];
    let mut row = [0; 153];
    row[..2].copy_from_slice(&slot.to_le_bytes());
    row[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
    body.extend(row);
    body
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    op: u16,
    request: Option<Request>,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let deny = || reject(op, request, false);
    let Some(request) = request else {
        return Ok(reject(op, None, true));
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(reject(op, Some(request), true));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(deny());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(deny());
    }
    let Some(plan) = plan(&row, request, c.now)? else {
        return Ok(deny());
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let worn = crate::medal_rune::worn_updates(&saved.character)?;
    let mut packets = Vec::new();
    let list = crate::medal_rune::talisman_inventory(&saved.character)?;
    match request {
        Request::Move {
            from, source, to, ..
        } => {
            let mut ack = vec![1, from];
            ack.extend(source.to_le_bytes());
            ack.extend(1u32.to_le_bytes());
            ack.push(to);
            ack.extend(plan.dest.to_le_bytes());
            packets.push(packet(1, 19, ack));
            packets.push(packet(0, 13, list));
            if from == 46 && to == 46 {
                for body in worn {
                    let slot = u16at(&body, 3).ok_or_else(invalid)?;
                    if source >= 320 && 34 + (source - 320) / 3 == slot
                        || plan.dest >= 320 && 34 + (plan.dest - 320) / 3 == slot
                    {
                        packets.push(packet(0, 14, body))
                    }
                }
            } else {
                let slot = if from == 46 { plan.dest } else { source };
                let body = worn
                    .into_iter()
                    .find(|v| u16at(v, 3) == Some(slot))
                    .unwrap_or_else(|| worn_empty(slot));
                packets.push(packet(0, 14, body));
            }
        }
        Request::Socket { remove, socket, .. } => {
            packets.push(packet(0, 13, list));
            if let Some(body) = worn
                .into_iter()
                .find(|v| u16at(v, 3) == Some(34 + (socket - 320) / 3))
            {
                packets.push(packet(0, 14, body))
            }
            let mut ack = vec![1];
            ack.extend(socket.to_le_bytes());
            if !remove {
                ack.extend(plan.item.to_le_bytes())
            }
            packets.push(packet(1, op, ack));
        }
    }
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

/// Sort only the existing ordinary list-46 rows. No socket or worn slot is
/// relocated, and no attached metadata is interpreted as a new asset.
pub(crate) fn sort_request(body: &[u8]) -> Option<Option<u32>> {
    fn field(body: &[u8], at: &mut usize, tag: u8) -> Option<u32> {
        if *body.get(*at)? != tag {
            return None;
        }
        *at += 1;
        let mut value = 0;
        for shift in [0, 7, 14, 21, 28] {
            let byte = *body.get(*at)?;
            *at += 1;
            if shift == 28 && byte > 15 {
                return None;
            }
            value |= u32::from(byte & 127) << shift;
            if byte < 128 {
                return Some(value);
            }
        }
        None
    }
    if !(10..=22).contains(&body.len())
        || u32::from_le_bytes(body[..4].try_into().ok()?) as usize != body.len() - 4
    {
        return None;
    }
    let mut at = 4;
    if field(body, &mut at, 16) != Some(46) {
        return None;
    }
    Some((|| {
        field(body, &mut at, 24)?;
        let order = field(body, &mut at, 32)?;
        (at == body.len()).then_some(order)
    })())
}

fn sort_ack(ok: bool) -> EntryPacket {
    let mut b = vec![u8::from(ok)];
    if !ok {
        b.extend(0u16.to_le_bytes());
    }
    b.extend(4u32.to_le_bytes());
    b.extend([8, 46, 16, 0]);
    packet(1, 20, b)
}

fn ordinary_sort_row(row: &CopyRow, cat: &Catalog, stone: bool) -> bool {
    let Some(rule) = cat.entry(row.item) else {
        return false;
    };
    let Ok(bytes) = row.bytes() else {
        return false;
    };
    if stone {
        cat.stone(row.item)
            && matches!(rule[1], 1 | 2)
            && bytes.len() == 3
            && bytes.iter().all(|v| (1..=5).contains(v))
            && bytes.iter().collect::<BTreeSet<_>>().len() == 3
    } else {
        cat.rune(row.item) && rule[1] == 0 && bytes.is_empty()
    }
}

fn sort_plan(row: &CharacterRecord) -> Result<Option<CharacterRecord>, StoreError> {
    let mut state = row.state()?;
    let cat = Catalog::pinned()?;
    // The source sort has no lock migration contract for this list;
    // leave any explicitly recorded or ambiguous lock state untouched.
    if [
        "inventory_locks",
        "equipment_lock",
        "sort_lock",
        "talisman_locks",
        "rune_locks",
    ]
    .iter()
    .any(|name| {
        state
            .get(*name)
            .is_some_and(|v| !v.is_null() && v.as_object().is_none_or(|m| !m.is_empty()))
    }) {
        return Ok(None);
    }
    let bag = read(&state, "talisman_inventory")?;
    let worn = read(&state, "worn_talisman")?;
    // Require the exact ordinary persisted schema. Reject unknown per-copy
    // fields instead of silently dropping them during canonical serialization.
    for (key, rows) in [("talisman_inventory", &bag), ("worn_talisman", &worn)] {
        if let Some(raw) = state.get(key).filter(|v| !v.is_null()) {
            if *raw != serde_json::to_value(rows).map_err(|_| invalid())? {
                return Ok(None);
            }
        }
    }
    if !unique(&bag)
        || !unique(&worn)
        || bag.iter().any(|r| match r.slot {
            0..=79 => !ordinary_sort_row(r, cat, true),
            80..=328 => !ordinary_sort_row(r, cat, false),
            _ => true,
        })
        || worn
            .iter()
            .any(|r| !(34..=36).contains(&r.slot) || !ordinary_sort_row(r, cat, true))
    {
        return Ok(None);
    }
    let mut result = bag
        .iter()
        .filter(|r| r.slot >= 320)
        .cloned()
        .collect::<Vec<_>>();
    for (lo, hi) in [(0, 80), (80, 320)] {
        let mut group = bag
            .iter()
            .filter(|r| (lo..hi).contains(&r.slot))
            .cloned()
            .collect::<Vec<_>>();
        group.sort_by_key(|r| r.item);
        for (i, mut r) in group.into_iter().enumerate() {
            r.slot = lo + i32::try_from(i).map_err(|_| invalid())?;
            result.push(r);
        }
    }
    if !unique(&result) || copies(&result, &worn)? != copies(&bag, &worn)? {
        return Ok(None);
    }
    state["talisman_inventory"] = serde_json::to_value(result).map_err(|_| invalid())?;
    state["worn_talisman"] = serde_json::to_value(worn).map_err(|_| invalid())?;
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}

pub(crate) fn execute_sort(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    order: Option<u32>,
    c: Context<'_>,
) -> Result<Option<crate::personal_cargo_sort::SortResult>, StoreError> {
    use crate::personal_cargo_sort::SortResult;
    let deny = || {
        Some(SortResult {
            prepared: None,
            packets: vec![sort_ack(false)],
        })
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town" && order == Some(0))
    else {
        return Ok(deny());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == selected.id && v.account_id == selected.account_id)
    else {
        return Ok(deny());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(deny());
    }
    let plan = match sort_plan(&row) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(deny()),
        Err(e) => return Err(e),
    };
    let list = crate::medal_rune::talisman_inventory(&plan)?;
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &plan).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now)
        })?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    Ok(Some(SortResult {
        prepared: Some(saved),
        packets: vec![packet(0, 13, list), sort_ack(true)],
    }))
}

#[cfg(test)]
mod ordinary_sort_tests {
    use super::*;
    use serde_json::json;
    fn row(state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "unit-fixture".into(),
            slot: 0,
            name: "排序".into(),
            level: 100,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    fn fixture() -> Value {
        json!({"talisman_inventory":[
            {"Slot":11,"Item":100400003,"Sockets":"AgME"},
            {"Slot":7,"Item":100400002,"Sockets":"AwQF"},
            {"Slot":3,"Item":100400002,"Sockets":"AQID"},
            {"Slot":102,"Item":10605129,"Sockets":""},
            {"Slot":99,"Item":10605126,"Sockets":""},
            {"Slot":320,"Item":10605126,"Sockets":""}
        ],"worn_talisman":[{"Slot":34,"Item":100400002,"Sockets":"AQID"}]})
    }
    #[test]
    fn ordinary_rune_sort_keeps_copies() {
        let before = fixture();
        let after = sort_plan(&row(before.clone()))
            .unwrap()
            .unwrap()
            .state()
            .unwrap();
        assert_eq!(after["worn_talisman"], before["worn_talisman"]);
        let bag = after["talisman_inventory"].as_array().unwrap();
        assert_eq!(
            bag.iter()
                .map(|r| r["Slot"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            vec![320, 0, 1, 2, 80, 81]
        );
        assert_eq!(bag[1]["Sockets"], "AwQF");
        assert_eq!(bag[2]["Sockets"], "AQID");
        assert_eq!(bag[4]["Item"], 10605126);
        assert_eq!(
            sort_plan(&row(after.clone()))
                .unwrap()
                .unwrap()
                .state()
                .unwrap(),
            after
        );
    }
    #[test]
    fn ordinary_rune_sort_rejects_uncertain_state() {
        let mut locked = fixture();
        locked["inventory_locks"] = json!({"3014663":true});
        assert!(sort_plan(&row(locked)).unwrap().is_none());
        let mut extra = fixture();
        extra["talisman_inventory"][0]["Unknown"] = json!(1);
        assert!(sort_plan(&row(extra)).unwrap().is_none());
        let mut unknown = fixture();
        unknown["talisman_inventory"][0]["Item"] = json!(1);
        assert!(sort_plan(&row(unknown)).unwrap().is_none());
        let mut dup = fixture();
        dup["talisman_inventory"][0]["Slot"] = json!(7);
        assert!(sort_plan(&row(dup)).unwrap().is_none());
        assert_eq!(
            sort_request(&[6, 0, 0, 0, 16, 46, 24, 0, 32, 0]),
            Some(Some(0))
        );
    }
}

#[cfg(test)]
mod source_type_tests {
    use super::*;

    #[test]
    fn original_complete_known_rune_and_talisman_type_observation() {
        // Static type-only classification, not possession, usable slot,
        // learning/skill qualification or a new equipment item. Legacy holes
        // remain absent from the actual RuneBook entry lookup.
        fn mix(digest: &mut u64, value: u32) {
            for byte in value.to_le_bytes() {
                *digest = (*digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        let catalogue = Catalog::pinned().unwrap();
        let medal = crate::medal_rune::MedalRuneCatalog::pinned().unwrap();
        let expected_modern =
            crate::medal_rune::MedalRuneCatalog::metadata().unwrap()["ModernTalismans"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| u32::try_from(item.as_u64().unwrap()).unwrap())
                .collect::<BTreeSet<_>>();
        assert_eq!(expected_modern.len(), 48);
        assert_eq!(catalogue.data.entries.len(), 17_972);
        let ranges = [
            (10_321_814, 10_321_833),
            (10_324_860, 10_324_899),
            (10_600_191, 10_601_510),
            (10_601_706, 10_607_570),
            (10_607_586, 10_612_565),
            (10_612_806, 10_616_875),
            (10_616_896, 10_617_155),
            (10_617_436, 10_617_695),
            (100_400_000, 100_400_000),
            (100_400_002, 100_400_611),
            (100_400_617, 100_401_470),
            (400_400_000, 400_400_999),
        ];
        let mut probes: BTreeSet<u32> = catalogue.data.entries.iter().map(|row| row[0]).collect();
        for (start, end) in ranges {
            probes.extend(start..=end);
            probes.insert(start - 1);
            probes.insert(end + 1);
        }
        probes.extend([0, u32::MAX, 399_999_999, 400_000_000, 400_000_001]);
        assert_eq!(probes.len(), 19_328);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut known_rune = 0;
        let mut known_stone = 0;
        let mut known_other = 0;
        let mut type_only_rune = 0;
        let mut type_only_stone = 0;
        let mut unknown_neither = 0;
        let mut actual_modern = BTreeSet::new();
        for item in probes {
            let entry = catalogue.entry(item);
            let rune = catalogue.rune(item);
            let stone = catalogue.stone(item);
            assert_eq!(stone, medal.source_type_talisman_for_test(item));
            assert!(!(rune && stone));
            match (entry.is_some(), rune, stone) {
                (true, true, false) => known_rune += 1,
                (true, false, true) => known_stone += 1,
                (true, false, false) => known_other += 1,
                (false, true, false) => type_only_rune += 1,
                (false, false, true) => type_only_stone += 1,
                (false, false, false) => unknown_neither += 1,
                _ => unreachable!("original mutually exclusive observations"),
            }
            if stone && (400_400_000..400_401_000).contains(&item) {
                actual_modern.insert(item);
            }
            for value in [
                item,
                u32::from(entry.is_some()),
                entry.map_or(u32::MAX, |row| row[1]),
                u32::from(rune),
                u32::from(stone),
            ] {
                mix(&mut digest, value);
            }
        }
        assert_eq!(known_rune, 16_460);
        assert_eq!(known_stone, 1_512);
        assert_eq!(known_other, 0);
        assert_eq!(type_only_rune, 375);
        assert_eq!(type_only_stone, 1);
        assert_eq!(unknown_neither, 980);
        assert_eq!(actual_modern, expected_modern);
        assert_eq!(format!("{digest:016x}"), "f4abe56f49e31cb6");
    }
}

#[cfg(test)]
mod upgrade_observation_tests {
    use super::*;
    use dof100_domain::native_rune_upgrade_observation::observe_upgrade_target;

    #[test]
    fn original_rune_upgrade_mapping_matrix() {
        let (entries, _) = metadata().unwrap();
        assert_eq!(entries.len(), 17_972);
        let by_id = entries
            .iter()
            .map(|row| (row[0], row))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(by_id.len(), entries.len());
        let mut digest = 14_695_981_039_346_656_037u64;
        let (mut stones, mut runes, mut absent) = (0, 0, 0);
        for (id, row) in by_id {
            let target = observe_upgrade_target(row, entries);
            match (row[1], row[2], target) {
                (1, 3, Some(_)) => stones += 1,
                (0, 2, Some(_)) => runes += 1,
                (1, 3, None) | (0, 2, None) => panic!("source upgrade missing"),
                (_, _, None) => absent += 1,
                _ => panic!("unsupported source family or rarity"),
            }
            for value in [id, target.map_or(0, |item| item[0])] {
                for byte in value.to_le_bytes() {
                    digest = (digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
                }
            }
        }
        assert_eq!((stones, runes, absent), (315, 4115, 13_542));
        assert_eq!(format!("{digest:016x}"), "51e301483dfdf8f2");
    }
}

#[cfg(test)]
mod reroll_observation_tests {
    use super::*;
    use dof100_domain::native_rune_reroll_observation::{RerollShape, observe_reroll_shape};

    #[test]
    fn original_rune_reroll_shape_matrix() {
        let (entries, _) = metadata().unwrap();
        let by_id = entries
            .iter()
            .map(|row| (row[0], row))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(by_id.len(), 17_972);
        let mut count = [0u32; 3];
        let mut digest = 14_695_981_039_346_656_037u64;
        for (id, row) in by_id {
            let result = observe_reroll_shape(Some(row), &[5, 1, 3]);
            let class = match result {
                RerollShape::Unsupported => 0,
                RerollShape::RetuneOnly => 1,
                RerollShape::ReforgeAndRetune => 2,
            };
            assert_eq!(
                class,
                if matches!(row[2], 2 | 3) && row[1] != 0 {
                    if row[1] == 1 { 2 } else { 1 }
                } else {
                    0
                }
            );
            count[class as usize] += 1;
            for invalid in [&[][..], &[2, 3, 2][..], &[1, 2, 0][..], &[1, 2, 3, 4][..]] {
                assert_eq!(
                    observe_reroll_shape(Some(row), invalid),
                    RerollShape::Unsupported
                );
            }
            for value in [id, class] {
                for byte in value.to_le_bytes() {
                    digest = (digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
                }
            }
        }
        assert_eq!(count, [16_460, 882, 630]);
        assert_eq!(format!("{digest:016x}"), "62ab962b8c64035c");
        println!(
            "RUST_RUNE_REROLL_SHAPE_PASS descriptors=17972 unsupported={} retune-only={} both={} digest={digest:016x} no-state=true no-db=true",
            count[0], count[1], count[2]
        );
    }
}
