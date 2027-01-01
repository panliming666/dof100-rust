//! Ordinary pet artifact relocation only. Existing pet and artifact rows keep
//! their original serials, record attributes, quantities and stored identities.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_pet_artifact_metadata::{
    OriginalPetArtifactMetadata, original_pet_artifact_metadata,
};
use dof100_domain::native_pet_form_metadata::original_pet_form_source_metadata;
use serde_json::{Value, json};
use std::{collections::BTreeSet, fmt::Write};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
// The source PetInventory.Write uses the original JSON encoder. Preserve
// the existing Unicode data, including the pet's name, as uppercase UTF-16
// JSON escapes rather than changing the physical stored string.
pub(crate) fn source_state(state: &Value) -> Result<String, StoreError> {
    let raw = state.to_string();
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii() {
            out.push(ch);
        } else {
            let mut units = [0u16; 2];
            for &u in ch.encode_utf16(&mut units).iter() {
                write!(&mut out, "\\u{u:04X}").map_err(|_| invalid())?;
            }
        }
    }
    Ok(out)
}
fn rule(item: u32) -> Option<OriginalPetArtifactMetadata> {
    let meta = original_pet_artifact_metadata(item)?;
    // Six original ordinary low-owner-level templates, independently checked
    // against the source zero-rate / unrestricted-species / non-event catalog.
    let legacy_low = matches!(
        item,
        2_747_155 | 2_747_156 | 2_747_170 | 2_747_171 | 2_747_185 | 2_747_186
    ) && meta.raw_owner_level == 10
        && meta.raw_pet_level == 0
        && matches!(meta.raw_fame, 21 | 30);
    ((item < 100_000 || legacy_low)
        && meta.raw_experience_rate == 0
        && meta.raw_first_species == 0
        && meta.raw_second_species == 0
        && crate::period_inventory::classify(i64::from(item)) == 0)
        .then_some(meta)
}
#[cfg(test)]
pub(crate) fn metadata() -> Vec<Value> {
    use dof100_domain::native_pet_artifact_metadata::{
        PetArtifactRawColor, original_pet_artifact_catalog,
    };
    original_pet_artifact_catalog()
        .iter()
        .filter_map(|v| rule(v.template))
        .map(|r| {
            let color = match r.raw_color {
                PetArtifactRawColor::Red => "Red",
                PetArtifactRawColor::Blue => "Blue",
                PetArtifactRawColor::Green => "Green",
            };
            json!([
                r.template,
                color,
                r.raw_owner_level,
                r.raw_pet_level,
                r.raw_fame,
                r.raw_experience_rate,
                r.raw_first_species,
                r.raw_second_species
            ])
        })
        .collect()
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub(crate) from: u8,
    pub(crate) source: u16,
    pub(crate) first: u32,
    pub(crate) to: u8,
    pub(crate) target: u16,
    pub(crate) second: u32,
    pub(crate) count: u32,
}
fn bag_slot(slot: u16) -> bool {
    (160..=215).contains(&slot)
}
fn wire_slot(slot: u16) -> bool {
    (27..=29).contains(&slot)
}
fn worn_slot(slot: u16) -> bool {
    (1027..=1029).contains(&slot)
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 28 {
        return None;
    }
    let (from, to) = (body[0], body[11]);
    let source = u16::from_le_bytes(body[1..3].try_into().ok()?);
    let target = u16::from_le_bytes(body[12..14].try_into().ok()?);
    if !match (from, to) {
        (7, 7) => bag_slot(source) && (bag_slot(target) || target == u16::MAX),
        (7, 3) => bag_slot(source) && (wire_slot(target) || target == u16::MAX),
        (3, 7) => wire_slot(source) && (bag_slot(target) || target == u16::MAX),
        _ => false,
    } {
        return None;
    }
    Some(Request {
        from,
        source,
        first: u32::from_le_bytes(body[3..7].try_into().ok()?),
        to,
        target,
        second: u32::from_le_bytes(body[14..18].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
    })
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
fn slot(v: &Value) -> Option<u16> {
    u16::try_from(v.get("Slot")?.as_u64()?).ok()
}
fn item(v: &Value) -> Option<u32> {
    u32::try_from(v.get("Item")?.as_u64()?)
        .ok()
        .filter(|&n| n > 0)
}
fn serial(v: &Value) -> Option<u32> {
    u32::try_from(v.get("Serial")?.as_u64()?)
        .ok()
        .filter(|&n| n > 0)
}
fn creature(slot: u16) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn valid(rows: &[Value]) -> bool {
    let mut slots = BTreeSet::new();
    let mut serials = BTreeSet::new();
    rows.len() <= 277
        && rows.iter().all(|v| {
            let (Some(pos), Some(_), Some(serial)) = (slot(v), item(v), serial(v)) else {
                return false;
            };
            matches!(pos,0..=271|1000|1001|1027..=1029)
                && slots.insert(pos)
                && (!creature(pos) || serials.insert(serial))
        })
}
fn at(rows: &[Value], slot_id: u16) -> Option<usize> {
    rows.iter().position(|v| slot(v) == Some(slot_id))
}
fn raw_at(rows: &[Value], slot_id: u16) -> Option<&Value> {
    at(rows, slot_id).map(|i| &rows[i])
}
fn free(rows: &[Value]) -> Option<u16> {
    (160..=215).find(|&p| at(rows, p).is_none())
}
fn code(c: u32) -> u32 {
    if c == u32::MAX { 0 } else { c }
}
fn allowed(state: &Value, pos: u16) -> bool {
    ![
        "inventory_locks",
        "equipment_lock",
        "sort_lock",
        "adventure_item_expiry",
        "pet_inventory_locks",
        "pet_locks",
    ]
    .iter()
    .any(|field| {
        state.get(*field).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.keys().any(|k| k.parse::<u16>().ok() == Some(pos)))
        })
    })
}
fn copies(rows: &[Value]) -> Result<Vec<String>, StoreError> {
    let mut copies = Vec::new();
    for v in rows {
        let mut saved = v.clone();
        saved
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("Slot");
        copies.push(saved.to_string());
    }
    copies.sort();
    Ok(copies)
}
fn limits(row: &CharacterRecord, level: u8, r: OriginalPetArtifactMetadata) -> bool {
    u32::from(row.level) >= r.raw_owner_level && u32::from(level) >= r.raw_pet_level
}
fn old_eligible(row: &CharacterRecord, rows: &[Value], level: u8) -> bool {
    let mut colors = Vec::new();
    for v in rows.iter().filter(|v| slot(v).is_some_and(worn_slot)) {
        let Some(meta) = item(v).and_then(rule) else {
            return false;
        };
        if !known_fields(v) || !limits(row, level, meta) || colors.contains(&meta.raw_color) {
            return false;
        }
        colors.push(meta.raw_color);
    }
    true
}
/// Contribution of already legally worn, known ordinary pet artifacts only.
/// Source GrowthDungeons.Fame sums active artifact rules' Fame; these 56
/// explicitly verified rules have zero experience rate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExistingOrdinaryPetArtifactFame {
    pub worn_count: usize,
    pub fame: u32,
    pub experience_rate: u32,
}

/// Pure observation, not a combat or entry qualification decision. The
/// caller must prove the current owner separately; this narrow helper also
/// requires the exact current own physical role in the supplied snapshot.
/// It reuses the existing movement path's original known-rule predicates,
/// never changes that path, grows a pet, creates an item or updates Fame.
pub fn observe_existing_ordinary_artifact_fame(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    current_owner: Option<bool>,
) -> Result<Option<ExistingOrdinaryPetArtifactFame>, StoreError> {
    observe_existing_ordinary_pet_fame_components(snapshot, row, current_owner)
        .map(|observed| observed.map(|(artifact, _, _)| artifact))
}

type ExistingOrdinaryPetFameComponents = (
    ExistingOrdinaryPetArtifactFame,
    Option<dof100_domain::native_pet_basis_fame::ObservedPetBasisFame>,
    dof100_domain::native_enchant_fame_observation::EnchantFameComponent,
);

/// The same existing guarded observation, now reusing the complete fixed
/// pet basis and pet enchant lookups after every original artifact check
/// has succeeded.
/// The public artifact result remains unchanged; no separate lookup or
/// eligibility path is introduced.
fn observe_existing_ordinary_pet_fame_components(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    current_owner: Option<bool>,
) -> Result<Option<ExistingOrdinaryPetFameComponents>, StoreError> {
    if current_owner != Some(true)
        || row.id == 0
        || row.account_id.is_empty()
        || snapshot.revision < 0
        || snapshot.account.id != row.account_id
    {
        return Ok(None);
    }
    let mut selected = snapshot
        .characters
        .iter()
        .filter(|r| r.id == row.id && r.account_id == row.account_id);
    if selected.next() != Some(row) || selected.next().is_some() {
        return Ok(None);
    }
    let state = row.state()?;
    let Some(rows) = state.get("pet_inventory").and_then(Value::as_array) else {
        return Ok(None);
    };
    if !valid(rows) {
        return Ok(None);
    }
    let Ok(pets) = crate::pet_inventory::read_pets(row) else {
        return Ok(None);
    };
    let Some(main) = raw_at(rows, 1000) else {
        return Ok(None);
    };
    let Some(template) = item(main) else {
        return Ok(None);
    };
    let Some(form) = original_pet_form_source_metadata(template) else {
        return Ok(None);
    };
    let Some(level) = main
        .get("Level")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
    else {
        return Ok(None);
    };
    if !known_fields(main)
        || form.raw.egg
        || !crate::pet_moves::known_adult(template)?
        || matches!(form.source_resolved_species, 178 | 377)
        || form.raw.raw_maximum_level == 0
        || level < form.raw.raw_start_level
        || level > form.raw.raw_maximum_level
        || !allowed(&state, 1000)
        || !old_eligible(row, rows, level)
    {
        return Ok(None);
    }
    let mut result = ExistingOrdinaryPetArtifactFame {
        worn_count: 0,
        fame: 0,
        experience_rate: 0,
    };
    for worn in rows.iter().filter(|v| slot(v).is_some_and(worn_slot)) {
        let pos = slot(worn).ok_or_else(invalid)?;
        let meta = item(worn).and_then(rule).ok_or_else(invalid)?;
        if !allowed(&state, pos) || meta.raw_experience_rate != 0 {
            return Ok(None);
        }
        result.worn_count += 1;
        result.fame = result.fame.checked_add(meta.raw_fame).ok_or_else(invalid)?;
    }
    let pet_basis = dof100_domain::native_pet_basis_fame::observe_pet_basis_fame(
        dof100_domain::native_pet_basis_fame::ObservedEquippedPetTemplate::KnownObserved(template),
    );
    use dof100_domain::{
        native_avatar_enchant_fame_source_lookup::observe_card_source_rule,
        native_enchant_fame_observation::{
            EnchantFameComponent, ObservedEnchantFame, ObservedEnchantLocation,
            ObservedModCardFame, observe_enchant_fame,
        },
    };
    // Same typed read that was already required above. Only the observed
    // ordinary main pet contributes; no additional read or authority.
    let mut main_pets = pets.iter().filter(|pet| pet.slot == 1000);
    let pet_enchant = match (main_pets.next(), main_pets.next()) {
        (Some(pet), None) if pet.item == template => observe_enchant_fame(ObservedEnchantFame {
            location: ObservedEnchantLocation::Pet,
            card: pet.enchant_card,
            stage: pet.enchant_stage,
            original_rule: observe_card_source_rule(Some(pet.enchant_card)),
            mod_fallback: ObservedModCardFame::Unknown,
            shown_equipment_card: None,
        }),
        _ => EnchantFameComponent::Unobserved,
    };
    Ok(Some((result, pet_basis, pet_enchant)))
}
struct Plan {
    row: CharacterRecord,
    destination: u16,
}
fn plan(row: &CharacterRecord, r: Request) -> Result<Option<Plan>, StoreError> {
    if r.count != 1 || code(r.first) == 0 || r.from == r.to && r.source == r.target {
        return Ok(None);
    }
    let mut state = row.state()?;
    let original = state.clone();
    let Some(mut rows) = state
        .get("pet_inventory")
        .and_then(Value::as_array)
        .cloned()
    else {
        return Ok(None);
    };
    if !valid(&rows) || crate::pet_inventory::read_pets(row).is_err() {
        return Ok(None);
    }
    let old = rows.clone();
    let Some(main) = raw_at(&rows, 1000) else {
        return Ok(None);
    };
    let Some(template) = item(main) else {
        return Ok(None);
    };
    let Some(form) = original_pet_form_source_metadata(template) else {
        return Ok(None);
    };
    let Some(level) = main
        .get("Level")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
    else {
        return Ok(None);
    };
    if !known_fields(main)
        || form.raw.egg
        || !crate::pet_moves::known_adult(template)?
        || matches!(form.source_resolved_species, 178 | 377)
        || form.raw.raw_maximum_level == 0
        || level < form.raw.raw_start_level
        || level > form.raw.raw_maximum_level
        || !allowed(&state, 1000)
        || !old_eligible(row, &rows, level)
    {
        return Ok(None);
    }
    let destination = match (r.from, r.to) {
        (7, 7) => {
            if !bag_slot(r.source) {
                return Ok(None);
            }
            let dst = if r.target == u16::MAX {
                free(&rows).unwrap_or(u16::MAX)
            } else {
                r.target
            };
            if !bag_slot(dst)
                || dst == r.source
                || !allowed(&state, r.source)
                || !allowed(&state, dst)
            {
                return Ok(None);
            }
            let Some(src) = at(&rows, r.source) else {
                return Ok(None);
            };
            let incoming = &rows[src];
            if item(incoming) != Some(r.first)
                || item(incoming).and_then(rule).is_none()
                || !known_fields(incoming)
            {
                return Ok(None);
            }
            let outgoing = raw_at(&rows, dst);
            if code(r.second) != outgoing.and_then(item).unwrap_or(0)
                || outgoing.is_some_and(|v| !known_fields(v) || item(v).and_then(rule).is_none())
            {
                return Ok(None);
            }
            let mut incoming = rows.remove(src);
            if let Some(other) = at(&rows, dst) {
                let mut displaced = rows.remove(other);
                displaced["Slot"] = json!(r.source);
                rows.push(displaced);
            }
            incoming["Slot"] = json!(dst);
            rows.push(incoming);
            dst
        }
        (7, 3) | (3, 7) => {
            let equip = r.to == 3;
            let bag = if equip {
                r.source
            } else if r.target == u16::MAX {
                free(&rows).unwrap_or(u16::MAX)
            } else {
                r.target
            };
            if !bag_slot(bag) || !allowed(&state, bag) {
                return Ok(None);
            }
            let incoming = raw_at(&rows, bag);
            let added = incoming.and_then(item).and_then(rule);
            if incoming.is_some_and(|v| !known_fields(v)) || incoming.is_some() && added.is_none() {
                return Ok(None);
            }
            let mut wire = if equip { r.target } else { r.source };
            if wire == u16::MAX {
                let Some(meta) = added else {
                    return Ok(None);
                };
                let Some(old) = rows.iter().find(|v| {
                    slot(v).is_some_and(worn_slot)
                        && item(v)
                            .and_then(rule)
                            .is_some_and(|x| x.raw_color == meta.raw_color)
                }) else {
                    return Ok(None);
                };
                wire = slot(old).ok_or_else(invalid)? - 1000;
            }
            if !wire_slot(wire) || !allowed(&state, wire) || !allowed(&state, 1000 + wire) {
                return Ok(None);
            }
            let key = 1000 + wire;
            let worn = raw_at(&rows, key);
            let previous = worn.and_then(item).and_then(rule);
            if worn.is_some_and(|v| !known_fields(v)) || worn.is_some() && previous.is_none() {
                return Ok(None);
            }
            let source = if equip { incoming } else { worn };
            let target = if equip { worn } else { incoming };
            if source.and_then(item) != Some(r.first)
                || (r.target != u16::MAX || code(r.second) != 0)
                    && code(r.second) != target.and_then(item).unwrap_or(0)
            {
                return Ok(None);
            }
            if let Some(meta) = added {
                if !limits(row, level, meta)
                    || previous.is_some_and(|v| v.raw_color != meta.raw_color)
                    || rows.iter().any(|v| {
                        slot(v).is_some_and(|s| worn_slot(s) && s != key)
                            && item(v)
                                .and_then(rule)
                                .is_some_and(|v| v.raw_color == meta.raw_color)
                    })
                {
                    return Ok(None);
                }
            }
            let incoming = incoming.cloned();
            let worn = worn.cloned();
            rows.retain(|v| slot(v) != Some(key) && slot(v) != Some(bag));
            // Preserve original C# ordering: old worn row returns to the bag,
            // then the old bag row (if any) becomes the worn row.
            if let Some(mut v) = worn {
                v["Slot"] = json!(bag);
                rows.push(v);
            }
            if let Some(mut v) = incoming {
                v["Slot"] = json!(key);
                rows.push(v);
            }
            if equip { wire } else { bag }
        }
        _ => return Ok(None),
    };
    if !valid(&rows)
        || rows.len() != old.len()
        || copies(&rows)? != copies(&old)?
        || !old_eligible(row, &rows, level)
        || raw_at(&rows, 1000) != raw_at(&old, 1000)
    {
        return Ok(None);
    }
    state["pet_inventory"] = Value::Array(rows);
    for k in [
        "inventory",
        "gold",
        "equipment",
        "pet_quest_serial",
        "skill_switch_cn",
        "equipment_craft",
    ] {
        if state.get(k) != original.get(k) {
            return Ok(None);
        }
    }
    let mut next = row.clone();
    next.state_json = source_state(&state)?;
    let pets = crate::pet_inventory::read_pets(&next)?;
    crate::pet_inventory::pet_details_body(&pets)?;
    crate::pet_inventory::pet_bag_body(&pets)?;
    crate::pet_moves::validate_pet_quest_serial(&state)?;
    Ok(Some(Plan {
        row: next,
        destination,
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
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
    pub(crate) environment: &'a crate::quests::QuestEnvironment<'a>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn replies(
    snapshot: &crate::store::NativeAccountSnapshot,
    p: &Plan,
    r: Request,
    c: &Context<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let row = &p.row;
    let jade = crate::pet_moves::existing_jades(&row.state()?)?;
    let mut ack = vec![1, r.from];
    ack.extend(r.source.to_le_bytes());
    ack.extend(r.count.to_le_bytes());
    ack.push(r.to);
    ack.extend(p.destination.to_le_bytes());
    let mut packets = vec![packet(1, 19, ack)];
    let pets = crate::pet_inventory::read_pets(row)?;
    packets.push(packet(
        0,
        105,
        crate::pet_inventory::pet_details_body(&pets)?,
    ));
    packets.push(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?));
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, c.now)?;
    packets.push(packet(0, 13, worn));
    packets.push(packet(0, 14, weapon));
    packets.push(packet(0, 13, jade));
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
    let worn = r.from == 3 || r.to == 3;
    if worn {
        let runtime = crate::inventory::runtime_row(snapshot, row, c.now)?;
        let quests = crate::quests::NativeQuestCatalog::pinned()?;
        packets.push(packet(
            0,
            561,
            crate::quest_progress::NativeQuestProgressView::new(
                &runtime,
                quests,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                c.now,
            )?
            .active561()?,
        ));
        packets.push(packet(
            0,
            21,
            quests
                .entry_view(&runtime, c.environment)?
                .available_quest21()
                .to_vec(),
        ));
    }
    Ok(packets)
}
fn reject(r: Request) -> Outcome {
    let mut body = vec![0, 2, 0, r.from, r.to];
    body.extend(r.first.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 19, body)],
    }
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
    next.state_json = source_state(&next.state()?)?;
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
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:100,job:0,state_json:json!({
            "pet_inventory":[
              {"Slot":1000,"Item":63002,"Serial":4001,"Name":"小龙","Level":40,"Exp":1642,"Satiety":64,"EnchantCard":10006119,"EnchantStage":1,"ExpHundredths":5},
              {"Slot":160,"Item":63501,"Serial":111},{"Slot":161,"Item":63501,"Serial":222},
              {"Slot":162,"Item":64015,"Serial":333},{"Slot":163,"Item":63514,"Serial":444},
              {"Slot":164,"Item":64501,"Serial":555},{"Slot":165,"Item":63500,"Serial":666}
            ],"gold":12345,"inventory":[[121,10319635,2]]
        }).to_string(),favorite_slot:0,other:Default::default()}
    }
    fn request(from: u8, source: u16, first: u32, to: u8, target: u16, second: u32) -> Request {
        Request {
            from,
            source,
            first,
            to,
            target,
            second,
            count: 1,
        }
    }
    fn pet(state: &Value, pos: u16) -> &Value {
        raw_at(state["pet_inventory"].as_array().unwrap(), pos).unwrap()
    }
    #[test]
    fn independently_owned_rows_and_explicit_color_slots_preserve_pet_attributes() {
        assert_eq!(metadata().len(), 56);
        let row = fixture();
        let changed = plan(&row, request(7, 160, 63501, 7, 161, 63501))
            .unwrap()
            .unwrap()
            .row;
        assert!(changed.state_json.contains("\\u5C0F\\u9F99"));
        let st = changed.state().unwrap();
        assert_eq!(pet(&st, 160)["Serial"], 222);
        assert_eq!(pet(&st, 161)["Serial"], 111);
        let first = plan(&changed, request(7, 160, 63501, 3, 29, 0))
            .unwrap()
            .unwrap()
            .row;
        assert_eq!(pet(&first.state().unwrap(), 1029)["Serial"], 222);
        let swap = plan(&first, request(7, 161, 63501, 3, u16::MAX, 0))
            .unwrap()
            .unwrap();
        assert_eq!(swap.destination, 29);
        let st = swap.row.state().unwrap();
        assert_eq!(pet(&st, 1029)["Serial"], 111);
        assert_eq!(pet(&st, 161)["Serial"], 222);
        let second = plan(&swap.row, request(7, 162, 64015, 3, 27, 0))
            .unwrap()
            .unwrap()
            .row;
        let third = plan(&second, request(7, 164, 64501, 3, 28, 0))
            .unwrap()
            .unwrap()
            .row;
        let final_state = third.state().unwrap();
        assert_eq!(pet(&final_state, 1000), pet(&row.state().unwrap(), 1000));
        assert_eq!(pet(&final_state, 1027)["Item"], 64015);
        assert_eq!(pet(&final_state, 1028)["Item"], 64501);
        assert_eq!(final_state["gold"], 12345);
        let moved = plan(&third, request(3, 29, 63501, 7, u16::MAX, 0))
            .unwrap()
            .unwrap();
        assert_eq!(moved.destination, 160);
        assert_eq!(pet(&moved.row.state().unwrap(), 160)["Serial"], 111);
    }
    #[test]
    fn unknown_level_rate_color_stale_lock_and_first_auto_closed() {
        let row = fixture();
        for r in [
            request(7, 160, 63501, 3, u16::MAX, 0),
            request(7, 163, 63514, 3, 29, 0),
            request(7, 165, 63500, 3, 29, 0),
            request(7, 160, 63501, 7, 161, 0),
            request(7, 160, 63502, 3, 29, 0),
            request(7, 160, 63501, 7, 160, 63501),
            Request {
                count: 2,
                ..request(7, 160, 63501, 7, 166, 0)
            },
        ] {
            assert!(plan(&row, r).unwrap().is_none());
        }
        for field in [
            "inventory_locks",
            "pet_inventory_locks",
            "adventure_item_expiry",
        ] {
            let mut modified = row.clone();
            let mut state = row.state().unwrap();
            state[field] = json!({"160":true});
            modified.state_json = state.to_string();
            assert!(
                plan(&modified, request(7, 160, 63501, 7, 166, 0))
                    .unwrap()
                    .is_none()
            );
        }
        let mut modified = row.clone();
        let mut state = row.state().unwrap();
        state["pet_inventory"][1]["Expiry"] = json!(1);
        modified.state_json = state.to_string();
        assert!(
            plan(&modified, request(7, 160, 63501, 3, 29, 0))
                .unwrap()
                .is_none()
        );
        assert_eq!(row, fixture());
    }
    #[test]
    fn six_legacy_owner_level_ten_templates_preserve_original_instances() {
        let ids = [2747155, 2747156, 2747170, 2747171, 2747185, 2747186];
        let mut row = fixture();
        row.level = 10;
        let mut state = row.state().unwrap();
        state["pet_inventory"] = json!([
            {"Slot":1000,"Item":63000,"Serial":4003,"Name":"旧宠","Level":1,"Exp":0,"Satiety":64},
            {"Slot":160,"Item":2747155,"Serial":711},
            {"Slot":161,"Item":2747156,"Serial":712},
            {"Slot":162,"Item":2747170,"Serial":713},
            {"Slot":163,"Item":2747171,"Serial":714},
            {"Slot":164,"Item":2747185,"Serial":715},
            {"Slot":165,"Item":2747186,"Serial":716}
        ]);
        row.state_json = state.to_string();
        let original = copies(state["pet_inventory"].as_array().unwrap()).unwrap();
        for (anchor, idx) in [29_u16, 27, 28].into_iter().zip([0_usize, 2, 4]) {
            let item = ids[idx];
            let second = ids[idx + 1];
            let src = 160 + idx as u16;
            let r = request(7, src, item, 3, anchor, 0);
            let mut under = row.clone();
            under.level = 9;
            assert!(plan(&under, r).unwrap().is_none());
            let mut locked_row = row.clone();
            let mut state = locked_row.state().unwrap();
            state["pet_inventory_locks"] = json!({(src.to_string()): true});
            locked_row.state_json = state.to_string();
            assert!(plan(&locked_row, r).unwrap().is_none());
            row = plan(&row, r).unwrap().unwrap().row;
            row = plan(&row, request(7, src + 1, second, 3, u16::MAX, 0))
                .unwrap()
                .unwrap()
                .row;
            row = plan(&row, request(3, anchor, second, 7, src, 0))
                .unwrap()
                .unwrap()
                .row;
        }
        let after = row.state().unwrap();
        assert_eq!(
            copies(after["pet_inventory"].as_array().unwrap()).unwrap(),
            original
        );
        for id in [2747157, 2747172, 2747187, 2680000, 63500, 10006750] {
            assert!(rule(id).is_none());
        }
        assert_eq!(after["gold"], 12345);
        assert_eq!(after["inventory"], state["inventory"]);
    }
    fn fame_snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        }
    }

    fn existing_worn(items: &[u32]) -> CharacterRecord {
        // Only independent pure observations of already held legal rows.
        // This fixture does not acquire an item or construct a combat run.
        let mut row = fixture();
        let mut state = row.state().unwrap();
        let rows = state["pet_inventory"].as_array_mut().unwrap();
        rows.retain(|v| slot(v) == Some(1000));
        for (i, &template) in items.iter().enumerate() {
            rows.push(json!({"Slot":1027+i,"Item":template,"Serial":100+i}));
        }
        row.state_json = state.to_string();
        row
    }

    #[test]
    fn complete_original_ordinary_artifact_fame_observation() {
        use dof100_domain::native_pet_artifact_metadata::{
            PetArtifactRawColor, original_pet_artifact_catalog,
        };
        // Exact original source test uses detached prior held records, not
        // creation, natural growth, current entitlement or applied Fame.
        fn mix(digest: &mut u64, value: u32) {
            for byte in value.to_le_bytes() {
                *digest = (*digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        fn boundaries(requirement: u32, maximum: u8) -> Vec<u8> {
            let requirement = i64::from(requirement);
            let maximum = i64::from(maximum);
            let mut values = [
                1,
                maximum,
                (requirement - 1).clamp(1, maximum),
                requirement.clamp(1, maximum),
                (requirement + 1).clamp(1, maximum),
            ]
            .map(|level| u8::try_from(level).unwrap())
            .to_vec();
            values.sort_unstable();
            values.dedup();
            values
        }
        fn observe(
            owner: u8,
            pet_level: u8,
            worn: &[(u16, u32, u32)],
        ) -> Option<ExistingOrdinaryPetArtifactFame> {
            assert!((1..=100).contains(&owner) && (1..=50).contains(&pet_level));
            let mut rows = vec![json!({
                "Slot":1000,"Item":63008,"Serial":101,"Name":"",
                "Level":pet_level,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0
            })];
            for &(slot, item, serial) in worn {
                rows.push(json!({
                    "Slot":slot,"Item":item,"Serial":serial,"Name":"",
                    "Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0
                }));
            }
            let row = CharacterRecord {
                id: 1,
                account_id: "ordinary-fame-observation".into(),
                slot: 0,
                name: "FameObservation".into(),
                level: owner,
                job: 0,
                state_json: json!({"pet_inventory":rows}).to_string(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let snapshot = fame_snapshot(&row);
            let before = row.clone();
            let result =
                observe_existing_ordinary_artifact_fame(&snapshot, &row, Some(true)).unwrap();
            let combined =
                observe_existing_ordinary_pet_fame_components(&snapshot, &row, Some(true)).unwrap();
            assert_eq!(combined.map(|(artifact, _, _)| artifact), result);
            if let Some((_, basis, enchant)) = combined {
                assert_eq!(
                    enchant,
                    dof100_domain::native_enchant_fame_observation::EnchantFameComponent::Known {
                        fame: 0,
                        missing_source: Some(false)
                    }
                );
                assert_eq!(
                    basis,
                    Some(dof100_domain::native_pet_basis_fame::ObservedPetBasisFame {
                        fame_only: 315,
                        missing_source: false,
                    })
                );
            }
            assert_eq!(row, before);
            assert_eq!(snapshot.characters, vec![before]);
            result
        }
        fn mix_result(digest: &mut u64, result: Option<ExistingOrdinaryPetArtifactFame>) {
            // Source Active returns no rules for an ineligible worn record.
            // The native owner observer instead rejects that record; this
            // maps only the read-only count/contribution to source zero.
            for value in result.map_or([0, 0, 0], |view| {
                [
                    u32::try_from(view.worn_count).unwrap(),
                    view.fame,
                    view.experience_rate,
                ]
            }) {
                mix(digest, value);
            }
        }
        let form = original_pet_form_source_metadata(63008).unwrap();
        assert!(
            !form.raw.egg
                && form.raw.raw_start_level == 1
                && form.raw.raw_maximum_level == 50
                && form.raw.raw_output == 0
                && form.raw.raw_evolution_level == 0
                && !form.raw.raw_quest_flag
        );
        assert!(crate::pet_moves::known_adult(63008).unwrap());
        let rules = original_pet_artifact_catalog()
            .iter()
            .filter_map(|value| rule(value.template))
            .collect::<Vec<_>>();
        assert_eq!(rules.len(), 56);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut boundary_cases = 0;
        let mut eligible = 0;
        let mut rejected = 0;
        for meta in &rules {
            let id = meta.template;
            for owner in boundaries(meta.raw_owner_level, 100) {
                for pet_level in boundaries(meta.raw_pet_level, 50) {
                    for slot in [1027u16, 1028, 1029] {
                        let allowed = u32::from(owner) >= meta.raw_owner_level
                            && u32::from(pet_level) >= meta.raw_pet_level;
                        let result = observe(owner, pet_level, &[(slot, id, 102)]);
                        if allowed {
                            assert_eq!(
                                result,
                                Some(ExistingOrdinaryPetArtifactFame {
                                    worn_count: 1,
                                    fame: meta.raw_fame,
                                    experience_rate: 0
                                })
                            );
                            eligible += 1;
                        } else {
                            assert_eq!(result, None);
                            rejected += 1;
                        }
                        for value in [
                            0,
                            id,
                            u32::from(owner),
                            u32::from(pet_level),
                            u32::from(slot),
                        ] {
                            mix(&mut digest, value);
                        }
                        mix_result(&mut digest, result);
                        boundary_cases += 1;
                    }
                }
            }
        }
        assert_eq!(boundary_cases, 1_557);
        assert_eq!(eligible, 879);
        assert_eq!(rejected, 678);
        let reachable = rules
            .iter()
            .filter(|meta| meta.raw_owner_level <= 100 && meta.raw_pet_level <= 50)
            .collect::<Vec<_>>();
        assert_eq!(reachable.len(), 53);
        assert_eq!(
            rules.iter().filter(|meta| meta.raw_pet_level > 50).count(),
            3
        );
        let group = |color| {
            std::iter::once(0)
                .chain(
                    reachable
                        .iter()
                        .filter(|meta| meta.raw_color == color)
                        .map(|meta| meta.template),
                )
                .collect::<Vec<_>>()
        };
        let red = group(PetArtifactRawColor::Red);
        let blue = group(PetArtifactRawColor::Blue);
        let green = group(PetArtifactRawColor::Green);
        assert_eq!(
            [red.len() - 1, blue.len() - 1, green.len() - 1],
            [25, 21, 7]
        );
        let mut combinations = 0;
        for &r in &red {
            for &b in &blue {
                for &g in &green {
                    let mut worn = Vec::new();
                    let mut fame = 0;
                    for (index, id) in [r, b, g].into_iter().enumerate() {
                        if id != 0 {
                            worn.push((1027 + index as u16, id, 102 + index as u32));
                            fame += rule(id).unwrap().raw_fame;
                        }
                    }
                    let result = observe(100, 50, &worn);
                    assert_eq!(
                        result,
                        Some(ExistingOrdinaryPetArtifactFame {
                            worn_count: worn.len(),
                            fame,
                            experience_rate: 0
                        })
                    );
                    for value in [1, r, b, g] {
                        mix(&mut digest, value);
                    }
                    mix_result(&mut digest, result);
                    combinations += 1;
                }
            }
        }
        assert_eq!(combinations, 4_576);
        assert_eq!(format!("{digest:016x}"), "637c05ae3cece76c");
    }

    #[test]
    fn existing_ordinary_artifact_fame_observation_uses_original_rules() {
        for (items, expected) in [
            (&[][..], 0),
            (&[63501][..], 21),
            (&[63501, 64015, 64501][..], 63),
            (&[2747155, 2747170, 2747185][..], 81),
        ] {
            let row = existing_worn(items);
            let snapshot = fame_snapshot(&row);
            let physical = row.clone();
            assert_eq!(
                observe_existing_ordinary_artifact_fame(&snapshot, &row, Some(true)).unwrap(),
                Some(ExistingOrdinaryPetArtifactFame {
                    worn_count: items.len(),
                    fame: expected,
                    experience_rate: 0,
                })
            );
            let combined =
                observe_existing_ordinary_pet_fame_components(&snapshot, &row, Some(true)).unwrap();
            assert_eq!(
                combined,
                Some((
                    ExistingOrdinaryPetArtifactFame {
                        worn_count: items.len(),
                        fame: expected,
                        experience_rate: 0,
                    },
                    Some(dof100_domain::native_pet_basis_fame::ObservedPetBasisFame {
                        fame_only: 315,
                        missing_source: false,
                    }),
                    dof100_domain::native_enchant_fame_observation::EnchantFameComponent::Known {
                        fame: 0,
                        missing_source: Some(true)
                    },
                ))
            );
            assert_eq!(row, physical);
            assert_eq!(snapshot.characters, vec![physical]);
        }
    }

    #[test]
    fn existing_ordinary_pet_enchant_fame_source_stage_and_defaults() {
        use dof100_domain::native_enchant_fame_observation::EnchantFameComponent;
        // Detached numeric variants of the existing observation fixture,
        // never real enchant operations, game state changes or authority.
        for (card, stage, fame, missing) in [
            (10006119u32, 0u8, 139, false),
            (10006119, 1, 0, true),
            (0, 0, 0, false),
            (3697, 0, 0, true), // source title rule cannot contribute to pet
        ] {
            let mut row = existing_worn(&[63501]);
            let mut state = row.state().unwrap();
            let main = &mut state["pet_inventory"][0];
            main["EnchantCard"] = json!(card);
            main["EnchantStage"] = json!(stage);
            if card == 0 {
                main.as_object_mut().unwrap().shift_remove("EnchantCard");
                main.as_object_mut().unwrap().shift_remove("EnchantStage");
            }
            row.state_json = state.to_string();
            let snapshot = fame_snapshot(&row);
            let physical = row.clone();
            let observed =
                observe_existing_ordinary_pet_fame_components(&snapshot, &row, Some(true))
                    .unwrap()
                    .unwrap();
            assert_eq!(
                observed.2,
                EnchantFameComponent::Known {
                    fame,
                    missing_source: Some(missing),
                }
            );
            assert_eq!(
                observe_existing_ordinary_artifact_fame(&snapshot, &row, Some(true)).unwrap(),
                Some(observed.0)
            );
            assert_eq!(observed.0.fame, 21);
            assert_eq!(row, physical);
            assert_eq!(snapshot.characters, vec![physical]);
        }
    }

    #[test]
    fn existing_artifact_fame_rejects_unverified_owner_and_records() {
        let row = existing_worn(&[63501, 64015, 64501]);
        let snapshot = fame_snapshot(&row);
        for owner in [None, Some(false)] {
            assert_eq!(
                observe_existing_ordinary_artifact_fame(&snapshot, &row, owner).unwrap(),
                None
            );
        }
        let mut foreign = snapshot.clone();
        foreign.account.id = "other".into();
        assert_eq!(
            observe_existing_ordinary_artifact_fame(&foreign, &row, Some(true)).unwrap(),
            None
        );
        let mut stale = row.clone();
        stale.name = "newname".into();
        assert_eq!(
            observe_existing_ordinary_artifact_fame(&snapshot, &stale, Some(true)).unwrap(),
            None
        );
        let mut duplicate = snapshot.clone();
        duplicate.characters.push(row.clone());
        assert_eq!(
            observe_existing_ordinary_artifact_fame(&duplicate, &row, Some(true)).unwrap(),
            None
        );
        for items in [
            &[63501, 63501][..], // duplicate original group
            &[999999][..],       // no source rule
            &[2747157][..],      // not among the verified ordinary six
        ] {
            let invalid = existing_worn(items);
            let snapshot = fame_snapshot(&invalid);
            assert_eq!(
                observe_existing_ordinary_artifact_fame(&snapshot, &invalid, Some(true)).unwrap(),
                None
            );
        }
        let mut low = existing_worn(&[2747155]);
        low.level = 9;
        assert_eq!(
            observe_existing_ordinary_artifact_fame(&fame_snapshot(&low), &low, Some(true))
                .unwrap(),
            None
        );

        for (slot_id, field, value) in [
            (1000, "Level", json!(1)), // source min pet level not met
            (1000, "Serial", json!(0)),
            (1000, "Item", json!(0)),
            (1027, "unknown", json!(true)),
            (1027, "Serial", json!(0)),
        ] {
            let mut invalid = row.clone();
            let mut state = invalid.state().unwrap();
            let rows = state["pet_inventory"].as_array_mut().unwrap();
            let at = at(rows, slot_id).unwrap();
            rows[at][field] = value;
            invalid.state_json = state.to_string();
            assert_eq!(
                observe_existing_ordinary_artifact_fame(
                    &fame_snapshot(&invalid),
                    &invalid,
                    Some(true)
                )
                .unwrap(),
                None
            );
        }
        for pos in [1000, 1027] {
            let mut invalid = row.clone();
            let mut state = invalid.state().unwrap();
            state["pet_locks"] = json!({(pos.to_string()): true});
            invalid.state_json = state.to_string();
            assert_eq!(
                observe_existing_ordinary_artifact_fame(
                    &fame_snapshot(&invalid),
                    &invalid,
                    Some(true)
                )
                .unwrap(),
                None
            );
        }
    }
}
