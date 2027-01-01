//! Paid ordinary dungeon-3 and campaign pet growth, only in the natural hosted
//! settlement stage. No EXP command, donor, artifact bonus or form evolution.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    thresholds: Vec<u32>,
    forms: Vec<[u32; 5]>,
}
// Exact additional original old forms: already-supported ordinary eggs,
// start 1 / max 50 and no subsequent evolution or species prerequisite.
// The pinned original source oracle verifies each form and absence of
// event, voucher and Mod membership before any actual hosted clear.
const LEGACY_BATCH: [[u32; 5]; 27] = [
    [63052, 63051, 31, 1, 50],
    [63054, 63053, 33, 1, 50],
    [63056, 63055, 34, 1, 50],
    [63062, 63061, 37, 1, 50],
    [63064, 63063, 38, 1, 50],
    [63066, 63065, 39, 1, 50],
    [63068, 63067, 40, 1, 50],
    [63072, 63071, 43, 1, 50],
    [63074, 63073, 44, 1, 50],
    [63076, 63075, 45, 1, 50],
    [63078, 63077, 46, 1, 50],
    [63080, 63079, 49, 1, 50],
    [63082, 63081, 48, 1, 50],
    [63088, 63087, 52, 1, 50],
    [63090, 63089, 53, 1, 50],
    [63092, 63091, 54, 1, 50],
    [63094, 63093, 55, 1, 50],
    [63096, 63095, 56, 1, 50],
    [63098, 63097, 57, 1, 50],
    [63100, 63099, 58, 1, 50],
    [63102, 63101, 59, 1, 50],
    [63104, 63103, 60, 1, 50],
    [63106, 63105, 61, 1, 50],
    [63108, 63107, 62, 1, 50],
    [63110, 63109, 65, 1, 50],
    [63112, 63111, 66, 1, 50],
    [63114, 63113, 67, 1, 50],
];

// Additional exact later ordinary old forms. Their original egg spellings
// are explicit, including the reverse and non-adjacent pairs. No numeric
// extrapolation, reward, quest, event, expiry or evolution is enabled.
const LEGACY_LATER_BATCH: [[u32; 5]; 30] = [
    [63144, 63143, 107, 1, 50],
    [63146, 63145, 108, 1, 50],
    [63148, 63147, 116, 1, 50],
    [63150, 63149, 117, 1, 50],
    [63152, 63151, 118, 1, 50],
    [63154, 63153, 119, 1, 50],
    [63156, 63155, 120, 1, 50],
    [63164, 63163, 124, 1, 50],
    [63166, 63165, 125, 1, 50],
    [63168, 63167, 127, 1, 50],
    [63170, 63169, 128, 1, 50],
    [63172, 63171, 129, 1, 50],
    [63174, 63173, 130, 1, 50],
    [63176, 63175, 131, 1, 50],
    [63178, 63177, 132, 1, 50],
    [63198, 63209, 161, 1, 50],
    [63199, 63210, 162, 1, 50],
    [63245, 63244, 191, 1, 50],
    [63246, 63247, 194, 1, 50],
    [63248, 63249, 195, 1, 50],
    [63270, 63271, 208, 1, 50],
    [63272, 63273, 209, 1, 50],
    [63274, 63275, 210, 1, 50],
    [63276, 63277, 211, 1, 50],
    [63278, 63279, 212, 1, 50],
    [63280, 63281, 213, 1, 50],
    [63282, 63283, 214, 1, 50],
    [63284, 63285, 215, 1, 50],
    [63286, 63287, 216, 1, 50],
    [63288, 63289, 217, 1, 50],
];

// Final exact low-ID original ordinary candidates with known original egg
// mappings. The source oracle separately proves these pairs are not timed,
// event, Mod or evolving forms. No inference from the ID series is used.
const LEGACY_FINAL_BATCH: [[u32; 5]; 45] = [
    [63310, 63348, 260, 1, 50],
    [63311, 63349, 261, 1, 50],
    [63312, 63350, 262, 1, 50],
    [63313, 63351, 263, 1, 50],
    [63314, 63352, 264, 1, 50],
    [63315, 63353, 265, 1, 50],
    [63316, 63354, 266, 1, 50],
    [63317, 63355, 267, 1, 50],
    [63318, 63356, 268, 1, 50],
    [63319, 63357, 269, 1, 50],
    [63320, 63358, 270, 1, 50],
    [63321, 63359, 271, 1, 50],
    [63322, 63360, 272, 1, 50],
    [63323, 63361, 273, 1, 50],
    [63324, 63362, 274, 1, 50],
    [63325, 63363, 275, 1, 50],
    [63326, 63364, 276, 1, 50],
    [63327, 63365, 277, 1, 50],
    [63328, 63366, 278, 1, 50],
    [63329, 63367, 279, 1, 50],
    [63330, 63368, 280, 1, 50],
    [63331, 63369, 281, 1, 50],
    [63332, 63370, 282, 1, 50],
    [63333, 63371, 283, 1, 50],
    [63334, 63372, 284, 1, 50],
    [63335, 63373, 285, 1, 50],
    [63336, 63374, 286, 1, 50],
    [63337, 63375, 287, 1, 50],
    [63338, 63376, 288, 1, 50],
    [63339, 63377, 289, 1, 50],
    [63340, 63378, 290, 1, 50],
    [63341, 63379, 291, 1, 50],
    [63342, 63380, 292, 1, 50],
    [63343, 63381, 293, 1, 50],
    [63344, 63382, 294, 1, 50],
    [63345, 63383, 295, 1, 50],
    [63346, 63384, 259, 1, 50],
    [63347, 63385, 296, 1, 50],
    [63405, 63403, 380, 1, 50],
    [63406, 63404, 381, 1, 50],
    [63423, 63421, 420, 1, 50],
    [63424, 63422, 421, 1, 50],
    [63474, 63477, 445, 1, 50],
    [63475, 63478, 446, 1, 50],
    [63476, 63479, 447, 1, 50],
];

fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/ordinary-pet-growth.json"
        ))
        .map_err(|_| invalid())?;
        if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || c.thresholds.len() != 55
            || c.thresholds.first() != Some(&2)
            || c.thresholds.windows(2).any(|v| v[0] >= v[1])
            || c.forms
                != (0..5)
                    .map(|i| [63008 + i, 63013 + i, 15 + i, 1, 50])
                    .chain((0..5).map(|i| [63040 + 2 * i, 63039 + 2 * i, 25 + i, 1, 50]))
                    .chain(LEGACY_BATCH)
                    .chain(LEGACY_LATER_BATCH)
                    .chain(LEGACY_FINAL_BATCH)
                    .collect::<Vec<_>>()
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Growth {
    level: u8,
    exp: u32,
    remainder: u8,
}
fn grow(old: Growth, satiety: u8) -> Result<Growth, StoreError> {
    // The actual ordinary settlement remains exactly one paid fatigue and
    // zero rate. No other source artifact is admitted by its owner guard.
    observed_growth_candidate(old, satiety, 1, 0)
}

/// Original PetProgress.Grow arithmetic within the already-verified ordinary
/// non-evolving level-50 scope, for an independently validated existing pet
/// state and previously observed source rate. This does not inspect/activate
/// artifacts, check a paid ledger, grant XP, evolve a form, or mutate a role.
/// Source has precisely three +10 rules (one per color); nonzero production
/// eligibility remains deliberately closed. The normal caller above is zero.
fn observed_growth_candidate(
    old: Growth,
    satiety: u8,
    fatigue: i32,
    observed_rate: u32,
) -> Result<Growth, StoreError> {
    let c = catalog()?;
    let level = usize::from(old.level);
    if !(1..=50).contains(&level)
        || old.remainder >= 100
        || satiety > 100
        || !matches!(observed_rate, 0 | 10 | 20 | 30)
    {
        return Err(invalid());
    }
    let floor = if level == 1 {
        0
    } else {
        c.thresholds[level - 2]
    };
    let cap = c.thresholds[48];
    if old.exp < floor || old.exp > cap || (level < 50 && old.exp >= c.thresholds[level - 1]) {
        return Err(invalid());
    }
    if fatigue <= 0 || satiety == 0 {
        return Ok(old);
    }
    if level == 50 {
        return Ok(Growth {
            remainder: 0,
            ..old
        });
    }
    // Carry only the existing same-pet hundredths. Integer math is exact;
    // cap the candidate before converting back to the stored u32 field.
    let fatigue = u64::try_from(fatigue).map_err(|_| invalid())?;
    let amount = fatigue * (100 + u64::from(observed_rate)) + u64::from(old.remainder);
    let exp = (u64::from(old.exp) + amount / 100).min(u64::from(cap)) as u32;
    let mut next_level = level;
    while next_level < 50 && exp >= c.thresholds[next_level - 1] {
        next_level += 1;
    }
    Ok(Growth {
        level: next_level as u8,
        exp,
        remainder: if exp == cap { 0 } else { (amount % 100) as u8 },
    })
}

struct PetChange {
    row: CharacterRecord,
    old: Growth,
    new: Growth,
    automatic_evolution: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct PetVisit {
    campaign: bool,
    dungeon: u32,
    quest: u32,
    map: u32,
    entered: i64,
}
impl PetVisit {
    fn from_runtime(r: &RoomRuntime) -> Self {
        Self {
            campaign: r.campaign86,
            dungeon: r.dungeon_id,
            quest: r.siroco_chain_quest,
            map: r.map_id,
            entered: r.dungeon_entered_at_ticks,
        }
    }
}

pub(crate) struct Pending {
    visit: PetVisit,
    owner: String,
    role: u16,
    serial: u32,
    changed: Option<PetChange>,
}
/// Only core46 may consume a pending, which was built from the selected role
/// and real entry ledger, with the original non-pet guards already accepted.
pub(crate) struct Resolved {
    visit: PetVisit,
    owner: String,
    role: u16,
    serial: u32,
}
impl Resolved {
    pub(crate) fn matches(&self, row: &CharacterRecord, r: &RoomRuntime) -> bool {
        row.account_id == self.owner
            && row.id == self.role
            && self.visit == PetVisit::from_runtime(r)
            && r.entry_pet_serial == self.serial
            && r.pet_fatigue_paid == 1
            && r.material_run_paid
    }
}
pub(crate) struct ResultStage {
    pub(crate) token: Resolved,
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) row: CharacterRecord,
    pub(crate) packets: Vec<EntryPacket>,
    pub(crate) save_failure: Option<StoreError>,
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
// For worn slots, only the snapshot-validated current owner path below may
// supply the observed count. All other ordinary growth guards stay in place.
fn plan_change(
    row: &CharacterRecord,
    serial: u32,
    verified_worn: usize,
) -> Result<Option<PetChange>, StoreError> {
    let mut state = row.state()?;
    // No opaque slot-scoped pet maps, quest evolution, or unverified form.
    // Only the separately proved ordinary automatic edge below is admitted.
    // No experience artifact with an unverified rule, ownership or effect.
    if state.as_object().ok_or_else(invalid)?.keys().any(|k| {
        k.to_ascii_lowercase().starts_with("pet")
            && !matches!(
                k.as_str(),
                "pet_inventory" | "pet_quest_serial" | "pet_supply_until"
            )
    }) {
        return Err(invalid());
    }
    let typed = crate::pet_inventory::read_pets(row)?;
    let Some(raw) = state.get_mut("pet_inventory").and_then(Value::as_array_mut) else {
        return Err(invalid());
    };
    if raw.len() != typed.len()
        || raw.len() > 277
        || typed
            .iter()
            .filter(|p| matches!(p.slot, 1027..=1029))
            .count()
            != verified_worn
        || typed.iter().map(|p| p.slot).collect::<BTreeSet<_>>().len() != typed.len()
        || typed
            .iter()
            .filter(|p| (0..=159).contains(&p.slot) || matches!(p.slot, 1000 | 1001))
            .count()
            != typed
                .iter()
                .filter(|p| (0..=159).contains(&p.slot) || matches!(p.slot, 1000 | 1001))
                .map(|p| p.serial)
                .collect::<BTreeSet<_>>()
                .len()
    {
        return Err(invalid());
    }
    let mut index = None;
    for (i, (entry, p)) in raw.iter().zip(&typed).enumerate() {
        let Some(map) = entry.as_object() else {
            return Err(invalid());
        };
        if p.serial == 0
            || p.item == 0
            || !((0..=271).contains(&p.slot) || matches!(p.slot, 1000 | 1001 | 1027..=1029))
            || map.keys().any(|k| {
                !matches!(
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
            || [
                "Slot",
                "Item",
                "Serial",
                "Name",
                "Level",
                "Exp",
                "Satiety",
                "EnchantCard",
                "EnchantStage",
            ]
            .iter()
            .any(|k| !map.contains_key(*k))
            || map
                .get("ExpHundredths")
                .is_some_and(|v| v.as_u64().is_none_or(|n| n == 0 || n >= 100))
        {
            return Err(invalid());
        }
        if p.slot == 1000 {
            // Five independently proved original single-paid automatic edges.
            // Other evolving forms and subsequent quest forms stay closed.
            let automatic_edge = matches!(
                (p.item, p.level, p.exp),
                (63036, 9, 70)
                    | (63000, 19, 314)
                    | (63019, 19, 314)
                    | (63032, 19, 314)
                    | (63027, 21, 387)
            ) && p.satiety > 0
                && verified_worn == 0
                && typed.len() == 1
                && !map.contains_key("ExpHundredths");
            if p.serial != serial
                || (!automatic_edge && !catalog()?.forms.iter().any(|v| v[0] == p.item))
                || !crate::pet_moves::known_adult(p.item)?
            {
                return Err(invalid());
            }
            index = Some(i);
        }
    }
    let i = index.ok_or_else(invalid)?;
    let p = &typed[i];
    let old = Growth {
        level: p.level,
        exp: p.exp,
        remainder: raw[i]
            .get("ExpHundredths")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u8,
    };
    let new = grow(old, p.satiety)?;
    let automatic_target = match p.item {
        63036 => Some((63037, 10, 71)),
        63000 => Some((63001, 20, 315)),
        63019 => Some((63020, 20, 315)),
        63032 => Some((63033, 20, 315)),
        63027 => Some((63029, 22, 388)),
        _ => None,
    };
    let automatic_evolution = automatic_target.is_some();
    let next_item = if let Some((item, level, exp)) = automatic_target {
        if new.level != level
            || new.exp != exp
            || new.remainder != 0
            || !crate::pet_moves::known_adult(item)?
        {
            return Err(invalid());
        }
        item
    } else {
        p.item
    };
    if old == new {
        return Ok(None);
    }
    if automatic_evolution {
        raw[i]["Item"] = json!(next_item);
    }
    raw[i]["Level"] = json!(new.level);
    raw[i]["Exp"] = json!(new.exp);
    if new.remainder == 0 {
        raw[i]
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("ExpHundredths");
    } else {
        raw[i]["ExpHundredths"] = json!(new.remainder);
    }
    let mut candidate = row.clone();
    candidate.state_json = crate::pet_artifact_moves::source_state(&state)?;
    if automatic_evolution && candidate.state()? != state {
        return Err(invalid());
    }
    let checked = crate::pet_inventory::read_pets(&candidate)?;
    if checked[i].slot != 1000
        || checked[i].serial != serial
        || checked[i].item != next_item
        || checked[i].level != new.level
        || checked[i].exp != new.exp
    {
        return Err(invalid());
    }
    Ok(Some(PetChange {
        row: candidate,
        old,
        new,
        automatic_evolution,
    }))
}
// Ordinary settlement calls this only after checking current ownership and
// the existing natural paid-clear guards. The physical row must be the exact
// current snapshot row, with the same projected pet inventory as the runtime.
fn plan_current_owned_change(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    physical: &CharacterRecord,
    serial: u32,
) -> Result<Option<PetChange>, StoreError> {
    let state = row.state()?;
    if state.get("pet_inventory") != physical.state()?.get("pet_inventory") {
        return Err(invalid());
    }
    let worn = crate::pet_inventory::read_pets(row)?
        .iter()
        .filter(|p| matches!(p.slot, 1027..=1029))
        .count();
    if worn != 0 {
        let observed = crate::pet_artifact_moves::observe_existing_ordinary_artifact_fame(
            snapshot,
            physical,
            Some(true),
        )?
        .ok_or_else(invalid)?;
        if observed.worn_count != worn || observed.experience_rate != 0 {
            return Err(invalid());
        }
    }
    plan_change(row, serial, worn)
}
/// Reject an unsupported pet setup before C16 debits fatigue. Re-run the
/// ownership and growth checks on the committed row at the real clear.
pub(crate) fn can_settle_story(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<bool, StoreError> {
    let serial = crate::ordinary3_entry::pet_serial(row)?;
    if serial == 0 {
        return Ok(true);
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
        .ok_or_else(invalid)?;
    if crate::selection_switch::source_selected_physical(snapshot, row)? != *physical {
        return Err(invalid());
    }
    match plan_current_owned_change(snapshot, row, physical, serial) {
        Ok(_) => Ok(true),
        Err(StoreError::InvalidRecord) => Ok(false),
        Err(error) => Err(error),
    }
}
pub(crate) fn prepare(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    r: &RoomRuntime,
) -> Result<Option<Pending>, StoreError> {
    if r.entry_pet_serial == 0 {
        return Ok(None);
    }
    if r.phase != "Dungeon"
        || !r.settlement_started
        || r.settlement_published
        || r.player_dead
        || !r.material_run_paid
        || r.pet_fatigue_paid != 1
        || snapshot.account.id != row.account_id
    {
        return Err(invalid());
    }
    if r.campaign86 {
        // This verifies the server-selected quest, terminal room, N31,
        // persisted owner and current character before any pet mutation.
        if !crate::ordinary3_combat::combat_supported(snapshot, row, r)? {
            return Err(invalid());
        }
    } else if r.dungeon_id != 3
        || r.active_dungeon_route.is_some()
        || r.siroco_chain_quest != 0
        || !crate::campaign86::boss(r)?
        || !r.accepted_quests.is_empty()
        || !crate::quests::accepted_ids(&row.state()?)?.is_empty()
    {
        return Err(invalid());
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
        .ok_or_else(invalid)?;
    if crate::selection_switch::source_selected_physical(snapshot, row)? != *physical {
        return Err(invalid());
    }
    let changed = plan_current_owned_change(snapshot, row, physical, r.entry_pet_serial)?;
    Ok(Some(Pending {
        visit: PetVisit::from_runtime(r),
        owner: row.account_id.clone(),
        role: row.id,
        serial: r.entry_pet_serial,
        changed,
    }))
}
// The original SendPets and current-dungeon profile publishers already
// serve these same read projections in ordinary hosted paths. Only reuse
// them for the exact fixed automatic form change, never on a failed save.
fn automatic_evolution_refresh(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    guild: (u32, u32),
) -> Result<Vec<EntryPacket>, StoreError> {
    if row.account_id != snapshot.account.id || guild != (0, 0) {
        return Err(invalid());
    }
    let pets = crate::pet_inventory::read_pets(row)?;
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
    let context = crate::ordinary3_exit_session::actor(
        snapshot,
        row,
        &profile.name,
        profile.level,
        now,
        guild,
    )?;
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?;
    Ok(vec![
        packet(105, crate::pet_inventory::pet_details_body(&pets)?),
        packet(13, crate::pet_inventory::pet_bag_body(&pets)?),
        packet(13, worn),
        packet(14, weapon),
        packet(
            2,
            crate::entry_actor::dungeon_scene_actor(row, &context, now)?,
        ),
        packet(
            2,
            crate::entry_actor::dungeon_detailed_actor(row, &context, now)?,
        ),
    ])
}

pub(crate) fn apply(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    pending: Pending,
    now: i64,
    guild: (u32, u32),
) -> Result<ResultStage, StoreError> {
    if pending.owner != before.account_id
        || pending.role != before.id
        || snapshot.account.id != before.account_id
    {
        return Err(invalid());
    }
    let token = Resolved {
        visit: pending.visit,
        owner: pending.owner,
        role: pending.role,
        serial: pending.serial,
    };
    let mut out = ResultStage {
        token,
        snapshot: snapshot.clone(),
        row: before.clone(),
        packets: vec![],
        save_failure: None,
    };
    let Some(change) = pending.changed else {
        return Ok(out);
    };
    let prior = snapshot
        .characters
        .iter()
        .find(|v| v.id == before.id && v.account_id == before.account_id)
        .ok_or_else(invalid)?;
    let physical = crate::selection_switch::source_selected_physical(snapshot, &change.row)?;
    let mut next = crate::selection_switch::commit_projection(snapshot, prior, &physical, now)?;
    // No unrelated skill or inventory edits in this pet progress save.
    if next.state()?.get("skill_switch_cn") != physical.state()?.get("skill_switch_cn") {
        return Err(invalid());
    }
    next.state_json = crate::pet_artifact_moves::source_state(&next.state()?)?;
    if change.automatic_evolution {
        // Validate every existing projection against the same prospective
        // physical row before the CAS; never commit an unsupported refresh.
        let mut projected = snapshot.clone();
        let current = projected
            .characters
            .iter_mut()
            .find(|v| v.id == next.id && v.account_id == next.account_id)
            .ok_or_else(invalid)?;
        *current = next.clone();
        let runtime = crate::selection_switch::source_selected_runtime(&projected, &next)?;
        automatic_evolution_refresh(&projected, &runtime, now, guild)?;
    }
    let saved = match store.save_native_character_no_cera_delta_stage(snapshot, &next) {
        Ok(v) => v,
        Err(
            e
            @ (StoreError::InvalidRecord | StoreError::RevisionConflict | StoreError::Unavailable),
        ) => {
            // Original RecordSettlementProgress null is caught while the
            // ordinary clear (already marked published) continues once.
            out.save_failure = Some(e);
            return Ok(out);
        }
        Err(e) => return Err(e),
    };
    out.row = crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    out.snapshot = saved.snapshot;
    let mut exp = vec![change.new.level, 0];
    exp.extend(change.new.exp.to_le_bytes());
    out.packets.push(packet(102, exp));
    if change.automatic_evolution {
        out.packets.extend(automatic_evolution_refresh(
            &out.snapshot,
            &out.row,
            now,
            guild,
        )?);
    }
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    if change.old.level != change.new.level {
        let events = BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        out.packets.push(packet(
            21,
            quests
                .entry_view(&out.row, &environment)?
                .available_quest21()
                .to_vec(),
        ));
    }
    out.packets.push(packet(
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &out.row,
            quests,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            now,
        )?
        .active561()?,
    ));
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    // The two exact forms observed by the fixed-source detached boundary
    // oracle. This test-local enum cannot be used to grant or select a pet.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum BoundaryForm {
        Automatic63036,
        Quest63037,
    }

    // Numerical observation only: no owner, serial value, pet instance,
    // session, inventory or persistent state. The production normal-growth
    // catalog and its acceptance guards are not connected to this function.
    fn observe_original_automatic_boundary(
        form: BoundaryForm,
        old: Growth,
        same_serial_observed: bool,
        satiety: u8,
        fatigue: i32,
    ) -> Result<(BoundaryForm, Growth), StoreError> {
        // Only the already measured zero-rate, zero-carry, single-unit
        // boundary domain. No inference about special forms or other rates.
        if !(0..=1).contains(&fatigue)
            || old.remainder != 0
            || (form == BoundaryForm::Automatic63036 && old.level >= 10)
        {
            return Err(invalid());
        }
        let _ = observed_growth_candidate(old, satiety, 0, 0)?;
        if !same_serial_observed || fatigue == 0 || satiety == 0 {
            return Ok((form, old));
        }
        let after = observed_growth_candidate(old, satiety, fatigue, 0)?;
        // The original fixed automatic target has Start=1 and Max=50;
        // hence ChangeForm adds no extra level or floor at this boundary.
        let observed_form = if form == BoundaryForm::Automatic63036 && after.level >= 10 {
            BoundaryForm::Quest63037
        } else {
            form
        };
        Ok((observed_form, after))
    }

    #[test]
    fn original_detached_evolution_boundary_math_only() {
        use BoundaryForm::{Automatic63036, Quest63037};
        let before = Growth {
            level: 9,
            exp: 69,
            remainder: 0,
        };
        let edge = Growth { exp: 70, ..before };
        let crossed = Growth {
            level: 10,
            exp: 71,
            ..before
        };
        assert_eq!(
            observe_original_automatic_boundary(Automatic63036, before, true, 100, 1).unwrap(),
            (Automatic63036, edge)
        );
        assert_eq!(
            observe_original_automatic_boundary(Automatic63036, edge, true, 100, 1).unwrap(),
            (Quest63037, crossed)
        );
        assert_eq!(
            observe_original_automatic_boundary(Automatic63036, edge, false, 100, 1).unwrap(),
            (Automatic63036, edge)
        );
        assert_eq!(
            observe_original_automatic_boundary(Automatic63036, edge, true, 100, 0).unwrap(),
            (Automatic63036, edge)
        );
        assert_eq!(
            observe_original_automatic_boundary(Automatic63036, edge, true, 0, 1).unwrap(),
            (Automatic63036, edge)
        );
        let quest_edge = Growth {
            level: 29,
            exp: 784,
            remainder: 0,
        };
        assert_eq!(
            observe_original_automatic_boundary(Quest63037, quest_edge, true, 100, 1).unwrap(),
            (
                Quest63037,
                Growth {
                    level: 30,
                    exp: 785,
                    ..quest_edge
                },
            )
        );
        // These remain unobserved input shapes, not widened production rules.
        assert!(
            observe_original_automatic_boundary(Automatic63036, crossed, true, 100, 1).is_err()
        );
        assert!(observe_original_automatic_boundary(Automatic63036, edge, true, 100, 2).is_err());
    }

    // Fixed original C# PetProgress.Evolve mathematical observations only.
    // No CharRecord, PetItem, serialization, quest owner/progress, or storage
    // is involved. This private test reducer cannot authorize a task claim.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct DetachedTaskBoundary {
        item: u32,
        slot: u16,
        serial: u32,
        growth: Growth,
        satiety: u8,
    }

    fn observe_original_task_boundary(
        quest: u32,
        input: DetachedTaskBoundary,
        bound: u32,
    ) -> Option<DetachedTaskBoundary> {
        let (item, target, kind, next, target_start) = match quest {
            2102 => (63001, 63002, 2, 3, 32),
            2104 => (63029, 63030, 5, 6, 36),
            2108 => (63020, 63021, 10, 11, 35),
            2111 => (63033, 63034, 13, 14, 35),
            2112 => (63037, 63038, 23, 24, 30),
            _ => return None,
        };
        let step = dof100_domain::native_pet_quest_step_metadata::pet_quest_source_step(quest)?;
        if step.current_species != kind
            || step.next_species != next
            || input.item != item
            || input.slot != 1000
            || input.serial == 0
            || (bound != 0 && bound != input.serial)
            || u32::from(input.growth.level) != step.minimum_pet_level
        {
            return None;
        }
        // The source-tested five target starts never exceed the boundary.
        // Do not extrapolate to unobserved levels or shapes.
        let level = input.growth.level.max(target_start);
        let floor = *catalog().ok()?.thresholds.get(usize::from(level - 2))?;
        Some(DetachedTaskBoundary {
            item: target,
            growth: Growth {
                level,
                exp: input.growth.exp.max(floor),
                ..input.growth
            },
            ..input
        })
    }

    #[test]
    fn original_detached_task_evolution_boundary_math_only() {
        // Same five detached fixtures as fixed original C# source pure
        // proof, with no constructed current pet or real earned EXP.
        let c = catalog().unwrap();
        let floor = |level: u8| c.thresholds[usize::from(level - 2)];
        let mut positive = 0;
        let mut rejected = 0;
        let mut invalid_serial = 0;
        for (quest, item, target, level) in [
            (2102, 63001, 63002, 32),
            (2104, 63029, 63030, 36),
            (2108, 63020, 63021, 35),
            (2111, 63033, 63034, 35),
            (2112, 63037, 63038, 30),
        ] {
            let input = DetachedTaskBoundary {
                item,
                slot: 1000,
                serial: 101,
                growth: Growth {
                    level,
                    exp: floor(level),
                    remainder: 17,
                },
                satiety: 73,
            };
            assert_eq!(
                observe_original_task_boundary(quest, input, input.serial),
                Some(DetachedTaskBoundary {
                    item: target,
                    ..input
                })
            );
            positive += 1;
            let low = DetachedTaskBoundary {
                growth: Growth {
                    level: level - 1,
                    exp: floor(level - 1),
                    ..input.growth
                },
                ..input
            };
            let unequipped = DetachedTaskBoundary { slot: 0, ..input };
            let unknown = DetachedTaskBoundary {
                item: u32::MAX,
                ..input
            };
            for (shape, bound) in [
                (low, input.serial),
                (input, input.serial + 1),
                (unequipped, input.serial),
                (unknown, input.serial),
            ] {
                assert_eq!(observe_original_task_boundary(quest, shape, bound), None);
                rejected += 1;
            }
            // Original source pure writer rejects this even before Evolve;
            // detached numeric observation likewise refuses it, without
            // calling a serializer or constructing an invalid inventory.
            assert_eq!(
                observe_original_task_boundary(
                    quest,
                    DetachedTaskBoundary { serial: 0, ..input },
                    0,
                ),
                None
            );
            invalid_serial += 1;
            if quest == 2111 {
                for no_evolution in [2109, 2110] {
                    let step =
                        dof100_domain::native_pet_quest_step_metadata::pet_quest_source_step(
                            no_evolution,
                        )
                        .unwrap();
                    assert_eq!(step.next_species, 0);
                    assert_eq!(
                        observe_original_task_boundary(no_evolution, input, input.serial),
                        None
                    );
                    rejected += 1;
                }
            }
        }
        assert_eq!((positive, rejected, invalid_serial), (5, 22, 5));
    }

    #[test]
    fn exact_automatic_edge_preserves_original_instance_and_closed_forms() {
        // Detached mathematical prior, only the internal plan, no live
        // role, store, settlement, actual EXP or granted form.
        let before = json!({
            "pet_inventory": [{
                "Slot": 1000, "Item": 63036, "Serial": 101, "Name": "",
                "Level": 9, "Exp": 70, "Satiety": 100,
                "EnchantCard": 0, "EnchantStage": 0
            }],
            "pet_quest_serial": {},
            "marker": 1
        });
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 17,
            job: 0,
            state_json: before.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let change = plan_change(&row, 101, 0).unwrap().unwrap();
        assert!(change.automatic_evolution);
        assert_eq!(
            change.new,
            Growth {
                level: 10,
                exp: 71,
                remainder: 0
            }
        );
        let mut expected = before.clone();
        expected["pet_inventory"][0]["Item"] = json!(63037);
        expected["pet_inventory"][0]["Level"] = json!(10);
        expected["pet_inventory"][0]["Exp"] = json!(71);
        assert_eq!(change.row.state().unwrap(), expected);
        assert_eq!(row.state().unwrap(), before);
        // Quest-tagged next form and all other original rejected paths remain
        // closed; no second automatic evolution or stale serial can be used.
        assert!(plan_change(&change.row, 101, 0).is_err());
        assert!(plan_change(&row, 102, 0).is_err());
        assert!(plan_change(&row, 101, 1).is_err());
        for (key, value) in [
            ("Item", json!(63000)),
            ("Level", json!(8)),
            ("Exp", json!(69)),
            ("Satiety", json!(0)),
            ("ExpHundredths", json!(1)),
        ] {
            let mut bad = before.clone();
            bad["pet_inventory"][0][key] = value;
            let mut rejected = row.clone();
            rejected.state_json = bad.to_string();
            assert!(plan_change(&rejected, 101, 0).is_err());
        }
        let mut extra = before.clone();
        extra["pet_inventory"].as_array_mut().unwrap().push(json!({
            "Slot": 0, "Item": 63008, "Serial": 102, "Name": "",
            "Level": 1, "Exp": 0, "Satiety": 100,
            "EnchantCard": 0, "EnchantStage": 0
        }));
        let mut rejected = row;
        rejected.state_json = extra.to_string();
        assert!(plan_change(&rejected, 101, 0).is_err());
    }

    #[test]
    fn exact_63006_automatic_edge_preserves_original_instance_and_closed_forms() {
        // Detached mathematical prior, only the internal plan, no live
        // role, store, settlement, actual EXP or granted form.
        let before = json!({
            "pet_inventory": [{
                "Slot": 1000, "Item": 63000, "Serial": 101, "Name": "",
                "Level": 19, "Exp": 314, "Satiety": 100,
                "EnchantCard": 0, "EnchantStage": 0
            }],
            "pet_quest_serial": {},
            "marker": 1
        });
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 17,
            job: 0,
            state_json: before.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let change = plan_change(&row, 101, 0).unwrap().unwrap();
        assert!(change.automatic_evolution);
        assert_eq!(
            change.new,
            Growth {
                level: 20,
                exp: 315,
                remainder: 0
            }
        );
        let mut expected = before.clone();
        expected["pet_inventory"][0]["Item"] = json!(63001);
        expected["pet_inventory"][0]["Level"] = json!(20);
        expected["pet_inventory"][0]["Exp"] = json!(315);
        assert_eq!(change.row.state().unwrap(), expected);
        assert_eq!(row.state().unwrap(), before);
        // Quest-tagged next form and all other original rejected paths remain
        // closed; no second automatic evolution or stale serial can be used.
        assert!(plan_change(&change.row, 101, 0).is_err());
        assert!(plan_change(&row, 102, 0).is_err());
        assert!(plan_change(&row, 101, 1).is_err());
        for (key, value) in [
            ("Item", json!(63188)),
            ("Item", json!(63020)),
            ("Item", json!(63033)),
            ("Item", json!(63029)),
            ("Level", json!(18)),
            ("Exp", json!(313)),
            ("Satiety", json!(0)),
            ("ExpHundredths", json!(1)),
        ] {
            let mut bad = before.clone();
            bad["pet_inventory"][0][key] = value;
            let mut rejected = row.clone();
            rejected.state_json = bad.to_string();
            assert!(plan_change(&rejected, 101, 0).is_err());
        }
        let mut extra = before.clone();
        extra["pet_inventory"].as_array_mut().unwrap().push(json!({
            "Slot": 0, "Item": 63008, "Serial": 102, "Name": "",
            "Level": 1, "Exp": 0, "Satiety": 100,
            "EnchantCard": 0, "EnchantStage": 0
        }));
        let mut rejected = row;
        rejected.state_json = extra.to_string();
        assert!(plan_change(&rejected, 101, 0).is_err());
    }

    #[test]
    fn exact_three_additional_automatic_edges_preserve_owned_shape() {
        // Detached test-only historical numerical shapes, never a real pet
        // or a current player entitlement. Three source cases were observed
        // independently before adding these exact ordinary edges.
        for (item, level, exp, target) in [
            (63019, 19, 314, 63020),
            (63032, 19, 314, 63033),
            (63027, 21, 387, 63029),
        ] {
            let before = json!({
                "pet_inventory": [{
                    "Slot": 1000, "Item": item, "Serial": 101, "Name": "",
                    "Level": level, "Exp": exp, "Satiety": 100,
                    "EnchantCard": 0, "EnchantStage": 0
                }],
                "pet_quest_serial": {},
                "marker": 1
            });
            let row = CharacterRecord {
                id: 1,
                account_id: "fixture".into(),
                slot: 0,
                name: "fixture".into(),
                level: 17,
                job: 0,
                state_json: before.to_string(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let change = plan_change(&row, 101, 0).unwrap().unwrap();
            assert!(change.automatic_evolution);
            assert_eq!(
                change.new,
                Growth {
                    level: level + 1,
                    exp: exp + 1,
                    remainder: 0
                }
            );
            let mut expected = before.clone();
            expected["pet_inventory"][0]["Item"] = json!(target);
            expected["pet_inventory"][0]["Level"] = json!(level + 1);
            expected["pet_inventory"][0]["Exp"] = json!(exp + 1);
            assert_eq!(change.row.state().unwrap(), expected);
            assert_eq!(row.state().unwrap(), before);
            assert!(plan_change(&change.row, 101, 0).is_err());
            assert!(plan_change(&row, 102, 0).is_err());
            assert!(plan_change(&row, 101, 1).is_err());
            for (key, value) in [
                ("Item", json!(63188)),
                ("Level", json!(level - 1)),
                ("Exp", json!(exp - 1)),
                ("Satiety", json!(0)),
                ("ExpHundredths", json!(1)),
            ] {
                let mut bad = before.clone();
                bad["pet_inventory"][0][key] = value;
                let mut rejected = row.clone();
                rejected.state_json = bad.to_string();
                assert!(plan_change(&rejected, 101, 0).is_err());
            }
            let mut bad = before.clone();
            bad["pet_inventory"].as_array_mut().unwrap().push(json!({
                "Slot": 0, "Item": 63008, "Serial": 102, "Name": "",
                "Level": 1, "Exp": 0, "Satiety": 100,
                "EnchantCard": 0, "EnchantStage": 0
            }));
            let mut rejected = row;
            rejected.state_json = bad.to_string();
            assert!(plan_change(&rejected, 101, 0).is_err());
        }
    }

    #[test]
    fn source_cumulative_thresholds_and_no_artifact_earned_fraction() {
        let start = Growth {
            level: 1,
            exp: 0,
            remainder: 0,
        };
        let first = grow(start, 100).unwrap();
        assert_eq!(
            first,
            Growth {
                level: 1,
                exp: 1,
                remainder: 0
            }
        );
        assert_eq!(
            grow(first, 100).unwrap(),
            Growth {
                level: 2,
                exp: 2,
                remainder: 0
            }
        );
        assert_eq!(grow(first, 0).unwrap(), first);
        let cap = catalog().unwrap().thresholds[48];
        let nearing = Growth {
            level: 49,
            exp: cap - 1,
            remainder: 37,
        };
        assert_eq!(
            grow(nearing, 100).unwrap(),
            Growth {
                level: 50,
                exp: cap,
                remainder: 0
            }
        );
        assert!(
            grow(
                Growth {
                    level: 50,
                    exp: 0,
                    remainder: 0
                },
                100
            )
            .is_err()
        );
    }
    #[test]
    fn original_observed_rates_and_hundredths_arithmetic_only() {
        // Source catalogue confirms one +10 rule in each color; the actual
        // host still admits only the zero-rate production path. These are
        // arithmetic observations, not item, eligibility, or fatigue grants.
        let mut current = Growth {
            level: 1,
            exp: 0,
            remainder: 0,
        };
        for n in 1..=10 {
            current = observed_growth_candidate(current, 100, 1, 10).unwrap();
            assert_eq!(current.exp, n + n / 10);
            assert_eq!(u32::from(current.remainder), (n * 10) % 100);
        }
        let start = Growth {
            level: 1,
            exp: 1,
            remainder: 85,
        };
        assert_eq!(
            observed_growth_candidate(start, 1, 1, 20).unwrap(),
            Growth {
                level: 2,
                exp: 3,
                remainder: 5
            }
        );
        assert_eq!(
            observed_growth_candidate(start, 1, 1, 30).unwrap(),
            Growth {
                level: 2,
                exp: 3,
                remainder: 15
            }
        );
        assert_eq!(observed_growth_candidate(start, 0, 1, 30).unwrap(), start);
        for fatigue in [0, -1] {
            assert_eq!(
                observed_growth_candidate(start, 100, fatigue, 30).unwrap(),
                start
            );
        }
        assert_eq!(
            observed_growth_candidate(start, 100, 1, 0).unwrap(),
            grow(start, 100).unwrap()
        );
        let cap = catalog().unwrap().thresholds[48];
        let nearing = Growth {
            level: 49,
            exp: cap - 1,
            remainder: 75,
        };
        let capped = Growth {
            level: 50,
            exp: cap,
            remainder: 0,
        };
        assert_eq!(
            observed_growth_candidate(nearing, 100, 1, 30).unwrap(),
            capped
        );
        assert_eq!(
            observed_growth_candidate(start, 100, i32::MAX, 30).unwrap(),
            capped
        );
        assert_eq!(
            observed_growth_candidate(capped, 100, 1, 10).unwrap(),
            capped
        );
        for rate in [1, 9, 11, 31, u32::MAX] {
            assert!(observed_growth_candidate(start, 100, 1, rate).is_err());
        }
        let grown = observed_growth_candidate(start, 100, 10, 30).unwrap();
        assert_eq!(grown.exp, 14);
        assert_eq!(grown.remainder, 85);
        assert!(grown.level > start.level + 1);
    }

    #[test]
    fn no_direct_serial_substitution_or_artifact_growth() {
        let r=CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:17,job:0,state_json:json!({"pet_inventory":[{"Slot":1000,"Item":63008,"Serial":101,"Name":"pet","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}]}).to_string(),favorite_slot:0,other:Default::default()};
        assert!(plan_change(&r, 102, 0).is_err());
        let mut worn = r.clone();
        let mut state = r.state().unwrap();
        state["pet_inventory"].as_array_mut().unwrap().push(json!({"Slot":1027,"Item":1234,"Serial":1,"Name":"","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}));
        worn.state_json = state.to_string();
        assert!(plan_change(&worn, 101, 0).is_err());
        let p = plan_change(&r, 101, 0).unwrap().unwrap();
        assert_eq!(p.row.state().unwrap()["pet_inventory"][0]["Exp"], 1);
        assert_eq!(r.state().unwrap()["pet_inventory"][0]["Exp"], 0);
    }
    #[test]
    fn known_zero_rate_worn_records_keep_original_growth_and_assets() {
        // Pure persisted-state inputs only: no item acquisition, no dungeon
        // event or fabricated fatigue payment. The ordinary live entry and
        // settlement guards remain exclusively in prepare.
        let mut row=CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:17,job:0,state_json:json!({"pet_inventory":[{"Slot":1000,"Item":63008,"Serial":101,"Name":"pet","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}]}).to_string(),favorite_slot:0,other:Default::default()};
        let bare = plan_change(&row, 101, 0).unwrap().unwrap();
        let mut state = row.state().unwrap();
        for (i, item) in [2747155u32, 2747170, 2747185].into_iter().enumerate() {
            state["pet_inventory"].as_array_mut().unwrap().push(json!({"Slot":1027+i,"Item":item,"Serial":1,"Name":"","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}));
        }
        row.state_json = state.to_string();
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        let change = plan_current_owned_change(&snapshot, &row, &row, 101)
            .unwrap()
            .unwrap();
        let mut expected = state.clone();
        expected["pet_inventory"][0] = bare.row.state().unwrap()["pet_inventory"][0].clone();
        assert_eq!(change.row.state().unwrap(), expected);
        assert_eq!(row.state().unwrap(), state);
        assert_eq!(snapshot.characters, vec![row.clone()]);
        assert!(plan_current_owned_change(&snapshot, &row, &row, 102).is_err());
        let mut foreign = snapshot.clone();
        foreign.account.id = "other".into();
        assert!(plan_current_owned_change(&foreign, &row, &row, 101).is_err());
        for (idx, replacement) in [(1, 999999), (2, 2747155), (3, 2747187), (1, 63501)] {
            let mut invalid = row.clone();
            let mut invalid_state = state.clone();
            invalid_state["pet_inventory"][idx]["Item"] = json!(replacement);
            invalid.state_json = invalid_state.to_string();
            let mut own = snapshot.clone();
            own.characters[0] = invalid.clone();
            assert!(plan_current_owned_change(&own, &invalid, &invalid, 101).is_err());
        }
        let mut locked = row.clone();
        let mut locked_state = state.clone();
        locked_state["pet_locks"] = json!({"1027":true});
        locked.state_json = locked_state.to_string();
        let mut own = snapshot.clone();
        own.characters[0] = locked.clone();
        assert!(plan_current_owned_change(&own, &locked, &locked, 101).is_err());
    }
    // Fixed source-only F139 observation from the actual C# catalog probe.
    // This never constructs a pet, grants EXP, evaluates quest eligibility,
    // calls a growth planner, or admits another form to the ordinary catalog.
    #[test]
    fn original_evolution_catalog_boundaries_remain_observation_only() {
        let c = catalog().unwrap();
        let automatic = [
            (63000, 63001, 20, 315),
            (63019, 63020, 20, 315),
            (63027, 63029, 22, 388),
            (63032, 63033, 20, 315),
            (63036, 63037, 10, 71),
            (63188, 63189, 3, 5),
        ];
        let quest_forms = [
            (63001, 32),
            (63003, 15),
            (63020, 35),
            (63029, 36),
            (63033, 35),
            (63037, 30),
            (63189, 10),
            (63190, 15),
        ];
        // The source uses a positive transition in the quest Step table for
        // Evolves; these IDs are metadata only, not completed or open quests.
        let quest_steps = [
            (2102, true),
            (2104, true),
            (2105, true),
            (2108, true),
            (2109, false),
            (2110, false),
            (2111, true),
            (2112, true),
            (20624, true),
            (20625, true),
            (20626, true),
            (20627, true),
            (20628, true),
        ];
        let ordinary: BTreeSet<_> = c.forms.iter().map(|f| f[0]).collect();
        let auto_ids: BTreeSet<_> = automatic.iter().map(|v| v.0).collect();
        let quest_ids: BTreeSet<_> = quest_forms.iter().map(|v| v.0).collect();
        assert_eq!(ordinary.len(), 112);
        assert_eq!(auto_ids.len(), 6);
        assert_eq!(quest_ids.len(), 8);
        assert!(ordinary.is_disjoint(&auto_ids));
        assert!(ordinary.is_disjoint(&quest_ids));
        assert!(auto_ids.is_disjoint(&quest_ids));
        assert_eq!(c.thresholds.len(), 55);
        for (_, next, at, threshold) in automatic {
            assert!(quest_ids.contains(&next));
            assert_eq!(c.thresholds[at - 2], threshold);
            assert!(c.thresholds[at - 3] < threshold);
        }
        for (_, at) in quest_forms {
            assert!(c.thresholds[at - 3] < c.thresholds[at - 2]);
        }
        assert_eq!(
            quest_steps
                .iter()
                .map(|v| v.0)
                .collect::<BTreeSet<_>>()
                .len(),
            13
        );
        assert_eq!(quest_steps.iter().filter(|v| v.1).count(), 11);
        assert_eq!(quest_steps.iter().filter(|v| !v.1).count(), 2);
    }

    #[test]
    fn additional_ordinary_old_forms_keep_same_growth_and_rejections() {
        assert_eq!(catalog().unwrap().forms.len(), 112);
        assert!(catalog().unwrap().forms.iter().all(|v| {
            crate::period_inventory::classify(i64::from(v[0])) == 0
                && crate::period_inventory::classify(i64::from(v[1])) == 0
        }));
        for item in [63040, 63042, 63044, 63046, 63048]
            .into_iter()
            .chain(LEGACY_BATCH.into_iter().map(|v| v[0]))
            .chain(LEGACY_LATER_BATCH.into_iter().map(|v| v[0]))
            .chain(LEGACY_FINAL_BATCH.into_iter().map(|v| v[0]))
        {
            let row=CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:17,job:0,state_json:json!({"pet_inventory":[{"Slot":1000,"Item":item,"Serial":101,"Name":"pet","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}]}).to_string(),favorite_slot:0,other:Default::default()};
            let first = plan_change(&row, 101, 0).unwrap().unwrap().row;
            let second = plan_change(&first, 101, 0).unwrap().unwrap().row;
            let original = row.state().unwrap()["pet_inventory"][0].clone();
            let mut expected = original.clone();
            expected["Exp"] = json!(2);
            expected["Level"] = json!(2);
            assert_eq!(second.state().unwrap()["pet_inventory"][0], expected);
            for unknown in [63000, 63023, 63038, 63050, 63039, 63116] {
                let mut state = row.state().unwrap();
                state["pet_inventory"][0]["Item"] = json!(unknown);
                let mut modified = row.clone();
                modified.state_json = state.to_string();
                assert!(plan_change(&modified, 101, 0).is_err());
            }
            assert!(plan_change(&row, 102, 0).is_err());
        }
    }
}

#[cfg(test)]
mod campaign86_pet_tests {
    use super::*;

    #[test]
    #[ignore = "requires private AradForge story86 index"]
    fn equipped_pet_is_bound_to_paid_terminal_and_visit() {
        let book = crate::campaign86::configured().unwrap().unwrap();
        let layout = book.layout(3151).unwrap();
        let terminal = layout
            .rooms
            .iter()
            .position(|c| c.id == layout.boss || c.id == layout.target)
            .unwrap();
        let map = layout.rooms[terminal].id;
        let mut r = RoomRuntime {
            campaign86: true,
            phase: "Dungeon".into(),
            dungeon_id: layout.dungeon,
            map_id: map,
            room: terminal as i32,
            dungeon_entered_at_ticks: 638000000000000000,
            siroco_chain_quest: layout.quest,
            accepted_quests: vec![layout.quest],
            material_run_paid: true,
            entry_pet_serial: 101,
            pet_fatigue_paid: 1,
            settlement_started: true,
            op31_sent: true,
            ..Default::default()
        };
        r.killed_by_map
            .insert(map, book.rooms[&map].enemies.clone());
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 15,
            job: 2,
            state_json: json!({
                "accepted_quests":[3151], "completed_quests":[3150],
                "pet_inventory": [{
                    "Slot": 1000, "Item": 63008, "Serial": 101, "Name": "",
                    "Level": 1, "Exp": 0, "Satiety": 100,
                    "EnchantCard": 0, "EnchantStage": 0
                }]
            })
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        assert!(can_settle_story(&snapshot, &row).unwrap());
        let mut unsupported = row.clone();
        let mut state = row.state().unwrap();
        state["pet_inventory"][0]["Item"] = json!(63036);
        unsupported.state_json = state.to_string();
        let mut other = snapshot.clone();
        other.characters[0] = unsupported.clone();
        assert!(!can_settle_story(&other, &unsupported).unwrap());
        let pending = prepare(&snapshot, &row, &r).unwrap().unwrap();
        assert_eq!(pending.changed.unwrap().new.exp, 1);
        let token = Resolved {
            owner: pending.owner,
            role: pending.role,
            serial: pending.serial,
            visit: pending.visit,
        };
        assert!(token.matches(&row, &r));
        r.dungeon_entered_at_ticks += 1;
        assert!(!token.matches(&row, &r));
        r.pet_fatigue_paid = 0;
        assert!(prepare(&snapshot, &row, &r).is_err());
        r.pet_fatigue_paid = 1;
        r.op31_sent = false;
        assert!(prepare(&snapshot, &row, &r).is_err());
        r.op31_sent = true;
        r.accepted_quests.clear();
        assert!(prepare(&snapshot, &row, &r).is_err());
    }
}
