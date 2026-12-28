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
