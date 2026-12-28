//! Original ordinary catalog exchange of already-held account fragments and
//! two independently priced fixed souls. Never creates fragment entitlement.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::{
    native_epic_piece_metadata::{
        OriginalEpicPieceMetadata, original_epic_piece_by_equipment,
        original_epic_piece_by_material,
    },
    native_shared_materials::SharedMaterialKind,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
const FRAGMENTS: i64 = 1000;
const LEGENDARY: SharedMaterialKind = SharedMaterialKind::LegendarySoul;
const EPIC: SharedMaterialKind = SharedMaterialKind::EpicSoul;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn ledger<'a>(globals: &'a Value, owner: &str) -> Result<Option<&'a Value>, StoreError> {
    let Some(accounts) = globals.get("AdventureAccounts").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let accounts = accounts.as_object().ok_or_else(invalid)?;
    let Some(data) = accounts.get(owner).filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let data = data.as_object().ok_or_else(invalid)?;
    Ok(data.get("EpicPieces").filter(|v| !v.is_null()))
}
fn pieces(globals: &Value, owner: &str) -> Result<BTreeMap<u32, i64>, StoreError> {
    if owner.is_empty() {
        return Err(invalid());
    }
    let Some(raw) = ledger(globals, owner)? else {
        return Ok(BTreeMap::new());
    };
    let mut out = BTreeMap::new();
    for (key, count) in raw.as_object().ok_or_else(invalid)? {
        let id = key
            .parse::<u32>()
            .ok()
            .filter(|&id| key == &id.to_string() && original_epic_piece_by_material(id).is_some())
            .ok_or_else(invalid)?;
        let count = count.as_i64().filter(|&n| n >= 0).ok_or_else(invalid)?;
        if out.insert(id, count).is_some() {
            return Err(invalid());
        }
    }
    Ok(out)
}
/// N1140 is an absolute sorted account snapshot, not a reward notice.
pub(crate) fn view(globals: &Value, owner: &str) -> Result<Vec<u8>, StoreError> {
    let pieces = pieces(globals, owner)?;
    let count = pieces.values().filter(|&&n| n > 0).count();
    let mut body = vec![0];
    body.extend(u32::try_from(count).map_err(|_| invalid())?.to_le_bytes());
    for (id, count) in pieces.into_iter().filter(|&(_, n)| n > 0) {
        body.extend(id.to_le_bytes());
        body.extend((count.min(i64::from(i32::MAX)) as u32).to_le_bytes());
    }
    Ok(body)
}
fn recipe(equipment: u32) -> Result<Option<OriginalEpicPieceMetadata>, StoreError> {
    let Some(recipe) = original_epic_piece_by_equipment(equipment) else {
        return Ok(None);
    };
    if recipe.legendary_raw == 0 || recipe.epic_raw == 0 || recipe.piece == 0 {
        return Err(invalid());
    }
    let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
    if catalog
        .known_equipment_rule(i64::from(equipment))
        .is_none_or(|r| r[2..] != [9, 64, 0])
        || crate::period_inventory::voucher_days(i64::from(equipment)) != 0
        || crate::period_inventory::classify(i64::from(equipment)) != 0
    {
        return Ok(None);
    }
    Ok(Some(recipe))
}
#[derive(Default)]
pub(crate) struct Receipts {
    frame: u64,
    seen: VecDeque<(u16, u16, u64)>,
}
impl Receipts {
    pub(crate) fn observe(&mut self) -> Result<(), StoreError> {
        if !self.seen.is_empty() {
            self.frame = self.frame.checked_add(1).ok_or(StoreError::Unavailable)?;
        }
        while self
            .seen
            .front()
            .is_some_and(|entry| self.frame - entry.2 > u64::from(u16::MAX))
        {
            self.seen.pop_front();
        }
        Ok(())
    }
    pub(crate) fn contains(&self, role: u16, sequence: u16) -> bool {
        self.seen
            .iter()
            .any(|entry| (entry.0, entry.1) == (role, sequence))
    }
    pub(crate) fn committed(&mut self, role: u16, sequence: u16) {
        if self.seen.len() >= 32 {
            self.seen.pop_front();
        }
        self.seen.push_back((role, sequence, self.frame));
    }
}
struct Plan {
    next: CharacterRecord,
    globals: Value,
    slots: [i32; 3],
}
fn plan(
    expected: &NativeAccountSnapshot,
    live: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    equipment: u32,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(recipe) = recipe(equipment)? else {
        return Ok(None);
    };
    let owner = &selected.account_id;
    if owner != &expected.account.id || owner != &live.account.id {
        return Ok(None);
    }
    let old = crate::quest_shared_cube::physical_selected(expected, live, selected)?;
    // The account ledger is part of the authoritative selection just as the
    // fixed pool is; an unchanged physical character alone is insufficient.
    if ledger(&expected.globals, owner)? != ledger(&live.globals, owner)? {
        return Ok(None);
    }
    let held = pieces(&live.globals, owner)?
        .get(&recipe.piece)
        .copied()
        .unwrap_or(0);
    if held < FRAGMENTS {
        return Ok(None);
    }
    let runtime = crate::selection_switch::source_selected_runtime(live, &old)?;
    let state = runtime.state()?;
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    // Do not silently drop a malformed, expired or duplicate legacy item
    // while rewriting the whole source inventory. Ordinary canonical rows only.
    let raw = state
        .get("inventory")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    let mut physical = Vec::new();
    for r in raw {
        let Some(r) = r.as_array().filter(|r| r.len() == 3) else {
            return Ok(None);
        };
        let Some(slot) = r[0]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .filter(|&v| v >= 0)
        else {
            return Ok(None);
        };
        let Some(item) = r[1].as_i64().filter(|&n| n > 0 && n < i64::from(u32::MAX)) else {
            return Ok(None);
        };
        let Some(count) = r[2]
            .as_i64()
            .filter(|&n| (1..=i64::from(i32::MAX)).contains(&n))
        else {
            return Ok(None);
        };
        physical.push((slot, item, count));
    }
    bag.sort_unstable();
    physical.sort_unstable();
    if physical != bag || bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    let mut next_state = state.clone();
    let mut globals = live.globals.clone();
    for (kind, amount) in [(LEGENDARY, recipe.legendary_raw), (EPIC, recipe.epic_raw)] {
        let slot = i32::from(kind.slot());
        if crate::tutorial_flags::locked(&state, slot) {
            return Ok(None);
        }
        let Some(at) = bag
            .iter()
            .position(|r| r.0 == slot && r.1 == i64::from(kind.item()) && r.2 >= i64::from(amount))
        else {
            return Ok(None);
        };
        bag[at].2 -= i64::from(amount);
        let remain = bag[at].2;
        if remain == 0 {
            bag.remove(at);
            if !crate::tutorial_flags::clear_position(&mut next_state, &state, slot, false, now) {
                return Ok(None);
            }
        }
        globals["AccountFixedMaterials"][owner]["Counts"][usize::from(kind.slot() - 363)] =
            json!(remain);
    }
    let revision = globals["AccountFixedMaterials"][owner]["Revision"]
        .as_i64()
        .and_then(|r| r.checked_add(1))
        .ok_or_else(invalid)?;
    globals["AccountFixedMaterials"][owner]["Revision"] = json!(revision);
    let Some(slot) = (9..=40 + crate::tutorial_flags::expansion(&state)).find(|&slot| {
        !crate::tutorial_flags::locked(&state, slot) && !bag.iter().any(|r| r.0 == slot)
    }) else {
        return Ok(None);
    };
    bag.push((slot, i64::from(equipment), 1));
    let durability = crate::repair_catalog::max_durability(equipment)?;
    let Some(logical) =
        crate::tutorial_flags::write_received_untimed(&runtime, next_state, &bag, now, |item| {
            (item == i64::from(equipment)).then_some(durability)
        })?
    else {
        return Ok(None);
    };
    let fragments = globals["AdventureAccounts"][owner]["EpicPieces"]
        .as_object_mut()
        .ok_or_else(invalid)?;
    if held == FRAGMENTS {
        fragments.shift_remove(&recipe.piece.to_string());
    } else {
        fragments.insert(recipe.piece.to_string(), json!(held - FRAGMENTS));
    }
    let next = crate::quest_shared_cube::physical_after(&old, &logical, live, &globals, now)?;
    Ok(Some(Plan {
        next,
        globals,
        slots: [slot, i32::from(LEGENDARY.slot()), i32::from(EPIC.slot())],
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
pub(crate) struct Outcome {
    pub(crate) saved: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn deny() -> Outcome {
    Outcome {
        saved: None,
        packets: vec![packet(1, 780, vec![0, 3, 0])],
    }
}
pub(crate) struct Scope<'a> {
    pub(crate) selected: Option<&'a CharacterRecord>,
    pub(crate) expected: Option<&'a NativeAccountSnapshot>,
    pub(crate) ordinary_owner: bool,
    pub(crate) now: i64,
    pub(crate) sequence: u16,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
    receipts: &mut Receipts,
    body: &[u8],
) -> Result<Outcome, StoreError> {
    let Some((row, expected)) = scope
        .selected
        .zip(scope.expected)
        .filter(|_| scope.ordinary_owner && body.len() == 4)
    else {
        return Ok(deny());
    };
    if receipts.contains(row.id, scope.sequence) {
        return Ok(deny());
    }
    let equipment = u32::from_le_bytes(body.try_into().expect("checked length"));
    let live = match store.account_snapshot(&row.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(error) => return Err(error),
    };
    let planned = match plan(expected, &live, row, equipment, scope.now) {
        Ok(Some(p)) => p,
        Ok(None) | Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_world_stage(&live, &planned.next, &planned.globals, true) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    // The receipt is committed before any publication; sender failure must
    // not undo the durable exchange or permit consuming the same request.
    receipts.committed(row.id, scope.sequence);
    let runtime =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    let state = runtime.state()?;
    let bag = crate::tutorial_flags::inventory(&state, scope.now);
    let mut packets = Vec::new();
    for slot in planned.slots {
        let (item, count) = bag
            .iter()
            .find(|r| r.0 == slot)
            .map_or((i64::from(u32::MAX), 0), |r| (r.1, r.2));
        let max = crate::repair_catalog::max_durability(item as u32)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, max)?,
        ));
    }
    packets.push(packet(
        0,
        1140,
        view(&saved.snapshot.globals, &row.account_id)?,
    ));
    packets.push(packet(1, 780, vec![1]));
    Ok(Outcome {
        saved: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use dof100_domain::native_epic_piece_metadata::original_epic_piece_catalog;
    const NOW: i64 = 1_798_300_800;
    const OWNER: &str = "synthetic-owner";
    const OUTPUT: u32 = 450004;
    const PIECE: u32 = 10300000;
    fn snapshot() -> NativeAccountSnapshot {
        let row = CharacterRecord {
            id: 1,
            account_id: OWNER.into(),
            slot: 0,
            name: "EpicA".into(),
            level: 100,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({"inventory":[],"equipment":[],"marker":{"keep":1}}).to_string(),
        };
        NativeAccountSnapshot {
            revision: 1,
            account: AccountRecord {
                id: OWNER.into(),
                created: NOW,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row],
            globals: json!({"AdventureAccounts":{OWNER:{"EpicPieces":{"10300000":2000,"10300001":50},"other":true}},"AccountFixedMaterials":{OWNER:{"Version":1,"Revision":7,"Counts":[0,0,0,0,0,0,0,0,0,0,24,24]}},"marker":7}),
        }
    }
    fn candidate(s: &NativeAccountSnapshot) -> Result<Option<Plan>, StoreError> {
        plan(s, s, &s.characters[0], OUTPUT, NOW)
    }
    #[test]
    fn all_source_recipes_require_known_ordinary_gear() {
        let mut groups = BTreeSet::new();
        let mut count = 0;
        for r in original_epic_piece_catalog() {
            assert_eq!(recipe(r.equipment).unwrap(), Some(r));
            groups.insert((r.legendary_raw, r.epic_raw));
            count += 1;
        }
        assert_eq!(count, 1370);
        assert_eq!(groups.len(), 8);
        assert!(recipe(1).unwrap().is_none());
    }
    #[test]
    fn sorted_view_and_unknown_ledger() {
        let s = snapshot();
        let body = view(&s.globals, OWNER).unwrap();
        assert_eq!(body[0], 0);
        assert_eq!(&body[1..5], &2u32.to_le_bytes());
        assert_eq!(&body[5..9], &PIECE.to_le_bytes());
        assert_eq!(&body[9..13], &2000u32.to_le_bytes());
        assert_eq!(view(&s.globals, "different").unwrap(), [0; 5]);
        let mut bad = s.clone();
        bad.globals["AdventureAccounts"][OWNER]["EpicPieces"]["1"] = json!(1000);
        assert!(view(&bad.globals, OWNER).is_err());
    }
    #[test]
    fn cost_and_single_original_output_are_atomic_proposal() {
        let s = snapshot();
        let p = candidate(&s).unwrap().unwrap();
        assert_eq!(p.slots, [9, 373, 374]);
        assert_eq!(
            p.globals["AdventureAccounts"][OWNER]["EpicPieces"]["10300000"],
            1000
        );
        assert_eq!(
            p.globals["AdventureAccounts"][OWNER]["EpicPieces"]["10300001"],
            50
        );
        assert_eq!(p.globals["AccountFixedMaterials"][OWNER]["Counts"][10], 12);
        assert_eq!(p.globals["AccountFixedMaterials"][OWNER]["Counts"][11], 12);
        assert_eq!(p.globals["AccountFixedMaterials"][OWNER]["Revision"], 8);
        assert_eq!(p.globals["marker"], s.globals["marker"]);
        let state = p.next.state().unwrap();
        assert_eq!(state["inventory"], json!([[9, OUTPUT, 1]]));
        assert_eq!(state["marker"], json!({"keep":1}));
    }
    #[test]
    fn both_costs_and_piece_are_independent() {
        for (idx, value) in [(10, 11), (11, 11)] {
            let mut s = snapshot();
            s.globals["AccountFixedMaterials"][OWNER]["Counts"][idx] = json!(value);
            assert!(candidate(&s).unwrap().is_none());
        }
        let mut s = snapshot();
        s.globals["AdventureAccounts"][OWNER]["EpicPieces"]["10300000"] = json!(999);
        assert!(candidate(&s).unwrap().is_none());
        assert!(plan(&s, &s, &s.characters[0], 1, NOW).unwrap().is_none());
    }
    #[test]
    fn full_or_locked_position_and_bad_ledger_fail_closed() {
        let mut s = snapshot();
        let mut st = s.characters[0].state().unwrap();
        st["inventory"] = json!(
            (9..=40)
                .map(|slot| [slot, OUTPUT as i32, 1])
                .collect::<Vec<_>>()
        );
        s.characters[0].state_json = st.to_string();
        assert!(candidate(&s).unwrap().is_none());
        let mut s = snapshot();
        let mut st = s.characters[0].state().unwrap();
        st["inventory_locks"] = json!({"373":false});
        s.characters[0].state_json = st.to_string();
        assert!(candidate(&s).is_err() || candidate(&s).unwrap().is_none());
        let mut s = snapshot();
        s.globals["AdventureAccounts"][OWNER]["EpicPieces"]["1"] = json!(1000);
        assert!(candidate(&s).is_err());
    }
    #[test]
    fn stale_shared_revision_or_fragment_ledger_rejected() {
        let s = snapshot();
        let mut live = s.clone();
        live.globals["AccountFixedMaterials"][OWNER]["Revision"] = json!(8);
        assert!(plan(&s, &live, &s.characters[0], OUTPUT, NOW).is_err());
        let mut live = s.clone();
        live.globals["AdventureAccounts"][OWNER]["EpicPieces"]["10300000"] = json!(1000);
        assert!(
            plan(&s, &live, &s.characters[0], OUTPUT, NOW)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn exact_fragment_depletion_and_replay_window() {
        let mut s = snapshot();
        s.globals["AdventureAccounts"][OWNER]["EpicPieces"]["10300000"] = json!(1000);
        let p = candidate(&s).unwrap().unwrap();
        assert!(
            p.globals["AdventureAccounts"][OWNER]["EpicPieces"]
                .get("10300000")
                .is_none()
        );
        let mut r = Receipts::default();
        assert!(!r.contains(1, 7));
        r.committed(1, 7);
        assert!(r.contains(1, 7));
        assert!(!r.contains(2, 7));
        for _ in 0..=u16::MAX {
            r.observe().unwrap();
        }
        assert!(!r.contains(1, 7));
    }
}
