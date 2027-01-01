//! Ordinary six-room ground receipts with original untimed bag placement.
use crate::{
    craft::NativeCraftView,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ItemRule {
    item: i64,
    equipment: bool,
    start: i32,
    end: i32,
    rarity: i32,
    worn_slot: i32,
    durability: u16,
    stack_capacity: i64,
    separate_copies: bool,
    voucher_days: i32,
    shared_stone: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PowerObjectRule {
    map: u32,
    code: u32,
    count: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PowerRewardRule {
    item: i64,
    weight: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    items: Vec<ItemRule>,
    #[serde(default)]
    power_objects: Vec<PowerObjectRule>,
    #[serde(default)]
    power_reward: Option<PowerRewardRule>,
}
fn catalog(dungeon: u32) -> Result<&'static Catalog, StoreError> {
    if dungeon == 10 {
        static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        return DATA
            .get_or_init(|| {
                let data: Catalog = serde_json::from_value(
                    crate::sky_castle_base_resource::combat_content()?.clone(),
                )
                .map_err(|_| invalid())?;
                if data.items.len() != 550
                    || !data.power_objects.is_empty()
                    || data.power_reward.is_some()
                {
                    return Err(invalid());
                }
                Ok(data)
            })
            .as_ref()
            .map_err(|error| *error);
    }
    if let Some((index, route)) = crate::ordinary_catalog::additional(dungeon) {
        static DATA_EXTRA: [OnceLock<Result<Catalog, StoreError>>;
            crate::ordinary_catalog::ADDITIONAL_COUNT] =
            [const { OnceLock::new() }; crate::ordinary_catalog::ADDITIONAL_COUNT];
        return DATA_EXTRA[index]
            .get_or_init(|| serde_json::from_slice(route.metadata).map_err(|_| invalid()))
            .as_ref()
            .map_err(|error| *error);
    }
    if dungeon != 3 {
        return Err(invalid());
    }
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-combat-catalog.json"
        ))
        .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
fn hell_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let resources = crate::stage_resources::configured()?.ok_or_else(invalid)?;
        let mut items = Vec::new();
        for item in resources.hell.legacy_equipment() {
            items.push(ItemRule {
                item: i64::from(item),
                equipment: true,
                start: 9,
                end: 64,
                rarity: 4,
                worn_slot: -1,
                durability: crate::repair_catalog::max_durability(item)?,
                stack_capacity: 1,
                separate_copies: false,
                voucher_days: 0,
                shared_stone: false,
            });
        }
        Ok(Catalog {
            items,
            power_objects: vec![],
            power_reward: None,
        })
    })
    .as_ref()
    .map_err(|e| *e)
}
fn campaign_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut items = vec![];
        for (item, worn_slot, rarity) in crate::campaign86::Campaign::story_items()? {
            let equipment = worn_slot > 0;
            items.push(ItemRule {
                item,
                equipment,
                start: if equipment { 9 } else { 121 },
                end: if equipment { 64 } else { 176 },
                rarity,
                worn_slot,
                durability: if equipment {
                    crate::repair_catalog::max_durability(item as u32)?
                } else {
                    0
                },
                stack_capacity: if equipment { 1 } else { i64::from(i32::MAX) },
                separate_copies: false,
                voucher_days: 0,
                shared_stone: false,
            });
        }
        Ok(Catalog {
            items,
            power_objects: vec![],
            power_reward: None,
        })
    })
    .as_ref()
    .map_err(|e| *e)
}

fn wisdom_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_value(crate::wisdom_pillar::pickup::metadata()?.clone())
            .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
/// Rules independently extracted from the fixed C# source for the exact
/// ordinary 3146 provider catalog, not the base dungeon-three item pool.
fn story3146_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::ordinary3_combat::validate_story3146_combat_catalog()?;
        let raw = include_bytes!("../resources/native-entry/story3146-pickup-catalog.json");
        let header: Value = serde_json::from_slice(raw).map_err(|_| invalid())?;
        if header["Schema"].as_u64() != Some(1)
            || header["SourceCommit"].as_str() != Some("68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            || header["Dungeon"].as_u64() != Some(3)
            || header["Quest"].as_u64() != Some(3146)
            || header["Level"].as_u64() != Some(5)
            || header["CombatCatalogSha256"].as_str()
                != Some("97edc299ce7551ad778cb1262684b3f9e99745e0c58a50b80cd97c2156e0d4ab")
        {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(raw).map_err(|_| invalid())?;
        let combat: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3146-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        let original = combat["Levels"][0]["Items"]
            .as_array()
            .ok_or_else(invalid)?;
        let mut ids = BTreeSet::new();
        if data.items.len() != 202
            || original.len() != 202
            || !data.power_objects.is_empty()
            || data.power_reward.is_some()
            || data.items.iter().any(|rule| {
                !ids.insert(rule.item)
                    || rule.item <= 0
                    || rule.stack_capacity <= 0
                    || !matches!(
                        (rule.start, rule.end),
                        (9, 64) | (65, 120) | (121, 176) | (233, 288)
                    )
                    || !original.iter().any(|item| {
                        item["Item"].as_i64() == Some(rule.item)
                            && item["Durability"].as_u64() == Some(u64::from(rule.durability))
                    })
            })
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
/// Independently generated exact third-visit source placement/period rules.
fn story3147_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3147_catalog::validate_story3147_source_catalog()?;
        let raw = include_bytes!("../resources/native-entry/story3147-pickup-catalog.json");
        use sha2::{Digest, Sha256};
        if raw.len() != 50480
            || format!("{:x}", Sha256::digest(raw))
                != "fea66a1da0a54888f4bbdbaba06c5d36374867cd1572c9989bc8f0c12df2e233"
        {
            return Err(invalid());
        }
        let header: Value = serde_json::from_slice(raw).map_err(|_| invalid())?;
        if header["Schema"].as_u64() != Some(1)
            || header["SourceCommit"].as_str() != Some("68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            || header["Dungeon"].as_u64() != Some(6)
            || header["Quest"].as_u64() != Some(3147)
            || header["Level"].as_u64() != Some(8)
            || header["CombatCatalogSha256"].as_str()
                != Some("cb82a2138d8ba1885fc6952329947cb4b7a81daf97ef7549ddb6d553816f1ee7")
        {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(raw).map_err(|_| invalid())?;
        let combat: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3147-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        let original = combat["Levels"][0]["Items"]
            .as_array()
            .ok_or_else(invalid)?;
        let mut ids = BTreeSet::new();
        if data.items.len() != 279
            || original.len() != 279
            || !data.power_objects.is_empty()
            || data.power_reward.is_some()
            || data
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .count()
                != 8
            || data.items.iter().any(|rule| {
                !ids.insert(rule.item)
                    || rule.item <= 0
                    || rule.stack_capacity <= 0
                    || !matches!(rule.voucher_days, 0 | 14)
                    || rule.voucher_days != crate::period_inventory::voucher_days(rule.item)
                    || (rule.voucher_days != 0 && !rule.separate_copies)
                    || rule.shared_stone
                    || rule.rarity == 7
                    || !matches!(
                        (rule.start, rule.end),
                        (9, 64) | (65, 120) | (121, 176) | (233, 288)
                    )
                    || !original.iter().any(|item| {
                        item["Item"].as_i64() == Some(rule.item)
                            && item["Durability"].as_u64() == Some(u64::from(rule.durability))
                    })
            })
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
/// Independently generated exact fourth-visit source placement/period rules.
fn story3148_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3148_catalog::validate_story3148_source_catalog()?;
        let raw = include_bytes!("../resources/native-entry/story3148-pickup-catalog.json");
        use sha2::{Digest, Sha256};
        if raw.len() != 35119
            || format!("{:x}", Sha256::digest(raw))
                != "19ebdeb97a8794faadfb2d4452113426bea8c1e50cc907dcd5aadb63cd13bf94"
        {
            return Err(invalid());
        }
        let header: Value = serde_json::from_slice(raw).map_err(|_| invalid())?;
        if header["Schema"].as_u64() != Some(1)
            || header["SourceCommit"].as_str() != Some("68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            || header["Dungeon"].as_u64() != Some(9)
            || header["Quest"].as_u64() != Some(3148)
            || header["Level"].as_u64() != Some(11)
            || header["CombatCatalogSha256"].as_str()
                != Some("5ccc4ce1b5843728952c3bd52873721a3d8af4e22eddcc568610e00d105da124")
        {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(raw).map_err(|_| invalid())?;
        let combat: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3148-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        let original = combat["Levels"][0]["Items"]
            .as_array()
            .ok_or_else(invalid)?;
        let mut ids = BTreeSet::new();
        if data.items.len() != 194
            || original.len() != 194
            || !data.power_objects.is_empty()
            || data.power_reward.is_some()
            || data
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .count()
                != 8
            || data.items.iter().any(|rule| {
                !ids.insert(rule.item)
                    || rule.item <= 0
                    || rule.stack_capacity <= 0
                    || !matches!(rule.voucher_days, 0 | 14)
                    || rule.voucher_days != crate::period_inventory::voucher_days(rule.item)
                    || (rule.voucher_days != 0 && !rule.separate_copies)
                    || rule.shared_stone
                    || rule.rarity == 7
                    || !matches!(
                        (rule.start, rule.end),
                        (9, 64) | (65, 120) | (121, 176) | (233, 288)
                    )
                    || !original.iter().any(|item| {
                        item["Item"].as_i64() == Some(rule.item)
                            && item["Durability"].as_u64() == Some(u64::from(rule.durability))
                    })
            })
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
/// Independently generated exact fifth-visit source placement/period rules.
fn story3149_pickup_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3149_pickup_catalog::validate_story3149_pickup_catalog()?;
        let raw = include_bytes!("../resources/native-entry/story3149-pickup-catalog.json");
        use sha2::{Digest, Sha256};
        if raw.len() != 68552
            || format!("{:x}", Sha256::digest(raw))
                != "70806cba94951522a457f16b39066ac6e6243411b718c83a9f3ff951a5788956"
        {
            return Err(invalid());
        }
        let header: Value = serde_json::from_slice(raw).map_err(|_| invalid())?;
        if header["Schema"].as_u64() != Some(1)
            || header["SourceCommit"].as_str() != Some("68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            || header["Dungeon"].as_u64() != Some(7)
            || header["Quest"].as_u64() != Some(3149)
            || header["Level"].as_u64() != Some(13)
            || header["CombatCatalogSha256"].as_str()
                != Some("74b428e4dd4c4e9aa97231ff51c25aacd25532331c3e09efdf97b61f54b11cf1")
        {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(raw).map_err(|_| invalid())?;
        let combat: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3149-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        let original = combat["Levels"][0]["Items"]
            .as_array()
            .ok_or_else(invalid)?;
        let mut ids = BTreeSet::new();
        if data.items.len() != 379
            || original.len() != 379
            || !data.power_objects.is_empty()
            || data.power_reward.is_some()
            || data
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .count()
                != 8
            || data.items.iter().any(|rule| {
                !ids.insert(rule.item)
                    || rule.item <= 0
                    || rule.stack_capacity <= 0
                    || !matches!(rule.voucher_days, 0 | 14)
                    || rule.voucher_days != crate::period_inventory::voucher_days(rule.item)
                    || (rule.voucher_days != 0 && !rule.separate_copies)
                    || rule.shared_stone
                    || rule.rarity == 7
                    || !matches!(
                        (rule.start, rule.end),
                        (9, 64) | (65, 120) | (121, 176) | (233, 288)
                    )
                    || !original.iter().any(|item| {
                        item["Item"].as_i64() == Some(rule.item)
                            && item["Durability"].as_u64() == Some(u64::from(rule.durability))
                    })
            })
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
pub struct OrdinaryPickupContext<'a> {
    pub runtime: &'a RoomRuntime,
    pub current_owner: bool,
    pub now: i64,
    /// Actual VisibleTogether(389), not the recommended-map predicate.
    pub journey_visible: bool,
    /// Original OperatingRules().Pickup, retaining disabled rows as well.
    pub pickup_rules: &'a Value,
    pub store_ok: bool,
}
pub struct OrdinaryPickupPlan {
    pub globals: Value,
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub candidate: Option<CharacterRecord>,
    pub candidate_globals: Option<Value>,
    /// Original UpdateJourneyAsync call after a newly committed pickup. The
    /// independent document stage receives count=1, never the stack quantity.
    pub journey_item_trigger: Option<i64>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) fn wallet(state: &Value, name: &str) -> i32 {
    state
        .get(name)
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0)
}
pub fn pickup_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &OrdinaryPickupContext<'_>,
) -> Result<bool, StoreError> {
    grant_supported(snapshot, row, context, false)
}
fn grant_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &OrdinaryPickupContext<'_>,
    separate_journey: bool,
) -> Result<bool, StoreError> {
    let state = row.state()?;
    Ok(
        crate::ordinary3_combat::combat_supported(snapshot, row, context.runtime)?
            && (!context.journey_visible || separate_journey)
            && context
                .pickup_rules
                .as_array()
                .is_some_and(|rules| rules.is_empty())
            && ["pending_operating_mail", "pending_pickup_announcements"]
                .iter()
                .all(|key| state.get(*key).is_none_or(Value::is_null)),
    )
}
fn place(state: &Value, items: &mut Vec<(i32, i64, i64)>, rule: &ItemRule, count: i64) -> bool {
    if rule.item <= 0 || rule.item >= i64::from(u32::MAX) || count <= 0 {
        return false;
    }
    let mut start = rule.start;
    let mut end = rule.end;
    if matches!(start, 9 | 65 | 121 | 177 | 233) {
        end = end.min(start + 31 + crate::tutorial_flags::expansion(state));
    }
    if rule.equipment {
        start = 9;
        end = 40 + crate::tutorial_flags::expansion(state);
    }
    let single = rule.equipment || rule.separate_copies || rule.stack_capacity == 1;
    if !single && count > rule.stack_capacity {
        return false;
    }
    if !single
        && let Some(old) = items.iter_mut().find(|old| {
            old.1 == rule.item
                && old.2 <= rule.stack_capacity - count
                && !crate::tutorial_flags::locked(state, old.0)
                && ((start..=end).contains(&old.0) || start == 65 && (3..=8).contains(&old.0))
        })
    {
        old.2 += count;
        return true;
    }
    let mut used = items.iter().map(|i| i.0).collect::<BTreeSet<_>>();
    if used.len() != items.len() {
        return false;
    }
    for slot in (start..=end).chain((3..=8).filter(|_| start == 65)) {
        if crate::tutorial_flags::locked(state, slot) {
            used.insert(slot);
        }
    }
    // No legal drop in this family needs more copies than available cells.
    let copies = if single { count } else { 1 };
    if copies > i64::from(end.saturating_sub(start) + 1 + if start == 65 { 6 } else { 0 }) {
        return false;
    }
    for _ in 0..copies {
        let Some(slot) = (start..=end)
            .chain((3..=8).filter(|_| start == 65))
            .find(|s| !used.contains(s))
        else {
            return false;
        };
        used.insert(slot);
        items.push((slot, rule.item, if single { 1 } else { count }));
    }
    true
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct Talisman {
    slot: i32,
    item: u32,
    sockets: Option<String>,
}
fn talismans(state: &Value) -> Result<Value, StoreError> {
    let Some(value) = state.get("talisman_inventory").filter(|v| !v.is_null()) else {
        return Ok(json!([]));
    };
    let mut rows: Vec<Option<Talisman>> =
        serde_json::from_value(value.clone()).map_err(|_| invalid())?;
    for row in rows.iter_mut().flatten() {
        if let Some(raw) = &row.sockets {
            let compact = raw
                .chars()
                .filter(|c| !c.is_ascii_whitespace())
                .collect::<String>();
            row.sockets = Some(STANDARD.encode(STANDARD.decode(compact).map_err(|_| invalid())?));
        }
    }
    serde_json::to_value(rows).map_err(|_| invalid())
}
fn advance_title(
    row: &CharacterRecord,
    state: &mut Value,
    id: u32,
    goal: i32,
) -> Result<(), StoreError> {
    if row.level < 10 || crate::quests::ids(&row.state()?, "completed_quests")?.contains(&id) {
        return Ok(());
    }
    let old = state
        .get("title_actions")
        .and_then(|v| v.get(id.to_string()))
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0);
    if old >= goal {
        return Ok(());
    }
    if state.get("title_actions").is_none_or(Value::is_null) {
        state["title_actions"] = json!({});
    }
    if let Some(actions) = state
        .get_mut("title_actions")
        .and_then(Value::as_object_mut)
    {
        actions.insert(id.to_string(), json!(old + 1));
    }
    Ok(())
}
pub(crate) fn commit_candidate(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    mut next: Value,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    // The new drop pool never includes an account-fixed material. Source strips
    // only its transient fixed-cell projection before persisting the character.
    if let Some(items) = next.get_mut("inventory").and_then(Value::as_array_mut) {
        items.retain(|item| {
            !item
                .as_array()
                .and_then(|a| a.first())
                .and_then(Value::as_i64)
                .is_some_and(|slot| (363..=374).contains(&slot))
        });
    }
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    let counts = &snapshot.globals["AccountFixedMaterials"][row.account_id.as_str()]["Counts"];
    let source = if counts
        .as_array()
        .is_some_and(|counts| counts.iter().any(|n| n.as_i64().is_some_and(|n| n > 0)))
    {
        // Selected already carries the positive fixed view after a source
        // refresh. Validate and undo that view before projecting it once;
        // physical callers and a stale zero-to-positive Selected stay raw.
        let physical = if crate::inventory::rows(&row.state()?)?
            .iter()
            .any(|(slot, _, _)| (363..=374).contains(slot))
        {
            crate::selection_switch::source_selected_physical(snapshot, row)?
        } else {
            row.clone()
        };
        crate::inventory::runtime_row(snapshot, &physical, now)?
    } else {
        row.clone()
    };
    let projected = crate::inventory::runtime_row(snapshot, &candidate, now)?;
    let pruned =
        crate::skill_switch_projection::prune_missing_on_commit(&source, &projected.state()?, now)?;
    if let Some(switch) = pruned.get("skill_switch_cn") {
        next["skill_switch_cn"] = switch.clone();
    } else {
        next.as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    }
    candidate.state_json = next.to_string();
    Ok(candidate)
}
pub(crate) fn credit_gold(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    amount: i32,
    now: i64,
) -> Result<Value, StoreError> {
    let mut globals = snapshot.globals.clone();
    if amount <= 0 {
        return Ok(globals);
    }
    let previous = globals
        .get("AdventureAccounts")
        .and_then(|a| a.get(&row.account_id));
    let account = crate::adventure_account::normalized_account(previous, now)?;
    let credited =
        crate::challenges::ChallengeCatalog::pinned()?.gain_gold(&account, amount, now)?;
    let credited = crate::adventure_account::account_challenges(previous, &credited, now)?;
    if !globals
        .get("AdventureAccounts")
        .is_some_and(Value::is_object)
    {
        globals["AdventureAccounts"] = json!({});
    }
    globals["AdventureAccounts"][&row.account_id] = credited;
    Ok(globals)
}
pub(crate) fn item_update(
    state: &Value,
    slot: i32,
    item: i64,
    count: i64,
    maximum: u16,
) -> Result<Vec<u8>, StoreError> {
    let mut attributes = [0; 143];
    crate::personal_cargo::apply_slot_seal(&mut attributes, state, slot);
    if maximum > 0 {
        let current = crate::personal_cargo::durability_at(state, slot)
            .unwrap_or(i32::from(maximum))
            .min(i32::from(maximum)) as u16;
        attributes[1..3].copy_from_slice(&current.to_le_bytes());
    }
    let mut body = vec![0, 1, 0];
    body.extend(
        dof100_wire::InventoryRow153 {
            slot: slot.clamp(0, 65535) as u16,
            template: item.clamp(0, i64::from(u32::MAX)) as u32,
            quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
            attributes,
        }
        .encode(),
    );
    NativeCraftView::read(state)?.project_packet(0, 14, &mut body)?;
    Ok(body)
}
/// Original GrantDungeonLoot's ordinary one-copy equipment delivery. Card
/// callers prove named, low-rarity, untimed equipment eligibility separately.
pub(crate) fn receive_gear(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    item: i64,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    if item <= 0
        || item >= i64::from(u32::MAX)
        || crate::period_inventory::voucher_days(item) != 0
        || crate::period_inventory::classify(item) & crate::period_inventory::SHARED_STONE != 0
    {
        return Err(invalid());
    }
    let state = row.state()?;
    let stones = talismans(&state)?;
    let original = crate::inventory::runtime_row(snapshot, row, now)?;
    let mut items = crate::tutorial_flags::inventory(&original.state()?, now);
    let rule = ItemRule {
        item,
        equipment: true,
        start: 9,
        end: 64,
        rarity: 0,
        worn_slot: 0,
        durability: crate::repair_catalog::max_durability(item as u32)?,
        stack_capacity: 1,
        separate_copies: true,
        voucher_days: 0,
        shared_stone: false,
    };
    if !place(&state, &mut items, &rule, 1) {
        return Ok(None);
    }
    let Some(written) =
        crate::tutorial_flags::write_received_untimed(&original, state, &items, now, |id| {
            (id == item).then_some(rule.durability)
        })?
    else {
        return Ok(None);
    };
    let mut next = written.state()?;
    next["talisman_inventory"] = stones;
    Ok(Some(next))
}
pub fn plan43(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot, row, body, context, false, false, false, false, false, None,
    )
}
/// Role/world/drop grant stage with an explicit later Journey document intent.
/// The caller commits and adopts the drop before attempting that independent
/// document CAS. A later failure preserves this result and original packets.
pub fn plan43_grant(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot, row, body, context, true, false, false, false, false, None,
    )
}

/// Current-owner ordinary 3146 only, with verified live receipt/room authority.
pub(crate) fn plan43_story3146_grant(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot, row, body, context, false, true, false, false, false, None,
    )
}
/// Current-owner ordinary 3147 only, with its own actual source item rules.
pub(crate) fn plan43_story3147_grant(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot, row, body, context, false, false, true, false, false, None,
    )
}
/// Current-owner ordinary 3148 only, with its own actual source item rules.
pub(crate) fn plan43_story3148_grant(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot, row, body, context, false, false, false, true, false, None,
    )
}
/// Current-owner ordinary 3149 only, with its own actual source item rules.
pub(crate) fn plan43_story3149_grant(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot, row, body, context, false, false, false, false, true, None,
    )
}
/// The actual Wisdom run and its published ground pool remain authoritative.
/// The callback supplies only original observed/system mythology entropy.
pub(crate) fn plan43_wisdom_grant(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
    options: &mut dyn FnMut(i64) -> Result<String, StoreError>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    plan43_inner(
        snapshot,
        row,
        body,
        context,
        true,
        false,
        false,
        false,
        false,
        Some(options),
    )
}
#[allow(clippy::too_many_arguments)]
fn plan43_inner(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryPickupContext<'_>,
    separate_journey: bool,
    story3146: bool,
    story3147: bool,
    story3148: bool,
    story3149: bool,
    mut wisdom_options: Option<&mut dyn FnMut(i64) -> Result<String, StoreError>>,
) -> Result<OrdinaryPickupPlan, StoreError> {
    let mut out = OrdinaryPickupPlan {
        globals: snapshot.globals.clone(),
        character: row.clone(),
        runtime: context.runtime.clone(),
        packets: vec![],
        candidate: None,
        candidate_globals: None,
        journey_item_trigger: None,
    };
    if !context.current_owner {
        out.packets.push(packet(1, 43, vec![0, 20, 0]));
        return Ok(out);
    }
    if snapshot.account.id != row.account_id {
        return Err(invalid());
    }
    if body.len() < 4 {
        if wisdom_options.is_some() {
            // Wisdom falls through to the original fixed-tutorial reader,
            // which rejects this body; it is not a silent story-room read.
            out.packets.push(packet(1, 43, vec![0, 22, 0]));
        }
        return Ok(out);
    }
    let key = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    let Some(drop) = context.runtime.ground_drops.get(&key) else {
        out.packets.push(packet(1, 43, vec![0, 22, 0]));
        return Ok(out);
    };
    if context.runtime.phase != "Dungeon" || drop.map != context.runtime.map_id {
        if wisdom_options.is_some() {
            out.packets.push(packet(1, 43, vec![0, 22, 0]));
        }
        return Ok(out);
    }
    let supported = if context.runtime.campaign86 {
        let r = context.runtime;
        r.pending_room.is_none()
            && !r.player_dead
            && r.dungeon_entered_at_ticks > 0
            && r.killed_by_map
                .get(&r.map_id)
                .is_some_and(|set| !set.is_empty())
            && snapshot.characters.contains(row)
            && drop.key == key
            && drop.count == 1
            && drop.raw.is_none()
            && drop.coin_source.is_none()
            && drop.scene >= 2000
            && key == 200000 + u32::from(drop.scene)
            && context.pickup_rules.as_array().is_some_and(Vec::is_empty)
            && campaign_pickup_catalog()?
                .items
                .iter()
                .any(|i| i.item == drop.item)
    } else if wisdom_options.is_some() {
        context.runtime.dungeon_id == crate::wisdom_pillar::DUNGEON
            && context.runtime.wisdom.as_ref().is_some_and(|run| {
                run.loot_granted
                    && run.boss_map == drop.map
                    && run
                        .loot_plan
                        .as_ref()
                        .is_some_and(|rows| rows.contains(&(drop.item, drop.count)))
            })
            && context.pickup_rules.as_array().is_some_and(Vec::is_empty)
    } else if story3146 {
        !context.journey_visible
            && context
                .pickup_rules
                .as_array()
                .is_some_and(|rules| rules.is_empty())
            && crate::story3146_combat::pickup_route_supported(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            && ["pending_operating_mail", "pending_pickup_announcements"]
                .iter()
                .all(|key| {
                    row.state()
                        .is_ok_and(|state| state.get(*key).is_none_or(Value::is_null))
                })
    } else if story3147 {
        !context.journey_visible
            && context
                .pickup_rules
                .as_array()
                .is_some_and(|rules| rules.is_empty())
            && crate::story3147_combat::pickup_route_supported(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            && ["pending_operating_mail", "pending_pickup_announcements"]
                .iter()
                .all(|key| {
                    row.state()
                        .is_ok_and(|state| state.get(*key).is_none_or(Value::is_null))
                })
    } else if story3148 {
        !context.journey_visible
            && context
                .pickup_rules
                .as_array()
                .is_some_and(|rules| rules.is_empty())
            && crate::story3148_combat::pickup_route_supported(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            && ["pending_operating_mail", "pending_pickup_announcements"]
                .iter()
                .all(|key| {
                    row.state()
                        .is_ok_and(|state| state.get(*key).is_none_or(Value::is_null))
                })
    } else if story3149 {
        !context.journey_visible
            && context
                .pickup_rules
                .as_array()
                .is_some_and(|rules| rules.is_empty())
            && crate::story3149_combat::pickup_route_supported(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            && ["pending_operating_mail", "pending_pickup_announcements"]
                .iter()
                .all(|key| {
                    row.state()
                        .is_ok_and(|state| state.get(*key).is_none_or(Value::is_null))
                })
    } else {
        grant_supported(snapshot, row, context, separate_journey)?
    };
    if !supported {
        return Err(invalid());
    }
    let state = row.state()?;
    let receipt = format!("pickup:{}:{key}", context.runtime.dungeon_entered_at_ticks);
    let replay = state
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
        .is_some_and(|r| r.contains_key(&receipt));
    // Never infer a live ground pickup from raw saved receipt names.
    if (context.runtime.campaign86 || story3146 || story3147 || story3148 || story3149)
        && drop.picked != replay
    {
        return Err(invalid());
    }
    let pickup_data = || {
        if crate::campaign86::expedition::active(drop.item)
            && crate::ordinary_catalog::native_ordinary(context.runtime.dungeon_id)
            && !context.runtime.campaign86
            && (drop.count == 1
                || ((4..=5).contains(&drop.count)
                    && drop.key == key
                    && context
                        .runtime
                        .hell86
                        .as_ref()
                        .is_some_and(|run| run.reserves_trophy(drop.map) && run.owns(drop))))
        {
            static TROPHY: OnceLock<Catalog> = OnceLock::new();
            return Ok(TROPHY.get_or_init(|| Catalog {
                items: vec![ItemRule {
                    item: crate::campaign86::expedition::ITEM,
                    equipment: false,
                    start: 121,
                    end: 176,
                    rarity: if crate::campaign86::j_profile() { 4 } else { 2 },
                    worn_slot: 0,
                    durability: 0,
                    stack_capacity: crate::campaign86::expedition::CAP,
                    separate_copies: false,
                    voucher_days: 0,
                    shared_stone: false,
                }],
                power_objects: vec![],
                power_reward: None,
            }));
        }
        if context
            .runtime
            .hell86
            .as_ref()
            .is_some_and(|r| r.owns(drop))
        {
            hell_pickup_catalog()
        } else if context.runtime.campaign86 {
            campaign_pickup_catalog()
        } else if context.runtime.dungeon_id == crate::wisdom_pillar::DUNGEON
            && context.runtime.wisdom.is_some()
        {
            wisdom_pickup_catalog()
        } else if story3146 {
            story3146_pickup_catalog()
        } else if story3147 {
            story3147_pickup_catalog()
        } else if story3148 {
            story3148_pickup_catalog()
        } else if story3149 {
            story3149_pickup_catalog()
        } else {
            catalog(context.runtime.dungeon_id)
        }
    };
    let mut granted = vec![];
    if !drop.picked && !replay {
        let mut next = state.clone();
        let gold = if drop.item == 0 {
            i32::try_from(drop.count).map_err(|_| invalid())?
        } else {
            0
        };
        if gold < 0 || wallet(&state, "gold").checked_add(gold).is_none() {
            out.packets.push(packet(1, 43, vec![0, 22, 0]));
            return Ok(out);
        }
        if drop.item != 0 {
            let rules = &pickup_data()?.items;
            let rule = rules
                .iter()
                .find(|r| r.item == drop.item)
                .ok_or_else(invalid)?;
            if rule.voucher_days != crate::period_inventory::voucher_days(rule.item)
                || rule.shared_stone
                || rule.rarity == 7 && wisdom_options.is_none()
            {
                return Err(invalid());
            }
            // Wisdom receives the retained Source Selected view, including
            // its twelve account-fixed cells. GetInventory reads that view
            // directly; projecting it as physical SQL would add/audit twice.
            // Keep the original byte-fence input and ordinary route unchanged.
            let original = if wisdom_options.is_some() {
                row.clone()
            } else {
                crate::inventory::runtime_row(snapshot, row, context.now)?
            };
            let before = crate::tutorial_flags::inventory(&original.state()?, context.now);
            let mut items = before.clone();
            if !place(&state, &mut items, rule, drop.count) {
                out.packets.push(packet(1, 43, vec![0, 22, 0]));
                return Ok(out);
            }
            let written = if let Some(options) = wisdom_options.as_mut() {
                crate::wisdom_pillar::pickup::write_received(
                    &original,
                    next,
                    &items,
                    context.now,
                    options,
                )?
            } else {
                crate::tutorial_flags::write_received_items(
                    &original,
                    next,
                    &items,
                    context.now,
                    |id| {
                        rules
                            .iter()
                            .find(|r| r.item == id && !r.shared_stone && r.rarity != 7)
                            .map(|r| r.durability)
                    },
                )?
            };
            let Some(written) = written else {
                out.packets.push(packet(1, 43, vec![0, 22, 0]));
                return Ok(out);
            };
            next = written.state()?;
            next["talisman_inventory"] = talismans(&state)?;
            if drop.count == 1
                && rule.rarity == 0
                && (11..=23).contains(&rule.worn_slot)
                && rule.worn_slot != 17
            {
                advance_title(row, &mut next, 6542, 100)?;
            }
            granted = crate::tutorial_flags::inventory(&next, context.now)
                .into_iter()
                .filter(|i| i.1 == drop.item && !before.contains(i))
                .collect();
        } else if gold > 0 {
            next["gold"] = json!(wallet(&state, "gold") + gold);
        }
        if matches!(gold, 7 | 77 | 777 | 1777) {
            advance_title(row, &mut next, 6541, 10)?;
        }
        if !next
            .get("dungeon_reward_receipts")
            .is_some_and(Value::is_object)
        {
            next["dungeon_reward_receipts"] = json!({});
        }
        next["dungeon_reward_receipts"][&receipt] = json!(true);
        let mut candidate = commit_candidate(snapshot, row, next, context.now)?;
        if wisdom_options.is_some() {
            candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
        }
        let globals = credit_gold(snapshot, row, gold, context.now)?;
        out.candidate = Some(candidate.clone());
        out.candidate_globals = Some(globals.clone());
        if !context.store_ok {
            out.packets.push(packet(1, 43, vec![0, 22, 0]));
            return Ok(out);
        }
        out.character = candidate;
        out.globals = globals;
        out.runtime.accepted_quests = crate::quests::accepted_ids(&out.character.state()?)?;
    }
    if drop.item == 0 {
        out.runtime
            .ground_drops
            .get_mut(&key)
            .ok_or_else(invalid)?
            .picked = true;
        if !drop.picked
            && drop.count > 0
            && wallet(&out.character.state()?, "gold") > wallet(&state, "gold")
        {
            out.journey_item_trigger = Some(0);
        }
        out.packets.push(packet(1, 43, vec![1]));
        out.packets.push(packet(
            0,
            39,
            crate::tutorial_combat::pickup_gold_body(key, row.id, drop.count as u32),
        ));
        let mut wallet_body = vec![0; 156];
        wallet_body[1] = 1;
        wallet_body[9..13]
            .copy_from_slice(&(wallet(&out.character.state()?, "gold") as u32).to_le_bytes());
        out.packets.push(packet(0, 14, wallet_body));
        return Ok(out);
    }
    if !drop.picked {
        if granted.is_empty() {
            out.packets.push(packet(1, 43, vec![0, 22, 0]));
            return Ok(out);
        }
        let saved = out.runtime.ground_drops.get_mut(&key).ok_or_else(invalid)?;
        saved.picked = true;
        saved.slot = granted[0].0;
        out.journey_item_trigger = Some(drop.item);
    }
    let drop = out.runtime.ground_drops.get(&key).ok_or_else(invalid)?;
    out.packets.push(packet(1, 43, vec![1]));
    let mut removed = key.to_le_bytes().to_vec();
    removed.extend(row.id.to_le_bytes());
    removed.extend([0; 8]);
    removed.extend(row.id.to_le_bytes());
    removed.extend((drop.slot as u16).to_le_bytes());
    removed.push(0);
    out.packets.push(packet(0, 39, removed));
    for (slot, item, count) in granted {
        let rule = pickup_data()?
            .items
            .iter()
            .find(|r| r.item == item)
            .ok_or_else(invalid)?;
        out.packets.push(packet(
            0,
            14,
            item_update(&out.character.state()?, slot, item, count, rule.durability)?,
        ));
    }
    let mut cera = vec![1];
    cera.extend((wallet(&out.character.state()?, "cera") as u32).to_le_bytes());
    cera.extend([0; 8]);
    out.packets.push(packet(0, 53, cera));
    Ok(out)
}

fn source_power_rule(
    runtime: &RoomRuntime,
    body: &[u8],
) -> Result<Option<(&'static PowerObjectRule, &'static PowerRewardRule)>, StoreError> {
    let Some(district) = crate::ordinary_catalog::district(runtime.dungeon_id) else {
        return Ok(None);
    };
    if !crate::ordinary3_object::is_object_report(body) {
        return Ok(None);
    }
    let code = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    let catalog = catalog(runtime.dungeon_id)?;
    let Some(rule) = catalog
        .power_objects
        .iter()
        .find(|row| row.map == runtime.map_id && row.code == code)
    else {
        return Ok(None);
    };
    let reward = catalog.power_reward.as_ref().ok_or_else(invalid)?;
    if rule.count <= 0
        || reward.item != district.power_item
        || reward.weight != district.power_weight
    {
        return Err(invalid());
    }
    Ok(Some((rule, reward)))
}

/// Recognizes a source object placement before the ordinary monster branch.
pub(crate) fn is_gate19_power_report(
    runtime: &RoomRuntime,
    body: &[u8],
) -> Result<bool, StoreError> {
    Ok(source_power_rule(runtime, body)?.is_some())
}

pub struct Gate19PowerContext<'a> {
    pub runtime: &'a RoomRuntime,
    pub current_owner: bool,
    pub store_ok: bool,
    pub now: i64,
}

pub struct Gate19PowerPlan {
    pub runtime: RoomRuntime,
    pub candidate: Option<CharacterRecord>,
    pub packets: Vec<EntryPacket>,
    pub failed_packets: Vec<EntryPacket>,
}

/// Source scene object material attempt. A recognized, permitted placement
/// consumes a finite per-entry count before drawing. A miss or failed bag
/// save preserves the consumed attempt; it is not a monster/ground pickup.
pub fn plan_gate19_power(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Gate19PowerContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<Option<Gate19PowerPlan>, StoreError> {
    let Some((rule, reward)) = source_power_rule(context.runtime, body)? else {
        return Ok(None);
    };
    let mut out = Gate19PowerPlan {
        runtime: context.runtime.clone(),
        candidate: None,
        packets: vec![],
        failed_packets: vec![],
    };
    if !context.current_owner
        || out.runtime.phase != "Dungeon"
        || out.runtime.dungeon_entered_at_ticks == 0
        || out.runtime.player_dead
        || out.runtime.siroco_chain_quest != 0
        || out.runtime.active_dungeon_route.is_some()
        || out.runtime.settlement_started
        || out.runtime.settlement_published
        || snapshot.account.id != row.account_id
    {
        return Ok(Some(out));
    }
    let used = out
        .runtime
        .destroyed_quest_objects
        .entry(rule.map)
        .or_default()
        .entry(rule.code)
        .or_default();
    if *used < 0 || *used >= rule.count {
        return Ok(Some(out));
    }
    *used += 1;
    let attempt = *used;
    let draw = random.draw(crate::ordinary3_combat::DrawKind::NextMax, 0, 10_000)?;
    if !(0..10_000).contains(&draw) {
        return Err(invalid());
    }
    if draw >= reward.weight {
        return Ok(Some(out));
    }

    crate::ordinary3_entry::feedback(
        &mut out.failed_packets,
        "材料未能放入，请检查材料栏剩余空间。",
    )?;
    if !context.store_ok {
        crate::ordinary3_entry::feedback(&mut out.packets, "材料未能放入，请检查材料栏剩余空间。")?;
        return Ok(Some(out));
    }
    let state = row.state()?;
    let receipt = format!(
        "power:{}:{}:{}:{}",
        context.runtime.dungeon_entered_at_ticks, rule.map, rule.code, attempt
    );
    if state["dungeon_reward_receipts"]
        .as_object()
        .is_some_and(|receipts| receipts.contains_key(&receipt))
    {
        return Ok(Some(out));
    }
    let item_rule = catalog(context.runtime.dungeon_id)?
        .items
        .iter()
        .find(|item| item.item == reward.item)
        .ok_or_else(invalid)?;
    if item_rule.equipment
        || item_rule.shared_stone
        || item_rule.voucher_days != 0
        || item_rule.stack_capacity <= 0
    {
        return Err(invalid());
    }
    let logical = crate::inventory::runtime_row(snapshot, row, context.now)?;
    let before = crate::tutorial_flags::inventory(&logical.state()?, context.now);
    let mut after = before.clone();
    if !place(&state, &mut after, item_rule, 1) {
        crate::ordinary3_entry::feedback(&mut out.packets, "材料未能放入，请检查材料栏剩余空间。")?;
        return Ok(Some(out));
    }
    let Some(written) = crate::tutorial_flags::write_received_items(
        &logical,
        state.clone(),
        &after,
        context.now,
        |item| (item == reward.item).then_some(item_rule.durability),
    )?
    else {
        crate::ordinary3_entry::feedback(&mut out.packets, "材料未能放入，请检查材料栏剩余空间。")?;
        return Ok(Some(out));
    };
    let mut next = written.state()?;
    next["talisman_inventory"] = talismans(&state)?;
    if !next["dungeon_reward_receipts"].is_object() {
        next["dungeon_reward_receipts"] = json!({});
    }
    next["dungeon_reward_receipts"][&receipt] = json!(true);
    let candidate = commit_candidate(snapshot, row, next, context.now)?;
    let logical_after = crate::inventory::runtime_row(snapshot, &candidate, context.now)?;
    for (slot, item, count) in
        crate::tutorial_flags::inventory(&logical_after.state()?, context.now)
            .into_iter()
            .filter(|item| item.1 == reward.item && !before.contains(item))
    {
        out.packets.push(packet(
            0,
            14,
            item_update(&candidate.state()?, slot, item, count, item_rule.durability)?,
        ));
    }
    if out.packets.is_empty() {
        return Err(invalid());
    }
    out.candidate = Some(candidate);
    Ok(Some(out))
}

// The exact public fixed-source placement artifact, not a base fallback.
#[cfg(test)]
mod story3146_pickup_catalog_tests {
    use super::*;

    #[test]
    fn source_story_rules_cover_exact_own_items_without_changing_base_catalog() {
        let story = story3146_pickup_catalog().unwrap();
        let base = catalog(3).unwrap();
        let story_ids = story
            .items
            .iter()
            .map(|item| item.item)
            .collect::<BTreeSet<_>>();
        let base_ids = base
            .items
            .iter()
            .map(|item| item.item)
            .collect::<BTreeSet<_>>();
        assert_eq!(story_ids.len(), 202);
        assert_eq!(base_ids.len(), 211);
        assert_eq!(story_ids.intersection(&base_ids).count(), 201);
        assert_eq!(story_ids.difference(&base_ids).count(), 1);
        assert!(catalog(0).is_err());
    }
}

#[cfg(test)]
mod story3147_pickup_catalog_tests {
    use super::*;

    #[test]
    fn actual_timed_rule_observes_elapsed_expiry_and_retained_slot() {
        // Detached source-rule writer observation, not a real player,
        // actual pickup, ground drop, store or qualifying entry.
        let rules = story3147_pickup_catalog().unwrap();
        let rule = rules
            .items
            .iter()
            .find(|rule| rule.voucher_days == 14)
            .unwrap();
        let slot = rule.start;
        let now = 1_000_000i64;
        let expiry = now + 14 * 86_400;
        let items = [(slot, rule.item, 1)];
        let retained_end = now + 500;
        let mut row = CharacterRecord {
            id: 1,
            account_id: "detached-period".into(),
            slot: 0,
            name: "detached".into(),
            level: 1,
            job: 9,
            favorite_slot: 0,
            state_json: json!({"inventory":[]}).to_string(),
            other: std::collections::BTreeMap::new(),
        };
        let observe = |row: &CharacterRecord| {
            crate::tutorial_flags::write_received_items(
                row,
                row.state().unwrap(),
                &items,
                now,
                |item| (item == rule.item).then_some(rule.durability),
            )
            .unwrap()
            .unwrap()
            .state()
            .unwrap()
        };
        let new = observe(&row);
        assert_eq!(
            new["adventure_item_expiry"][slot.to_string()],
            json!([rule.item, expiry])
        );
        assert_eq!(crate::tutorial_flags::inventory(&new, now), items);
        assert!(crate::tutorial_flags::inventory(&new, expiry).is_empty());

        row.state_json = json!({
            "inventory":[[slot,rule.item,1]],
            "adventure_item_expiry":{(slot.to_string()):[rule.item,retained_end]}
        })
        .to_string();
        let retained = observe(&row);
        assert_eq!(
            retained["adventure_item_expiry"][slot.to_string()],
            json!([rule.item, retained_end])
        );

        row.state_json = json!({
            "inventory":[[slot,rule.item,1]],
            "adventure_item_expiry":{(slot.to_string()):[rule.item,now-1]}
        })
        .to_string();
        let previous = row.state().unwrap();
        assert!(crate::tutorial_flags::inventory(&previous, now).is_empty());
        let renewed = observe(&row);
        assert_eq!(
            renewed["adventure_item_expiry"][slot.to_string()],
            json!([rule.item, expiry])
        );

        row.state_json = json!({"inventory":[[slot,rule.item,1]]}).to_string();
        let legacy = observe(&row);
        assert!(legacy.get("adventure_item_expiry").is_none());
    }

    #[test]
    fn source_timed_separate_copy_never_uses_a_full_group() {
        let rules = story3147_pickup_catalog().unwrap();
        let rule = rules
            .items
            .iter()
            .find(|rule| rule.voucher_days == 14)
            .unwrap();
        assert!(rule.separate_copies);
        let state = json!({});
        let mut occupied = (rule.start..=rule.end)
            .map(|slot| (slot, rule.item, 1))
            .collect::<Vec<_>>();
        assert_eq!((rule.start, rule.end), (65, 120));
        // Source PlaceInBag permits original quickbar fallback when the
        // normal consumable group is full. Only both full groups deny.
        assert!(place(&state, &mut occupied, rule, 1));
        assert_eq!(occupied.last(), Some(&(3, rule.item, 1)));
        occupied.extend((4..=8).map(|slot| (slot, rule.item, 1)));
        let before = occupied.clone();
        assert!(!place(&state, &mut occupied, rule, 1));
        assert_eq!(occupied, before);
    }

    #[test]
    fn actual_source_item_and_elapsed_duration_rules_match_existing_writer() {
        let catalog = story3147_pickup_catalog().unwrap();
        assert_eq!(catalog.items.len(), 279);
        assert_eq!(
            catalog
                .items
                .iter()
                .filter(|item| item.voucher_days == 14)
                .count(),
            8
        );
        assert!(catalog.items.iter().all(|item| item.voucher_days
            == crate::period_inventory::voucher_days(item.item)
            && (item.voucher_days == 0 || item.separate_copies)));
    }
}

#[cfg(test)]
mod story3148_pickup_catalog_tests {
    use super::*;
    #[test]
    fn actual_fourth_source_pickup_catalog_has_exact_period_rules() {
        let rules = story3148_pickup_catalog().unwrap();
        assert_eq!(rules.items.len(), 194);
        assert_eq!(
            rules
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .count(),
            8
        );
        assert!(
            rules
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .all(|rule| rule.separate_copies && (rule.start, rule.end) == (65, 120))
        );
    }
}
#[cfg(test)]
mod story3149_pickup_catalog_tests {
    use super::*;
    #[test]
    fn actual_fifth_source_pickup_catalog_has_exact_period_rules() {
        let rules = story3149_pickup_catalog().unwrap();
        assert_eq!(rules.items.len(), 379);
        assert_eq!(
            rules
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .count(),
            8
        );
        assert!(
            rules
                .items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .all(|rule| rule.separate_copies && (rule.start, rule.end) == (65, 120))
        );
    }
}

#[cfg(test)]
mod sky_castle_base_pickup_content_tests {
    use super::*;

    #[test]
    fn current_source_map10_shared_pickup_catalog_uses_only_original_rows() {
        let data = catalog(10).unwrap();
        let source = crate::sky_castle_base_resource::combat_content().unwrap();
        let original = source["Items"].as_array().unwrap();
        assert_eq!(data.items.len(), 550);
        assert_eq!(original.len(), 550);
        for (rule, raw) in data.items.iter().zip(original) {
            assert_eq!(raw["Item"], rule.item);
            assert_eq!(raw["Equipment"], rule.equipment);
            assert_eq!(raw["Start"], rule.start);
            assert_eq!(raw["End"], rule.end);
            assert_eq!(raw["Rarity"], rule.rarity);
            assert_eq!(raw["WornSlot"], rule.worn_slot);
            assert_eq!(raw["Durability"], rule.durability);
            assert_eq!(raw["StackCapacity"], rule.stack_capacity);
            assert_eq!(raw["SeparateCopies"], rule.separate_copies);
            assert_eq!(raw["VoucherDays"], rule.voucher_days);
            assert_eq!(raw["SharedStone"], rule.shared_stone);
        }
        assert_eq!(
            data.items
                .iter()
                .filter(|rule| rule.voucher_days == 14)
                .count(),
            8
        );
        assert!(data.power_objects.is_empty() && data.power_reward.is_none());
        assert_eq!(
            crate::ordinary_catalog::native_ordinary(10),
            crate::campaign86::k_profile()
        );
    }
}
