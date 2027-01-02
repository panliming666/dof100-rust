//! fd72 source bag equipment/position protection and ordered restoration.
//! These records protect existing positions; no item or account right is granted.
mod catalog;
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};

pub const EQUIPMENT: &str = "equipment_lock";
pub const POSITION: &str = "sort_lock";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub opcode: u16,
    pub slot: u16,
}
pub fn request(opcode: u16, body: &[u8]) -> Option<Request> {
    if !matches!(opcode, 267 | 268 | 705 | 706)
        || !(body.len() == 3 || body.len() == if opcode == 268 { 16 } else { 8 })
        || body[0] != 0
        || body[3..].iter().any(|&value| value != 0)
    {
        return None;
    }
    Some(Request {
        opcode,
        slot: u16::from_le_bytes([body[1], body[2]]),
    })
}
pub fn reply(slot: u16) -> Vec<u8> {
    vec![1, 0, slot as u8, (slot >> 8) as u8, 0, 0, 0, 0]
}
pub fn lock_state(slot: u16, locked: bool) -> Vec<u8> {
    vec![
        1,
        0,
        0,
        slot as u8,
        (slot >> 8) as u8,
        u8::from(locked),
        0,
        0,
    ]
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

#[derive(Clone, Debug)]
pub enum Plan {
    Reject,
    /// No catalogue claim is made for this already-held item.
    Unmapped(i64),
    Keep,
    Save(CharacterRecord),
}

/// Existing verified item families only. None is an implementation boundary,
/// not a claim that the original source rejected an unknown item.
pub fn known_category(item: i64) -> Result<Option<(i32, i32)>, StoreError> {
    // Prefer the category that actually issued the reward in the growth
    // profile. The older protection catalog predates the starter package.
    if crate::campaign86::k_profile() {
        if let Ok(id) = u32::try_from(item)
            && let Some(range) = crate::game::item_categories::story86_category(id)
        {
            return Ok(Some(range));
        }
        if let Some((start, _)) = crate::main_bag_moves::growth_stack(item) {
            return Ok(Some((start, start + 55)));
        }
        if matches!(item, 498000001..=498000008) || crate::starter86::is_box(item) {
            return Ok(Some((65, 120)));
        }
        if crate::ordinary_gear_wear::staged_instance(item) {
            return Ok(Some((9, 64)));
        }
    }
    if let Some(range) = catalog::lookup(item)? {
        return Ok(Some(range));
    }
    if let Some(range) =
        crate::skill_switch_projection::SkillSwitchCatalog::pinned()?.known_equipment_range(item)
    {
        return Ok(Some(range));
    }
    if crate::main_bag_moves::durable_charm(item) {
        return Ok(Some((9, 64)));
    }
    if let Some(rule) = crate::plain_material_catalog::lookup(item) {
        return Ok(Some((rule.start, rule.start + 55)));
    }
    Ok(match item {
        1 => Some((1, 1)),
        // Already-held ordinary recovery/custody templates, independently
        // verified by the existing C19/C40/C44 routes. No grant occurs here.
        8 | 68 | 110 | 1065 | 1107 | 1110 | 1111 | 1113 | 1116 | 1117 | 6002 | 6004 | 8474
        | 2660671 | 10302653 => Some((65, 120)),
        _ => None,
    })
}

/// An explicit growth drag may take a validated sort pin along with its item.
/// Craft/inventory protection still applies, and automatic sorting still sees
/// every pin. Only the in-memory candidate is modified until the C19 commits.
pub(crate) fn take_drag_pin(state: &mut serde_json::Value, slot: u16, item: i64) -> bool {
    if !crate::campaign86::k_profile() || item <= 0 {
        return false;
    }
    let key = slot.to_string();
    let Some(pins) = state
        .get_mut(POSITION)
        .and_then(serde_json::Value::as_object_mut)
    else {
        return false;
    };
    if pins.get(&key).and_then(serde_json::Value::as_i64) != Some(item) {
        return false;
    }
    pins.shift_remove(&key);
    if pins.is_empty() {
        state.as_object_mut().unwrap().shift_remove(POSITION);
    }
    true
}

pub(crate) fn put_drag_pin(state: &mut serde_json::Value, slot: u16, item: i64) {
    state[POSITION][slot.to_string()] = serde_json::json!(item);
}

pub(crate) fn publish_drag_pins(
    packets: &mut Vec<EntryPacket>,
    before: &CharacterRecord,
    after: &CharacterRecord,
    slots: &[u16],
) -> Result<(), StoreError> {
    if !crate::campaign86::k_profile() || !before.state_json.contains(POSITION) {
        return Ok(());
    }
    let old = before.state()?;
    let new = after.state()?;
    for &slot in slots {
        let key = slot.to_string();
        // custody_replay already emits the positive C705s after main N13.
        if !old[POSITION][&key].is_null() && new[POSITION][&key].is_null() {
            packets.push(packet(1, 706, reply(slot)));
        }
    }
    Ok(())
}

/// Existing range/expansion computation, exposed for actual Source boundary
/// comparison. This does not validate ownership or add another capacity rule.
pub fn category_position_open(
    state: &serde_json::Value,
    slot: u16,
    (first, last): (i32, i32),
) -> bool {
    let extra = crate::tutorial_flags::expansion(state);
    let last = if matches!(first, 9 | 65 | 121 | 177 | 233) {
        last.min(first + 31 + extra)
    } else {
        last
    };
    if (3..=8).contains(&slot) {
        matches!(first, 9 | 65)
    } else {
        (first..=last).contains(&i32::from(slot))
    }
}

/// Source PlanProtection. The category provider must describe the original
/// item, never infer its category from the currently occupied legacy position.
pub fn plan(
    row: &CharacterRecord,
    request: Request,
    now: i64,
    mut category: impl FnMut(i64) -> Result<Option<(i32, i32)>, StoreError>,
) -> Result<Plan, StoreError> {
    let Request { opcode, slot } = request;
    if !matches!(opcode, 267 | 268 | 705 | 706) || !(3..=360).contains(&slot) {
        return Ok(Plan::Reject);
    }
    let mut state = row.state()?;
    let root = state.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    let field = if matches!(opcode, 267 | 268) {
        EQUIPMENT
    } else {
        POSITION
    };
    if root
        .get(field)
        .is_some_and(|value| !value.is_null() && !value.is_object())
    {
        return Ok(Plan::Reject);
    }
    let key = slot.to_string();
    if matches!(opcode, 267 | 705) {
        let inventory = crate::period_inventory::effective_inventory(&row.state()?, now);
        let matching: Vec<_> = inventory
            .iter()
            .filter(|entry| entry.0 == i32::from(slot))
            .collect();
        let [entry] = matching.as_slice() else {
            return Ok(Plan::Reject);
        };
        let Some((first, last)) = category(entry.1)? else {
            return Ok(Plan::Unmapped(entry.1));
        };
        let allowed = category_position_open(&row.state()?, slot, (first, last));
        if !allowed || opcode == 267 && first != 9 {
            return Ok(Plan::Reject);
        }
        if root
            .get(field)
            .and_then(serde_json::Value::as_object)
            .is_some_and(|map| map.contains_key(&key))
        {
            return Ok(Plan::Keep);
        }
        if root.get(field).is_none_or(serde_json::Value::is_null) {
            root.insert(field.into(), serde_json::json!({}));
        }
        root[field]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(key, serde_json::json!(entry.1));
    } else {
        let Some(map) = root
            .get_mut(field)
            .and_then(serde_json::Value::as_object_mut)
        else {
            return Ok(Plan::Keep);
        };
        if map.shift_remove(&key).is_none() {
            return Ok(Plan::Keep);
        }
        if map.is_empty() {
            root.shift_remove(field);
        }
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Plan::Save(next))
}

pub struct Scope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current_player: bool,
    pub phase: &'a str,
    pub opcode: u16,
    pub body: &'a [u8],
    pub now: i64,
    pub cached: Option<&'a NativeAccountSnapshot>,
}
pub struct Execution {
    pub after: Option<CharacterRecord>,
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub unsupported_item: Option<i64>,
}
fn reject(opcode: u16) -> Execution {
    Execution {
        after: None,
        saved: None,
        packets: vec![packet(1, opcode, vec![0, 20, 0])],
        unsupported_item: None,
    }
}
// Unknown templates cannot acquire protection. Keep the diagnostic for
// callers, but reply with the same failure as a mismatched bag category.
fn unmapped(opcode: u16, item: i64) -> Execution {
    Execution {
        unsupported_item: Some(item),
        ..reject(opcode)
    }
}
fn success(
    list: u8,
    request: Request,
    after: CharacterRecord,
    saved: Option<PreparedSessionCommand>,
) -> Execution {
    let mut ack = reply(request.slot);
    ack[1] = list;
    let mut packets = vec![packet(1, request.opcode, ack)];
    if matches!(request.opcode, 267 | 268) {
        packets.push(packet(
            0,
            251,
            lock_state(request.slot, request.opcode == 267),
        ));
    }
    Execution {
        after: Some(after),
        saved,
        packets,
        unsupported_item: None,
    }
}
fn fixed_token<'a>(
    snapshot: &'a NativeAccountSnapshot,
    owner: &str,
) -> Result<Option<&'a serde_json::Value>, StoreError> {
    if snapshot.globals["AccountFixedMaterialBlocks"]
        .get(owner)
        .is_some()
    {
        return Ok(None);
    }
    let Some(value) = snapshot.globals["AccountFixedMaterials"].get(owner) else {
        return Ok(None);
    };
    let revision = value["Revision"]
        .as_i64()
        .filter(|value| *value >= 0)
        .ok_or(StoreError::InvalidRecord)?;
    let counts = value["Counts"]
        .as_array()
        .filter(|values| values.len() == 12)
        .ok_or(StoreError::InvalidRecord)?;
    if value["Version"] != 1
        || counts.iter().any(|value| {
            value
                .as_i64()
                .is_none_or(|number| !(0..=i64::from(i32::MAX)).contains(&number))
        })
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok((revision != 0 || counts.iter().any(|value| value.as_i64() != Some(0))).then_some(value))
}
// C705/706 distinguishes list 2 from the main bag by the leading byte.
// Reuse the same canonical cargo keys as sort, swap and equipment metadata.
fn protection_request(opcode: u16, body: &[u8]) -> Option<(u8, Request)> {
    if matches!(opcode, 705 | 706)
        && (body.first() == Some(&2) && crate::campaign86::k_profile()
            || body.first() == Some(&1) && crate::campaign86::s_profile())
    {
        if !matches!(body.len(), 3 | 8) || body[3..].iter().any(|&b| b != 0) {
            return None;
        }
        return Some((
            body[0],
            Request {
                opcode,
                slot: u16::from_le_bytes([body[1], body[2]]),
            },
        ));
    }
    request(opcode, body).map(|r| (0, r))
}
fn personal_pin(row: &CharacterRecord, r: Request, now: i64) -> Result<Plan, StoreError> {
    let mut state = row.state()?;
    if r.slot >= crate::personal_cargo::cargo_capacity(&state)
        || !(state[POSITION].is_null() || state[POSITION].is_object())
    {
        return Ok(Plan::Reject);
    }
    let key = (131072 + i32::from(r.slot)).to_string();
    if r.opcode == 705 {
        let rows = crate::personal_cargo::rows(&state, now)?;
        let mut source = rows.iter().filter(|s| s.0 == i32::from(r.slot));
        let Some(&stack) = source.next() else {
            return Ok(Plan::Reject);
        };
        if source.next().is_some()
            || stack.1 <= 0
            || stack.2 <= 0
            || !crate::personal_cargo_sort::exact_triple(&state, true, stack)
        {
            return Ok(Plan::Reject);
        }
        if !state[POSITION][&key].is_null() {
            return Ok(if state[POSITION][&key] == stack.1 {
                Plan::Keep
            } else {
                Plan::Reject
            });
        }
        state[POSITION][key] = serde_json::json!(stack.1);
    } else {
        let Some(map) = state[POSITION].as_object_mut() else {
            return Ok(Plan::Keep);
        };
        if map.shift_remove(&key).is_none() {
            return Ok(Plan::Keep);
        }
        if map.is_empty() {
            state
                .as_object_mut()
                .ok_or(StoreError::InvalidRecord)?
                .shift_remove(POSITION);
        }
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Plan::Save(next))
}
pub(crate) fn cargo_pins(row: &CharacterRecord, now: i64) -> Result<Vec<EntryPacket>, StoreError> {
    if !crate::campaign86::k_profile() || !row.state_json.contains(POSITION) {
        return Ok(vec![]);
    }
    let state = row.state()?;
    let capacity = i32::from(crate::personal_cargo::cargo_capacity(&state));
    let mut packets = Vec::new();
    for (slot, item, _) in crate::personal_cargo::rows(&state, now)? {
        if (0..capacity).contains(&slot) && state[POSITION][(131072 + slot).to_string()] == item {
            let mut ack = reply(slot as u16);
            ack[1] = 2;
            packets.push(packet(1, 705, ack));
        }
    }
    Ok(packets)
}
pub fn execute(store: &NativeMysqlStore, scope: Scope<'_>) -> Result<Execution, StoreError> {
    use crate::selection_switch::{
        commit_projection, source_selected_physical, source_selected_runtime,
    };
    let Some(row) = scope.selected.filter(|row| {
        scope.current_player
            && scope.phase == "Town"
            && scope.account == Some(row.account_id.as_str())
    }) else {
        return Ok(reject(scope.opcode));
    };
    let Some((list, request)) = protection_request(scope.opcode, scope.body) else {
        return Ok(reject(scope.opcode));
    };
    let logical = if let Some(cached) = scope
        .cached
        .filter(|cached| cached.characters.iter().any(|physical| physical == row))
    {
        source_selected_runtime(cached, row)?
    } else {
        row.clone()
    };
    let planned = if list == 1 {
        crate::avatar_sort::pin(&logical, request)
    } else if list == 2 {
        personal_pin(&logical, request, scope.now)
    } else {
        plan(&logical, request, scope.now, known_category)
    };
    let next = match planned? {
        Plan::Reject => return Ok(reject(scope.opcode)),
        Plan::Unmapped(item) => return Ok(unmapped(scope.opcode, item)),
        // Source SetProtection returns before without consulting durable CAS.
        Plan::Keep => return Ok(success(list, request, logical, None)),
        Plan::Save(next) => next,
    };
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        let cached = scope
            .cached
            .map(|cached| fixed_token(cached, &row.account_id))
            .transpose()?
            .flatten();
        if fixed_token(&snapshot, &row.account_id)? != cached {
            return Err(StoreError::RevisionConflict);
        }
        let expected = source_selected_physical(scope.cached.unwrap_or(&snapshot), &logical)?;
        let before = snapshot
            .characters
            .iter()
            .find(|physical| {
                physical.id == expected.id
                    && physical.account_id == expected.account_id
                    && physical.state_json == expected.state_json
            })
            .ok_or(StoreError::RevisionConflict)?;
        let next = source_selected_physical(&snapshot, &next)?;
        let next = commit_projection(&snapshot, before, &next, scope.now)?;
        let mut next = next;
        next.state_json = crate::source_state_json::state(&next.state()?)?;
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        let after = source_selected_runtime(&saved.snapshot, &saved.character)?;
        Ok((after, saved))
    })();
    match attempt {
        Ok((after, saved)) => Ok(success(list, request, after, Some(saved))),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(reject(scope.opcode))
        }
        Err(error) => Err(error),
    }
}

pub struct Publication<'a> {
    pub selected: &'a mut Option<CharacterRecord>,
    pub cached: &'a mut Option<NativeAccountSnapshot>,
    pub roster: &'a mut [CharacterRecord],
    pub authority:
        &'a mut std::collections::BTreeMap<u16, crate::selection_session::RequestedRoster>,
    pub accepted: &'a mut Vec<u32>,
}
impl Execution {
    /// Publish the original ApplyTicketRow before ACK, including its no-op
    /// accepted-list refresh. No-op never refreshes hidden or sibling authority.
    pub fn publish(
        self,
        publication: Publication<'_>,
        mut emit: impl FnMut(EntryPacket) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if let Some(after) = self.after {
            let accepted =
                crate::quests::accepted_ids(&after.state().map_err(std::io::Error::other)?)
                    .map_err(std::io::Error::other)?;
            if let Some(saved) = self.saved {
                let authority = crate::selection_session::RequestedRoster::from_physical(
                    &saved.snapshot,
                    &saved.character,
                )
                .map_err(std::io::Error::other)?;
                publication.authority.insert(after.id, authority);
                *publication.cached = Some(saved.snapshot);
            }
            if let Some(current) = publication.roster.iter_mut().find(|row| row.id == after.id) {
                *current = after.clone();
            }
            *publication.selected = Some(after);
            *publication.accepted = accepted;
        }
        for packet in self.packets {
            emit(packet)?;
        }
        Ok(())
    }
}

/// Shared ordered reader; editing and restoring use the same lock families.
pub fn replay(
    raw: &str,
    emit: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    crate::bag_protection_replay::replay(raw, emit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn starter86_unmapped_lock_rejects_without_closing_or_replacing_selection() {
        let mut accepted = vec![3146];
        let mut replies = Vec::new();
        for opcode in [267, 705] {
            let outcome = unmapped(opcode, i64::MAX);
            assert_eq!(outcome.unsupported_item, Some(i64::MAX));
            assert!(outcome.saved.is_none() && outcome.after.is_none());
            outcome
                .publish(
                    Publication {
                        selected: &mut None,
                        cached: &mut None,
                        roster: &mut [],
                        authority: &mut Default::default(),
                        accepted: &mut accepted,
                    },
                    |packet| {
                        replies.push((packet.class, packet.opcode, packet.body));
                        Ok(())
                    },
                )
                .unwrap();
        }
        assert_eq!(accepted, [3146]);
        assert_eq!(
            replies,
            [(1, 267, vec![0, 20, 0]), (1, 705, vec![0, 20, 0])]
        );
    }

    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_personal_sort_pin_round_trip() {
        let mut s = crate::ordinary_hell::tests::fixture(json!([[65, 899, 2]]));
        let mut state = s.characters[0].state().unwrap();
        state["personal_cargo_expansion_stage"] = json!(16);
        state["personal_cargo_items"] = json!([
            [0, 490986800, 95000],
            [1, 72683718, 1999999000],
            [2, 3171, 1999999700],
            [3, 3242, 1999999000],
            [54, 10099829, 1999999000],
            [59, 3341, 1999999000]
        ]);
        s.characters[0].state_json = state.to_string();
        let now = 1798300000;
        let (list, req) = protection_request(705, &[2, 54, 0]).unwrap();
        assert!(protection_request(267, &[2, 54, 0]).is_none());
        let Plan::Save(pinned) = personal_pin(&s.characters[0], req, now).unwrap() else {
            panic!("pin")
        };
        assert_eq!(
            success(list, req, pinned.clone(), None).packets[0].body,
            [1, 2, 54, 0, 0, 0, 0, 0]
        );
        s.characters[0] = pinned;
        let crate::personal_cargo_sort::Plan::Save(sorted) =
            crate::personal_cargo_sort::plan(&s, &s.characters[0], 0, now).unwrap()
        else {
            panic!("sort")
        };
        assert_eq!(
            cargo_pins(&sorted, now).unwrap()[0].body,
            [1, 2, 54, 0, 0, 0, 0, 0]
        );
        let (_, unlock) = protection_request(706, &[2, 54, 0]).unwrap();
        let Plan::Save(unpinned) = personal_pin(&sorted, unlock, now).unwrap() else {
            panic!("unpin")
        };
        assert!(cargo_pins(&unpinned, now).unwrap().is_empty());
    }
    #[test]
    #[ignore = "requires stage K or later"]
    fn starter86_c705_material_pin_replay_and_unpin() {
        assert!(crate::campaign86::k_profile());
        let row = CharacterRecord {
            id: 1,
            account_id: "lock-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 86,
            job: 0,
            state_json: json!({"inventory":[[124,3330,600]]}).to_string(),
            other: Default::default(),
        };
        let action = |r: &CharacterRecord, opcode| {
            let req = request(opcode, &[0, 124, 0]).unwrap();
            plan(r, req, 1800000000, known_category).unwrap()
        };
        assert!(matches!(action(&row, 267), Plan::Reject));
        let Plan::Save(pinned) = action(&row, 705) else {
            panic!("position lock failed")
        };
        assert_eq!(pinned.state().unwrap()[POSITION]["124"], 3330);
        assert!(matches!(action(&pinned, 705), Plan::Keep));
        let mut packets = Vec::new();
        replay(&pinned.state_json, |p| {
            packets.push((p.class, p.opcode, p.body));
            Ok(())
        })
        .unwrap();
        assert_eq!(packets, [(1, 705, vec![1, 0, 124, 0, 0, 0, 0, 0])]);
        let Plan::Save(unpinned) = action(&pinned, 706) else {
            panic!("unlock failed")
        };
        assert_eq!(row.state().unwrap(), unpinned.state().unwrap());
        for item in [
            15, 30, 31, 43, 44, 51, 498000002, 498000107, 498000109, 498000112,
        ] {
            assert_eq!(known_category(item).unwrap(), Some((65, 120)), "{item}");
        }
        assert_eq!(known_category(i64::MAX).unwrap(), None);
    }
}
