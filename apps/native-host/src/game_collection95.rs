//! Two Hendon Myre shops from the independently pinned I client.
//! No inferred text prices or lottery tiers. Charge the complete transaction
//! before publishing any reward, including account-wide soul/cube changes.
use super::*;
use crate::{
    dark_remodel::{GiftPlan, Reward},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::PreparedSessionCommand,
    terranium_sale::locked_for_craft,
};
use dof100_domain::native_shared_materials::SharedMaterialKind as Fixed;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[path = "game_collection95_choices.rs"]
mod choices;
pub(crate) use choices::extra_avatar;

const BAD: StoreError = StoreError::InvalidRecord;
const HASH: &str = "d70d09b4867e158cf35b78b30f10642ad6a5fbfc780ea37b09b2ceec9ffd77b8";
const O_HASH: &str = "32c6fafee3deee47f68a0b1c0b6cad8e94e865cbeec4d85067f331fbf6d88b85";
type Catalog = BTreeMap<u32, Rule>;
type CompassGroup = (u32, Vec<(u32, u8)>);
type CompassFloor = (u8, Vec<CompassGroup>);
type Bag = Vec<(i32, i64, i64)>;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Rule {
    shop: u32,
    raid: u32,
    extra: [u32; 2],
    price: i64,
    cost: [u32; 2],
    level: u32,
    material: bool,
    expert: bool,
    #[serde(rename = "box")]
    is_box: bool,
    limit: i64,
    pools: Vec<Vec<[u32; 3]>>,
    choices: Vec<choices::Choice>,
    conditional: Vec<choices::Conditional>,
    choose: u8,
    jobs: u16,
    days: u8,
    avatar: Option<choices::Avatar>,
    pet: bool,
    #[serde(skip)]
    hope_equipment: bool,
    gear: bool,
    craft: [u8; 2],
    package: bool,
    emblem: bool,
    fee: i64,
    abilities: Vec<Vec<u8>>,
    lottery: Vec<[u32; 3]>,
    compass: u8,
    floors: BTreeMap<u8, CompassFloor>,
    offers: BTreeMap<u32, [u32; 3]>,
    custody: BTreeMap<String, BTreeSet<u32>>,
}
pub(crate) fn validate() -> Result<(), StoreError> {
    if crate::campaign86::j_profile() {
        hope_catalog()?;
    }
    catalog().map(|_| ())
}

fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Option<Catalog>> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = std::env::var_os("DNF100_STORY86_DIR")?;
        let hash = if crate::campaign86::s_profile() {
            "8a9a26f6569402ca12fab067cbeee74e4f90a8a91855633237c8843721396a9a"
        } else if crate::campaign86::r_profile() {
            "c3f732f5f0357860666c4f3830bffe4d1fc7f7f87e4938ceaaaa13685633b4ae"
        } else if crate::campaign86::q_profile() {
            "ee9b32ee71c8db36424c53eb8e418f812709304b5e728ddd0d4a2decbaf5534b"
        } else if crate::campaign86::p_profile() {
            "db8159a57301691c109e0a3230fff0c0e1515a6c1f67338ee4b1c653f06a5798"
        } else if crate::campaign86::o_profile() {
            O_HASH
        } else {
            HASH
        };
        crate::stage_resources::read(std::path::Path::new(&root), "collection95.json", hash).ok()
    })
    .as_ref()
    .ok_or(BAD)
}

#[path = "game_growth_items.rs"]
pub(super) mod growth;

pub(crate) fn custody_contains(group: &str, item: u32) -> bool {
    crate::campaign86::p_profile()
        && catalog()
            .ok()
            .and_then(|c| c.get(&0))
            .and_then(|r| r.custody.get(group))
            .is_some_and(|items| items.contains(&item))
}
pub(crate) fn story86_category(item: u32) -> Option<(i32, i32)> {
    if !crate::campaign86::p_profile() {
        return None;
    }
    let rule = catalog().ok()?.get(&item)?;
    if rule.emblem {
        Some((289, 344))
    } else if rule.expert {
        Some((233, 288))
    } else if rule.gear {
        Some((9, 64))
    } else if rule.material {
        Some((121, 176))
    } else if rule.limit > 0 && item > 1 {
        Some((65, 120))
    } else {
        None
    }
}

const HOPE_BEFORE: u32 = 100000000;
const HOPE_AFTER: u32 = 100000065;
fn hope_goods(item: u32) -> bool {
    item == crate::hope_gear::FRAGMENT || crate::hope_gear::BOXES.contains(&item)
}

// Preserve the pinned legacy catalog exactly. Both Black Market shops share
// the same atomic purchase/open machinery but never enables unrelated stock.
fn hope_catalog() -> Result<&'static Catalog, StoreError> {
    use crate::hope_gear::{BOXES, BRIGHT, FRAGMENT, options};
    static DATA: OnceLock<Option<Catalog>> = OnceLock::new();
    DATA.get_or_init(|| {
        let limit = i64::from(i32::MAX);
        let mut rules = Catalog::new();
        rules.insert(
            BRIGHT,
            Rule {
                limit,
                material: true,
                ..Default::default()
            },
        );
        rules.insert(
            FRAGMENT,
            Rule {
                limit,
                shop: HOPE_BEFORE,
                material: true,
                cost: [BRIGHT, 1],
                ..Default::default()
            },
        );
        for source in BOXES {
            let mut groups = BTreeMap::<(u8, u8), Vec<[u32; 3]>>::new();
            for (id, tab, sub) in options(source) {
                groups.entry((tab, sub)).or_default().push([id, 1, 3]);
                if rules
                    .insert(
                        id,
                        Rule {
                            limit: 1,
                            hope_equipment: true,
                            ..Default::default()
                        },
                    )
                    .is_some()
                {
                    return None;
                }
            }
            let choices = groups
                .into_iter()
                .map(|((tab, sub), items)| (tab, sub, items))
                .collect();
            rules.insert(
                source,
                Rule {
                    shop: HOPE_BEFORE,
                    level: 86,
                    jobs: u16::MAX,
                    limit,
                    cost: [FRAGMENT, if source == 10307547 { 900 } else { 500 }],
                    is_box: true,
                    choices,
                    choose: 1,
                    ..Default::default()
                },
            );
        }
        (rules.len() == 1160).then_some(rules)
    })
    .as_ref()
    .ok_or(BAD)
}
fn shop_rules(item: u32) -> Result<&'static Catalog, StoreError> {
    if crate::campaign86::j_profile() && hope_goods(item) {
        hope_catalog()
    } else {
        catalog()
    }
}
fn durability(item: i64) -> Option<u16> {
    if crate::campaign86::j_profile() && crate::hope_gear::is_gear(item)
        || crate::campaign86::p_profile()
            && catalog()
                .ok()?
                .get(&u32::try_from(item).ok()?)
                .is_some_and(|r| r.gear)
    {
        crate::repair_catalog::max_durability(item.try_into().ok()?).ok()
    } else {
        Some(0)
    }
}

enum Action {
    Buy {
        shop: u32,
        item: u32,
        count: u32,
    },
    Open {
        item: u32,
        slot: u16,
        count: u32,
        selection: Vec<u8>,
    },
}
fn purchase(body: &[u8], room: &crate::room_loading::RoomRuntime) -> Result<Action, StoreError> {
    if body.len() != 17 || body[16] != 0 {
        return Err(BAD);
    }
    let read = |i: usize| u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
    let (item, count, shop, npc) = (read(0), read(4), read(8), read(12));
    let valid = match (room.town, room.area, shop, npc) {
        (19, 1..=2, 10257, 328) | (32, 3..=4, 10258, 460) => crate::campaign86::q_profile(),
        (39, 0, 10255, 200114) | (39, 0, 10256, 200115) => !hope_goods(item),
        (54, 0..=1, HOPE_BEFORE, 611) | (54, 1, HOPE_AFTER, 100000175) => {
            crate::campaign86::j_profile() && hope_goods(item)
        }
        _ => false,
    };
    if !valid || !(1..=65535).contains(&count) {
        return Err(BAD);
    }
    Ok(Action::Buy { shop, item, count })
}
fn opening(body: &[u8], item: u32) -> Result<Action, StoreError> {
    if !(body.len() == 6
        || body.len() == 8 && body[6..] == [0, 0]
        || (14..=2305).contains(&body.len()))
    {
        return Err(BAD);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let count = u32::from_le_bytes(body[2..6].try_into().unwrap());
    if !(1..=100).contains(&count) {
        return Err(BAD);
    }
    Ok(Action::Open {
        item,
        slot,
        count,
        selection: if body.len() >= 14 {
            body.to_vec()
        } else {
            vec![]
        },
    })
}

struct Stock<'a> {
    rules: &'a Catalog,
    state: Value,
    bag: Bag,
    pool: Value,
    changed: bool,
}
impl Stock<'_> {
    fn fixed(&mut self, k: Fixed, delta: i64) -> Result<(i32, i64), StoreError> {
        let slot = i32::from(k.slot());
        if locked_for_craft(&self.state, slot) {
            return Err(BAD);
        }
        let n = &mut self.pool["Counts"][k as usize];
        let total = n
            .as_i64()
            .and_then(|x| x.checked_add(delta))
            .filter(|x| (0..=i64::from(i32::MAX)).contains(x))
            .ok_or(BAD)?;
        *n = json!(total);
        self.changed = true;
        Ok((slot, total))
    }
    fn debit(&mut self, item: u32, mut count: i64, at: Option<i32>) -> Result<(), StoreError> {
        if let Some(k) = Fixed::from_item(item) {
            self.fixed(k, -count)?;
            return Ok(());
        }
        let rule = self.rules.get(&item).ok_or(BAD)?;
        for (slot, id, n) in &mut self.bag {
            if *id != i64::from(item)
                || at.is_some_and(|s| s != *slot)
                || !position(&self.state, rule, *slot)
                || locked_for_craft(&self.state, *slot)
            {
                continue;
            }
            let take = (*n).min(count);
            *n -= take;
            count -= take;
            if count == 0 {
                break;
            }
        }
        if count != 0 {
            return Err(BAD);
        }
        self.bag.retain(|v| v.2 > 0);
        Ok(())
    }
    fn credit(&mut self, item: u32, count: i64) -> Result<(i32, i64), StoreError> {
        if i64::from(item) == crate::growth_points::ITEM && crate::campaign86::s_profile() {
            return crate::growth_points::credit(&mut self.state, count).map(|n| (2, n));
        }
        if let Some(k) = Fixed::from_item(item) {
            return self.fixed(k, count);
        }
        let rule = self.rules.get(&item).ok_or(BAD)?;
        if count <= 0 || count > rule.limit {
            return Err(BAD);
        }
        let usable =
            |slot| position(&self.state, rule, slot) && !locked_for_craft(&self.state, slot);
        if let Some(r) = self
            .bag
            .iter_mut()
            .find(|r| r.1 == i64::from(item) && usable(r.0) && r.2 <= rule.limit - count)
        {
            r.2 += count;
            return Ok((r.0, r.2));
        }
        let slot = (if rule.emblem {
            289..=344
        } else if rule.expert {
            233..=288
        } else if rule.hope_equipment || rule.gear {
            9..=64
        } else {
            65..=176
        })
        .find(|&s| usable(s) && !self.bag.iter().any(|v| v.0 == s))
        .ok_or(BAD)?;
        self.bag.push((slot, i64::from(item), count));
        Ok((slot, count))
    }
}
fn position(state: &Value, rule: &Rule, slot: i32) -> bool {
    if rule.emblem {
        (289..=344).contains(&slot)
    } else if rule.expert {
        (233..=264 + crate::tutorial_flags::expansion(state)).contains(&slot)
    } else if rule.hope_equipment || rule.gear {
        (9..=40 + crate::tutorial_flags::expansion(state)).contains(&slot)
    } else if rule.material {
        crate::terranium_sale::material_slot(state, slot)
    } else {
        (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot)
            || (3..=8).contains(&slot)
    }
}

enum Receipt {
    Shop(i32, i64, i64),
    Gift(GiftPlan),
}
fn plan(
    rules: &Catalog,
    physical: &CharacterRecord,
    pool: Value,
    action: Action,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<(CharacterRecord, Value, Receipt), StoreError> {
    let state = physical.state()?;
    let (Action::Open { item, .. } | Action::Buy { item, .. }) = &action;
    if hope_goods(*item) {
        if !crate::campaign86::j_profile() || physical.level < 86 || physical.job >= 16 {
            return Err(BAD);
        }
        let done = crate::quests::NativeQuestCatalog::pinned()?.effective_completed(physical)?;
        let early = done.contains(&6170);
        let original = physical.level >= 90 && done.contains(&5936);
        if !early && !original {
            return Err(BAD);
        }
        // The early unlock only introduces 611. Liberation changes both
        // NPC and shop and must not synthesize any Black Market quests.
        if let Action::Buy { shop, .. } = &action {
            let allowed = if done.contains(&6356) {
                *shop == HOPE_AFTER && done.contains(&5936) && done.contains(&6045)
            } else {
                *shop == HOPE_BEFORE
            };
            if !allowed {
                return Err(BAD);
            }
        }
    }
    let bag = crate::period_inventory::effective_inventory(&state, now);
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len()
        || bag.iter().any(|r| r.2 <= 0)
    {
        return Err(BAD);
    }
    let mut s = Stock {
        rules,
        state,
        bag,
        pool,
        changed: false,
    };
    let receipt = match action {
        Action::Buy { shop, item, count } => {
            let rule = rules.get(&item).ok_or(BAD)?;
            let raid = matches!(shop, 10257 | 10258);
            if raid
                && (!crate::campaign86::q_profile()
                    || rule.raid != shop
                    || physical.level != if shop == 10257 { 86 } else { 90 }
                    || !crate::store::anton86::inspect(
                        physical,
                        u64::try_from(now).map_err(|_| BAD)?,
                    )?
                    .quest)
            {
                return Err(BAD);
            }
            if shop == 0
                || (!raid
                    && shop != rule.shop
                    && !(shop == HOPE_AFTER && rule.shop == HOPE_BEFORE && hope_goods(item)))
                || (rule.is_box && !rule.opens())
                || (item == 10002842 && !rule.permits(physical))
                || count == 0
                || (rule.price == 0 && rule.cost[0] == 0)
            {
                return Err(BAD);
            }
            let gold = s.state["gold"]
                .as_i64()
                .filter(|g| (0..=i64::from(i32::MAX)).contains(g))
                .ok_or(BAD)?;
            let total = rule
                .price
                .checked_mul(i64::from(count))
                .filter(|&v| v <= gold)
                .ok_or(BAD)?;
            s.state["gold"] = json!(gold - total);
            if rule.cost[0] != 0 {
                s.debit(
                    rule.cost[0],
                    i64::from(rule.cost[1]) * i64::from(count),
                    None,
                )?;
            }
            if rule.extra[0] != 0 {
                s.debit(
                    rule.extra[0],
                    i64::from(rule.extra[1]) * i64::from(count),
                    None,
                )?;
            }
            let (slot, total) = s.credit(item, i64::from(count))?;
            Receipt::Shop(slot, i64::from(item), total)
        }
        Action::Open {
            item,
            slot,
            count,
            selection,
        } => Receipt::Gift(choices::open_box(
            &mut s,
            physical,
            (item, slot, count, &selection),
            now,
            random,
        )?),
    };
    if s.changed {
        s.pool["Revision"] = json!(
            s.pool["Revision"]
                .as_i64()
                .and_then(|v| v.checked_add(1))
                .ok_or(BAD)?
        );
    }
    s.bag.sort_by_key(|r| r.0);
    let next = crate::tutorial_flags::write_received_items_with_craft(
        physical,
        s.state,
        &s.bag,
        now,
        |id| {
            u32::try_from(id)
                .ok()
                .filter(|i| rules.contains_key(i))
                .and_then(|_| durability(id))
        },
        |state, slot, item, count| {
            let Receipt::Gift(gift) = &receipt else {
                return Ok(true);
            };
            let Some(reward) = gift
                .rewards
                .iter()
                .find(|r| r.item == item && (r.upgrade != 0 || r.forge != 0))
            else {
                return Ok(true);
            };
            if reward.kind != "equipment" || count != 1 || !(9..=64).contains(&slot) {
                return Err(BAD);
            }
            let mut craft = crate::craft::NativeCraftView::read(state)?.states;
            craft.insert(
                slot,
                crate::craft::CraftState {
                    item,
                    upgrade: reward.upgrade,
                    forge: reward.forge,
                    ..Default::default()
                },
            );
            state["equipment_craft"] = serde_json::to_value(craft).map_err(|_| BAD)?;
            Ok(true)
        },
    )?
    .ok_or(BAD)?;
    let mut actual = crate::period_inventory::effective_inventory(&next.state()?, now);
    actual.sort_by_key(|r| r.0);
    if actual != s.bag {
        return Err(BAD);
    }
    if let Receipt::Gift(ref gift) = receipt {
        choices::new_avatars(&next, gift, now)?;
        if gift.rewards.iter().any(|r| r.kind == "creature") {
            let pets = crate::pet_inventory::read_pets(&next)?;
            crate::pet_inventory::pet_details_body(&pets)?;
            crate::pet_inventory::pet_bag_body(&pets)?;
        }
    }
    Ok((next, s.pool, receipt))
}

fn commit(
    s: &Session,
    svc: &Services,
    action: Action,
    now: i64,
) -> Result<(PreparedSessionCommand, Value, Receipt), StoreError> {
    let selected = s.selected.as_ref().ok_or(BAD)?;
    let observed = s.owner_snapshot.as_ref().ok_or(BAD)?;
    let live = svc.store.account_snapshot(&selected.account_id)?;
    let physical = crate::quest_shared_cube::physical_selected(observed, &live, selected)?;
    if crate::selection_session::fixed_view_revision(&live, &selected.account_id)?
        != s.roster_authority
            .get(&selected.id)
            .and_then(|a| a.fixed_revision)
    {
        return Err(BAD);
    }
    let before = crate::inventory::runtime_row(&live, &physical, now)?.state()?;
    let mut globals = live.globals.clone();
    let pool = &mut globals["AccountFixedMaterials"][&selected.account_id];
    let (Action::Open { item, .. } | Action::Buy { item, .. }) = &action;
    if hope_goods(*item)
        && !s.endpoint.binding()?.is_some_and(|binding| {
            binding.character == physical.id && binding.account == physical.account_id
        })
    {
        return Err(BAD);
    }
    let (candidate, updated, receipt) = plan(
        shop_rules(*item)?,
        &physical,
        pool.clone(),
        action,
        now,
        &mut TrustedLootRandom,
    )?;
    let next = crate::selection_switch::commit_projection(&live, &physical, &candidate, now)?;
    *pool = updated;
    let saved = svc
        .store
        .save_native_world_no_cera_delta_stage(&live, &next, &globals, true)?;
    Ok((saved, before, receipt))
}

fn publish_gift(
    w: &mut SharedWriter,
    saved: &PreparedSessionCommand,
    before: Value,
    gift: GiftPlan,
    now: i64,
) -> io::Result<()> {
    if catalog()
        .ok()
        .and_then(|c| c.get(&(gift.source as u32)))
        .is_some_and(|r| r.package)
    {
        let [lo, hi] = gift.slot.to_le_bytes();
        send(w, 1, 510, &[1, lo, hi])?;
    } else {
        send(w, 1, 160, &crate::dark_remodel::opened(&gift))?;
    }
    publish_inventory(w, saved, before, now)?;
    for packet in choices::new_avatars(&saved.character, &gift, now).map_err(db)? {
        send(w, 0, 916, &packet)?;
    }
    if gift.rewards.iter().any(|r| r.kind == "compass") {
        let state = saved.character.state().map_err(db)?;
        send(w, 0, 13, &crate::compass_display::body(&state).map_err(db)?)?;
    }
    if gift.rewards.iter().any(|r| r.kind == "creature") {
        let pets = crate::pet_inventory::read_pets(&saved.character).map_err(db)?;
        send(
            w,
            0,
            105,
            &crate::pet_inventory::pet_details_body(&pets).map_err(db)?,
        )?;
        send(
            w,
            0,
            13,
            &crate::pet_inventory::pet_bag_body(&pets).map_err(db)?,
        )?;
    }
    Ok(())
}

fn publish_inventory(
    w: &mut SharedWriter,
    saved: &PreparedSessionCommand,
    before: Value,
    now: i64,
) -> io::Result<()> {
    let after = crate::inventory::runtime_row(&saved.snapshot, &saved.character, now)
        .map_err(db)?
        .state()
        .map_err(db)?;
    if crate::campaign86::s_profile()
        && crate::growth_points::balance(&before).map_err(db)?
            != crate::growth_points::balance(&after).map_err(db)?
    {
        send_points_wallet(w, Some(&saved.character))?;
    }
    let old = crate::period_inventory::effective_inventory(&before, now);
    let current = crate::period_inventory::effective_inventory(&after, now);
    for slot in old
        .iter()
        .chain(&current)
        .map(|r| r.0)
        .collect::<BTreeSet<_>>()
    {
        let prior = old.iter().find(|r| r.0 == slot);
        let next = current.iter().find(|r| r.0 == slot);
        if prior != next {
            let (item, count) = next.map_or((i64::from(u32::MAX), 0), |r| (r.1, r.2));
            let body = crate::ordinary3_pickup::item_update(
                &after,
                slot,
                item,
                count,
                durability(item).ok_or_else(|| db(BAD))?,
            )
            .map_err(db)?;
            send(w, 0, 14, &body)?;
        }
    }
    Ok(())
}
pub(super) fn apply(
    w: &mut SharedWriter,
    s: &mut Session,
    svc: &Services,
    opcode: u16,
    body: &[u8],
    millis: i64,
) -> io::Result<bool> {
    if !matches!(opcode, 21 | 160 | 510) || !crate::campaign86::single_awakening() {
        return Ok(false);
    }
    let now = millis.div_euclid(1000);
    let action = if opcode == 21 {
        if body.len() < 12 {
            return Ok(false);
        }
        let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
        let item = u32::from_le_bytes(body[..4].try_into().unwrap());
        if !(matches!(shop, 10255 | 10256)
            // Stale P clients can still submit 257/258. Acknowledge these
            // with the same denial as a wrong NPC, never a silent drop.
            || crate::campaign86::q_profile() && matches!(shop, 257 | 258 | 10257 | 10258)
            || crate::campaign86::j_profile() && hope_goods(item))
        {
            return Ok(false);
        }
        purchase(body, &s.room_runtime)
    } else {
        let Some(row) = s.selected.as_ref().filter(|_| body.len() >= 2) else {
            return Ok(false);
        };
        let slot = i32::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
        let bag = crate::period_inventory::effective_inventory(&row.state().map_err(db)?, now);
        let Some(item) = bag
            .iter()
            .find(|r| r.0 == slot)
            .and_then(|r| u32::try_from(r.1).ok())
        else {
            return Ok(false);
        };
        if !shop_rules(item).is_ok_and(|c| c.get(&item).is_some_and(|r| r.opens())) {
            return Ok(false);
        }
        if shop_rules(item).is_ok_and(|c| c[&item].package) {
            if opcode == 510 && body.len() == 3 && body[2] == 0 {
                Ok(Action::Open {
                    item,
                    slot: slot as u16,
                    count: 1,
                    selection: vec![],
                })
            } else {
                Err(BAD)
            }
        } else if opcode == 510 {
            return Ok(false);
        } else {
            opening(body, item)
        }
    };
    let lobby_ok = match &action {
        Ok(Action::Buy {
            shop: shop @ (10257 | 10258),
            ..
        }) => super::anton86::exchange_lobby(s, *shop),
        _ => s.anton86.is_none(),
    };
    let result = if current_town_owner(s, svc)?
        && s.room_runtime.phase == "Town"
        && !s.anton_channel
        && lobby_ok
        && s.ordinary_run.is_none()
    {
        action.and_then(|a| commit(s, svc, a, now))
    } else {
        Err(BAD)
    };
    match result {
        Ok((saved, before, receipt)) => {
            title_bead_delivery::adopt_saved(s, &saved).map_err(db)?;
            match receipt {
                Receipt::Shop(slot, item, total) => {
                    let outcome = crate::terranium_purchase::material_receipt(
                        saved, before, slot, item, total,
                    );
                    crate::level_gold_shop::publish(outcome, now, |p| {
                        w.write_packet(
                            MessageKey {
                                class: p.class,
                                opcode: p.opcode,
                            },
                            &p.body,
                            p.compressed,
                        )
                        .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                Receipt::Gift(plan) => publish_gift(w, &saved, before, plan, now)?,
            }
        }
        Err(StoreError::InvalidRecord | StoreError::RevisionConflict | StoreError::Unavailable) => {
            send(w, 1, opcode, &[0, 4, 0])?
        }
        Err(e) => return Err(db(e)),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Pick(i64);
    impl LootRandom for Pick {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            assert!((min..max).contains(&self.0));
            Ok(self.0)
        }
    }
    fn user(bag: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            level: 86,
            name: "exchange".into(),
            account_id: "test".into(),
            slot: 0,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({"inventory":bag,"equipment":[],"gold":1000000000}).to_string(),
        }
    }
    fn pool() -> Value {
        json!({"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,20,20,20,20,10,30]})
    }
    fn buy(shop: u32, item: u32, count: u32) -> Action {
        Action::Buy { shop, item, count }
    }
    fn open(item: u32) -> Action {
        Action::Open {
            item,
            slot: 65,
            count: 1,
            selection: vec![],
        }
    }
    fn run(
        row: &CharacterRecord,
        pool: Value,
        action: Action,
        pick: i64,
    ) -> Result<(CharacterRecord, Value, Receipt), StoreError> {
        plan(catalog()?, row, pool, action, 1798300000, &mut Pick(pick))
    }
    #[test]
    #[ignore = "private S index"]
    fn starter86_s_compass_and_children() {
        if !crate::campaign86::s_profile() {
            return;
        }
        let c = catalog().unwrap();
        for id in [490711039, 490711114, 490711115] {
            let mut who = user(json!([[65, id, 2]]));
            for n in 1..=2 {
                let (saved, _, Receipt::Gift(g)) = run(&who, pool(), open(id), 0).unwrap() else {
                    panic!()
                };
                let state = saved.state().unwrap();
                let packet = crate::compass_display::body(&state).unwrap();
                assert_eq!(packet.len(), 3 + 153 * n);
                assert_eq!(g.rewards[0].kind, "compass");
                let entry = &packet[3 + 153 * (n - 1)..];
                assert_eq!(usize::from(entry[0]), n - 1);
                assert_eq!(
                    u32::from_le_bytes(entry[2..6].try_into().unwrap()),
                    g.rewards[0].item as u32
                );
                assert_ne!(entry[128], 0);
                assert!((39..=41).contains(&entry[137]));
                who = saved;
            }
            assert!(run(&who, pool(), open(id), 0).is_err());
            let mut state = who.state().unwrap();
            state["inventory"] = json!([[65, id, 1]]);
            let sample = state["miang_compasses"][0].clone();
            state["miang_compasses"] = json!(
                (0..100)
                    .map(|n| {
                        let mut e = sample.clone();
                        e["Slot"] = json!(n);
                        e
                    })
                    .collect::<Vec<_>>()
            );
            who.state_json = state.to_string();
            assert!(run(&who, pool(), open(id), 0).is_err());
        }
        for id in [10159810, 10159815] {
            let who = user(json!([[65, id, 1]]));
            assert_eq!(c[&id].choices.len(), 41);
            for (cat, sub, group) in &c[&id].choices {
                run(&who, pool(), choose(id, *cat, *sub, &[group[0][0]], &[]), 0)
                    .unwrap_or_else(|e| panic!("category {id} {cat} {sub} {e:?}"));
            }
            assert!(
                run(
                    &who,
                    pool(),
                    choose(id, 8, 4, &[c[&id].choices[0].2[0][0]], &[]),
                    0
                )
                .is_err()
            );
        }
        for id in [
            2680814, 2680815, 2680816, 2680817, 2680818, 2749508, 2749643, 10005523, 490000091,
            2683249, 10002842, 10002843,
        ] {
            for job in 0..16 {
                if !c[&id].conditional.iter().any(|(j, _, _, _)| *j == job) {
                    continue;
                }
                let mut who = user(json!([[65, id, 1]]));
                who.job = job;
                for level in [86, 90, 100] {
                    who.level = level;
                    run(&who, pool(), open(id), 0)
                        .unwrap_or_else(|e| panic!("conditional {id} {job} {level} {e:?}"));
                }
            }
        }
        let who = user(json!([[65, 490700958, 1]]));
        let (_, _, Receipt::Gift(g)) =
            run(&who, pool(), choose(490700958, 0, 0, &[101600037], &[]), 0).unwrap()
        else {
            panic!()
        };
        assert_eq!(g.new_avatar_slots.len(), 1);
    }
    #[test]
    #[ignore = "private J profile"]
    fn hope_conversion_exchange_and_native_choice() {
        use crate::hope_gear::{BOXES, BRIGHT, FRAGMENT, options};
        let apply = |r: &CharacterRecord, action: Action| {
            plan(
                hope_catalog().unwrap(),
                r,
                pool(),
                action,
                1798300000,
                &mut Pick(0),
            )
        };
        let mut row = user(json!([[121, BRIGHT, 900]]));
        assert!(apply(&row, buy(HOPE_BEFORE, FRAGMENT, 900)).is_err());
        let mut state = row.state().unwrap();
        state["completed_quests"] = json!([6170]);
        row.state_json = state.to_string();
        assert!(apply(&row, buy(10256, FRAGMENT, 900)).is_err());
        if !crate::campaign86::j_profile() {
            assert!(apply(&row, buy(HOPE_BEFORE, FRAGMENT, 900)).is_err());
            return;
        }
        let request = |town, area, shop, npc| {
            let room = crate::room_loading::RoomRuntime {
                town,
                area,
                ..Default::default()
            };
            let body = [FRAGMENT, 900, shop, npc]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .chain([0])
                .collect::<Vec<_>>();
            purchase(&body, &room)
        };
        assert!(request(39, 0, 10255, 200114).is_err());
        assert!(request(54, 1, HOPE_BEFORE, 100000175).is_err());
        assert!(request(54, 2, HOPE_BEFORE, 611).is_err());
        assert!(request(54, 0, HOPE_AFTER, 100000175).is_err());
        let after = || request(54, 1, HOPE_AFTER, 100000175).unwrap();
        assert!(apply(&row, after()).is_err());
        let (base, _, _) = apply(&row, request(54, 1, HOPE_BEFORE, 611).unwrap()).unwrap();
        assert_eq!(base.state().unwrap()["completed_quests"], json!([6170]));
        for (ids, allowed) in [
            (json!([6170, 6356]), false),
            (json!([6170, 5936, 6356]), false),
            (json!([6170, 5936, 6045, 6356]), true),
        ] {
            state["completed_quests"] = ids;
            row.state_json = state.to_string();
            assert!(apply(&row, buy(HOPE_BEFORE, FRAGMENT, 900)).is_err());
            assert_eq!(apply(&row, after()).is_ok(), allowed);
        }
        row.level = 90;
        state["completed_quests"] = json!([5936]);
        row.state_json = state.to_string();
        assert!(apply(&row, request(54, 0, HOPE_BEFORE, 611).unwrap()).is_ok());
        state["completed_quests"] = json!([5936, 6045, 6356]);
        row.state_json = state.to_string();
        assert!(apply(&row, after()).is_ok());
        assert_eq!(
            base.state().unwrap()["inventory"],
            json!([[121, FRAGMENT, 900]])
        );
        for b in BOXES {
            let (held, _, _) = apply(&base, buy(HOPE_BEFORE, b, 1)).unwrap();
            let cost = if b == 10307547 { 900 } else { 500 };
            let expected = if cost == 900 {
                json!([[65, b, 1]])
            } else {
                json!([[65, b, 1], [121, FRAGMENT, 400]])
            };
            assert_eq!(held.state().unwrap()["inventory"], expected);
            assert!(apply(&held, choose(b, 0, 0, &[1], &[])).is_err());
            for (id, tab, sub) in options(b) {
                let open = || choose(b, tab, sub, &[id], &[]);
                let (out, _, _) = apply(&held, open()).unwrap();
                assert_eq!(out.state().unwrap()["inventory"][0], json!([9, id, 1]));
                assert!(apply(&out, open()).is_err());
            }
        }
    }
    #[test]
    fn native_shop_and_gift_shapes() {
        let mut room = crate::room_loading::RoomRuntime {
            town: 39,
            area: 0,
            ..Default::default()
        };
        let mut b = [490986805_u32, 1, 10256, 200115]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain([0])
            .collect::<Vec<_>>();
        assert!(purchase(&b, &room).is_ok());
        room.area = 1;
        assert!(purchase(&b, &room).is_err());
        room.area = 0;
        for at in [4, 8, 12, 16] {
            b[at] ^= 1;
            assert!(purchase(&b, &room).is_err());
            b[at] ^= 1;
        }
        assert!(opening(&[65, 0, 1, 0, 0, 0], 490986805).is_ok());
        assert!(opening(&[65, 0, 1, 0, 0, 0, 0, 1], 490986805).is_err());
        assert!(opening(&[65, 0, 0, 0, 0, 0], 490986805).is_err());
    }
    #[test]
    #[ignore = "private O exchange catalog"]
    fn starter86_mixed_potion_gold_only_then_open() {
        if !crate::campaign86::o_profile() {
            return;
        }
        let c = catalog().unwrap();
        assert_eq!(c[&497000075].cost, [0, 0]);
        assert_eq!(c[&490007848].cost, [0, 0]);
        let mut row = user(json!([]));
        let order = || buy(10255, 497000075, 1);
        let mut state = row.state().unwrap();
        state["gold"] = json!(888887);
        row.state_json = state.to_string();
        assert!(run(&row, pool(), order(), 0).is_err());
        state["gold"] = json!(888888);
        row.state_json = state.to_string();
        let (held, unchanged, _) = run(&row, pool(), order(), 0).unwrap();
        assert_eq!(unchanged, pool());
        assert_eq!(held.state().unwrap()["gold"], 0);
        assert_eq!(
            held.state().unwrap()["inventory"],
            json!([[65, 497000075, 1]])
        );
        let (out, _, _) = run(&held, pool(), open(497000075), 0).unwrap();
        assert_eq!(
            out.state().unwrap()["inventory"],
            json!([[65, 490007848, 1]])
        );
        assert!(run(&out, pool(), open(497000075), 0).is_err());
    }

    #[test]
    #[ignore = "private I exchange catalog"]
    fn starter86_independent_raid_stores() {
        if !crate::campaign86::q_profile() {
            return;
        }
        let c = catalog().unwrap();
        let mut total = [0, 0];
        for (&id, r) in c.iter().filter(|(_, v)| v.raid != 0) {
            let luke = r.raid == 10258;
            let (town, area, npc, quest) = if luke {
                (32, 3, 460, 4872)
            } else {
                (19, 1, 328, 12829)
            };
            let room = crate::room_loading::RoomRuntime {
                town,
                area,
                ..Default::default()
            };
            let packet = |store, npc| {
                [id, 1, store, npc]
                    .into_iter()
                    .flat_map(u32::to_le_bytes)
                    .chain([0])
                    .collect::<Vec<_>>()
            };
            assert!(purchase(&packet(if luke { 258 } else { 257 }, npc), &room).is_err());
            assert!(purchase(&packet(r.raid, 0), &room).is_err());
            assert!(purchase(&packet(r.raid, if luke { 458 } else { 330 }), &room).is_err());
            let mut row = user(json!([]));
            if luke {
                row.level = 90;
            }
            let mut state = row.state().unwrap();
            state["gold"] = json!(r.price);
            state["inventory"] = json!(
                [r.cost, r.extra]
                    .into_iter()
                    .filter(|a| a[0] != 0)
                    .enumerate()
                    .map(|(i, [item, n])| json!([
                        if c[&item].expert {
                            233
                        } else if c[&item].material {
                            121 + i
                        } else {
                            65 + i
                        },
                        item,
                        n
                    ]))
                    .collect::<Vec<_>>()
            );
            row.state_json = state.to_string();
            assert!(run(&row, pool(), buy(r.raid, id, 1), 0).is_err());
            state["completed_quests"] = json!([quest]);
            if r.extra[0] != 0 {
                let mut missing = state.clone();
                missing["inventory"].as_array_mut().unwrap().pop();
                row.state_json = missing.to_string();
                assert!(run(&row, pool(), buy(r.raid, id, 1), 0).is_err());
            }
            row.state_json = state.to_string();
            assert!(run(&row, pool(), buy(20515 - r.raid, id, 1), 0).is_err());
            let outcome = run(
                &row,
                pool(),
                purchase(&packet(r.raid, npc), &room).unwrap(),
                0,
            );
            if !crate::campaign86::s_profile() && matches!(id, 10159809 | 10159814) {
                assert!(outcome.is_err());
                continue;
            }
            let (saved, _, _) = outcome.unwrap_or_else(|e| panic!("item {id} {e:?}"));
            let st = saved.state().unwrap();
            assert_eq!(st["gold"], 0);
            assert_eq!(st["inventory"].as_array().unwrap().len(), 1);
            assert_eq!(st["inventory"][0][1], id);
            if r.expert {
                assert_eq!(st["inventory"][0][0], 233);
            }
            total[usize::from(luke)] += 1;
        }
        assert_eq!(
            total,
            if crate::campaign86::s_profile() {
                [76, 32]
            } else {
                [76, 26]
            }
        );
    }

    #[test]
    #[ignore = "private I exchange catalog"]
    fn soul_and_element_offers_spend_real_stock_then_open_btc() {
        let c = catalog().unwrap();
        assert_eq!(c.values().filter(|r| r.shop == 10255).count(), 68);
        assert_eq!(c.values().filter(|r| r.shop == 10256).count(), 218);
        for (i, reward) in [1, 1, 5, 5, 10, 100, 1, 10].into_iter().enumerate() {
            let id = 490986805 + i as u32;
            let cost = c[&id].cost;
            let bag = if i < 6 {
                json!([])
            } else {
                json!([[121, cost[0], 1], [122, cost[0], cost[1] - 1]])
            };
            let (held, updated, _) = run(&user(bag), pool(), buy(10256, id, 1), 0).unwrap();
            assert_eq!(held.state().unwrap()["inventory"], json!([[65, id, 1]]));
            if i < 6 {
                assert_eq!(updated["Counts"][6 + i], 0);
                assert_eq!(updated["Revision"], 1);
            }
            assert!(run(&held, updated.clone(), buy(10256, id, 1), 0).is_err());
            let (paid, final_pool, _) = run(&held, updated.clone(), open(id), 0).unwrap();
            assert_eq!(updated, final_pool);
            assert_eq!(
                paid.state().unwrap()["inventory"],
                json!([[121, 490986800, reward]])
            );
            assert!(run(&paid, updated, open(id), 0).is_err());
        }
    }

    #[test]
    #[ignore = "private I exchange catalog"]
    fn starter86_r_cloud_nested_gifts() {
        if !crate::campaign86::r_profile() {
            return;
        }
        let c = catalog().unwrap();
        let cloud = c.values().filter(|v| v.shop == 10256).collect::<Vec<_>>();
        assert!(cloud.len() >= 200);
        assert!(cloud.iter().all(|r| !r.is_box || r.opens()));
        for job in 0..16 {
            let mut who = user(json!([[121, 490986800, 5]]));
            who.job = job;
            let result = run(&who, pool(), buy(10256, 10002842, 1), 0);
            if job >= 12 {
                assert!(result.is_err());
                continue;
            }
            let (bought, p, _) = result.unwrap();
            let (opened, p, Receipt::Gift(g)) = run(&bought, p, open(10002842), 0).unwrap() else {
                panic!()
            };
            assert_eq!(
                g.rewards.iter().map(|r| r.item).collect::<Vec<_>>(),
                [10002819, 10002843]
            );
            let (avatars, p, Receipt::Gift(g)) = run(
                &opened,
                p,
                Action::Open {
                    slot: 66,
                    item: 10002843,
                    count: 1,
                    selection: vec![],
                },
                0,
            )
            .unwrap_or_else(|e| panic!("avatar {job}: {e:?}")) else {
                panic!()
            };
            assert_eq!(g.new_avatar_slots.len(), 8);
            let (_, _, Receipt::Gift(g)) = run(&avatars, p, open(10002819), 0).unwrap() else {
                panic!()
            };
            assert_eq!(g.rewards.len(), 5);
        }
        for (level, child) in [
            (1, 10002811),
            (9, 10002811),
            (10, 10002812),
            (79, 10002818),
            (85, 10002819),
            (90, 10002819),
        ] {
            let mut who = user(json!([[65, 10002842, 1]]));
            who.level = level;
            let (_, _, Receipt::Gift(g)) = run(&who, pool(), open(10002842), 0).unwrap() else {
                panic!()
            };
            assert_eq!(g.rewards[0].item, child);
        }
        for source in [10002757, 10153499] {
            let (bought, p, _) = run(
                &user(json!([[121, 490986800, c[&source].cost[1]]])),
                pool(),
                buy(10256, source, 1),
                0,
            )
            .unwrap();
            run(&bought, p, open(source), 0).unwrap();
        }
        let ids: Vec<_> = c[&10153503].choices[0].2.iter().map(|v| v[0]).collect();
        let (equipped, _, _) = run(
            &user(json!([[65, 10153503, 1]])),
            pool(),
            choose(10153503, 0, 0, &ids, &[]),
            0,
        )
        .unwrap();
        let craft = crate::craft::NativeCraftView::read(&equipped.state().unwrap()).unwrap();
        assert_eq!(craft.states.len(), ids.len());
        assert!(
            craft
                .states
                .values()
                .all(|r| r.upgrade == 7 && r.forge == 3)
        );
    }
    #[test]
    #[ignore = "private I exchange catalog"]
    fn cloud_and_ufo_reject_wrong_assets_and_preserve_inventory() {
        let row = user(json!([[121, 490986800, 10]]));
        for (shop, item, amount) in [
            (10255, 490986813, 1),
            (10256, 10307030, 1),
            (10256, 490986813, 2),
            (10255, 490986801, 1001),
        ] {
            assert!(run(&row, pool(), buy(shop, item, amount), 0).is_err());
        }
        // No charge for boxes without a supported, complete reward definition.
        for (&id, product) in catalog().unwrap() {
            if product.shop != 0 && product.is_box && !product.opens() {
                assert!(run(&row, pool(), buy(product.shop, id, 1), 0).is_err());
            }
        }
        let mut locked = row.clone();
        let mut state = locked.state().unwrap();
        state["inventory_locks"] = json!({"121":true,"369":true});
        locked.state_json = state.to_string();
        assert!(run(&locked, pool(), buy(10256, 490986813, 1), 0).is_err());
        assert!(run(&locked, pool(), buy(10256, 490986805, 1), 0).is_err());
        let (held, updated, _) = run(&row, pool(), buy(10256, 490986813, 1), 0).unwrap();
        let (paid, _, _) = run(&held, updated, open(490986813), 0).unwrap();
        if crate::campaign86::s_profile() {
            assert_eq!(paid.state().unwrap()["inventory"], json!([]));
            assert_eq!(
                crate::growth_points::balance(&paid.state().unwrap()).unwrap(),
                1000
            );
        } else {
            assert_eq!(
                paid.state().unwrap()["inventory"],
                json!([[121, 2681762, 1000]])
            );
        }
        let full = user(json!(
            (65..=96).map(|s| json!([s, 1111, 1])).collect::<Vec<_>>()
        ));
        assert!(run(&full, pool(), buy(10256, 490986805, 1), 0).is_err());
        assert_eq!(
            row.state().unwrap()["inventory"],
            json!([[121, 490986800, 10]])
        );
    }
    #[test]
    #[ignore = "private I exchange catalog"]
    fn all_six_lotteries_award_every_weighted_row_including_shared_cubes() {
        let c = catalog().unwrap();
        for (item, total) in [
            (72683799, 67603),
            (72683708, 70606),
            (72683709, 70609),
            (72683710, 71015),
            (72683711, 71030),
            (72683712, 69360),
        ] {
            let (held, balances, _) =
                run(&user(json!([])), pool(), buy(10255, item, 1), 0).unwrap();
            assert_eq!(held.state().unwrap()["gold"], 1000000000 - c[&item].price);
            let mut cursor = 0;
            for &[id, weight, qty] in &c[&item].pools[0] {
                let (paid, new, Receipt::Gift(plan)) =
                    run(&held, balances.clone(), open(item), cursor).unwrap()
                else {
                    panic!()
                };
                assert_eq!(
                    (plan.rewards[0].item, plan.rewards[0].count),
                    (i64::from(id), i64::from(qty))
                );
                assert_eq!(crate::dark_remodel::opened(&plan).len(), 28);
                if id == 3037 {
                    assert_eq!(new["Counts"][4], qty);
                    assert_eq!(paid.state().unwrap()["inventory"], json!([]));
                } else {
                    let slot = if c[&id].material { 121 } else { 65 };
                    assert_eq!(paid.state().unwrap()["inventory"], json!([[slot, id, qty]]));
                }
                cursor += i64::from(weight);
            }
            assert_eq!(cursor, total);
        }
    }
    fn choose(item: u32, category: u8, color: u8, ids: &[u32], options: &[(u32, u8)]) -> Action {
        let mut b = vec![65, 0, 1, 0, 0, 0, category, color];
        for id in ids {
            b.extend(id.to_le_bytes());
        }
        b.push(options.len() as u8);
        for (id, n) in options {
            b.extend(id.to_le_bytes());
            b.push(*n);
        }
        b.push(0);
        opening(&b, item).unwrap()
    }
    #[test]
    #[ignore = "private I exchange catalog"]
    fn every_selection_group_opens_with_a_matching_job() {
        let c = catalog().unwrap();
        let mut count = (0, 0, 0);
        let native = crate::skill_switch_projection::SkillSwitchCatalog::pinned().unwrap();
        for (&item, r) in c.iter().filter(|(_, r)| !r.choices.is_empty()) {
            count.0 += 1;
            if r.shop != 0 {
                count.1 += 1;
            }
            for (group, color, products) in &r.choices {
                let take = if r.choose == 0 {
                    products.len()
                } else {
                    usize::from(r.choose)
                };
                for selected in products.chunks_exact(take) {
                    let ids = selected.iter().map(|v| v[0]).collect::<Vec<_>>();
                    let jobs = ids.iter().fold(r.jobs, |m, i| {
                        m & c[i].avatar.as_ref().map_or(u16::MAX, |v| v.1)
                    });
                    let mut who = user(json!([[65, item, 1]]));
                    who.job = jobs.trailing_zeros() as u8;
                    if r.level > u32::from(who.level) {
                        assert!(
                            run(&who, pool(), choose(item, *group, *color, &ids, &[]), 0).is_err()
                        );
                        who.level = u8::try_from(r.level).unwrap();
                    }
                    let (next, _, Receipt::Gift(gift)) =
                        run(&who, pool(), choose(item, *group, *color, &ids, &[]), 0)
                            .unwrap_or_else(|err| {
                                panic!("C160 {item}:{group}/{color} {ids:?} {err:?}")
                            })
                    else {
                        panic!()
                    };
                    assert_eq!(gift.rewards.len(), take);
                    for (reward, &[id, qty, _]) in gift.rewards.iter().zip(selected) {
                        assert_eq!((reward.item, reward.count), (i64::from(id), i64::from(qty)));
                    }
                    let state = next.state().unwrap();
                    for av in crate::avatar_inventory::read_bag(&state) {
                        let part = native.avatar_slot(av.item).unwrap();
                        assert!(native.avatar_allowed(&next, av.item, part, av.ability));
                    }
                    assert!(
                        !state["inventory"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|v| v[1] == item)
                    );
                    count.2 += 1;
                }
            }
        }
        if crate::campaign86::p_profile() {
            assert!(count.0 > 1300 && count.1 >= 107 && count.2 > 3811);
        } else {
            assert_eq!(count, (165, 107, 3811));
        }
    }
    #[test]
    #[ignore = "private I exchange catalog"]
    fn timed_skin_nested_box_pet_and_job_pool_are_stored() {
        let row = user(json!([[65, 490004318, 1]]));
        let skin = || choose(490004318, 0, 0, &[101580197], &[(101580197, 1)]);
        let (next, _, _) = run(&row, pool(), skin(), 0).unwrap();
        assert_eq!(
            next.state().unwrap()["avatar_inventory"],
            json!([[0, 101580197, 2, 1798300000, 1, 1]])
        );
        assert!(run(&next, pool(), skin(), 0).is_err());
        let mut wrong = row.clone();
        wrong.job = 1;
        assert!(run(&wrong, pool(), skin(), 0).is_err());
        let row = user(json!([[121, 490986800, 10]]));
        let (outer, p, _) = run(&row, pool(), buy(10256, 490009055, 1), 0).unwrap();
        let (inner, p, _) = run(&outer, p, choose(490009055, 0, 0, &[490009046], &[]), 0).unwrap();
        assert_eq!(
            inner.state().unwrap()["inventory"],
            json!([[65, 490009046, 1]])
        );
        let (next, _, _) = run(&inner, p, choose(490009046, 0, 0, &[101520683], &[]), 0).unwrap();
        assert_eq!(next.state().unwrap()["avatar_inventory"][0][1], 101520683);
        let (next, _, _) = run(&user(json!([[65, 2683249, 1]])), pool(), open(2683249), 0).unwrap();
        assert_eq!(
            next.state().unwrap()["avatar_inventory"],
            json!([[0, 101600019, 2, 1798300000, 1, 0]])
        );
        let row = user(json!([[65, 72683720, 2]]));
        let pet = || choose(72683720, 0, 0, &[400990076], &[]);
        let (next, _, _) = run(&row, pool(), pet(), 0).unwrap();
        let (next, _, _) = run(&next, pool(), pet(), 0).unwrap();
        let pets = crate::pet_inventory::read_pets(&next).unwrap();
        assert_eq!(
            (pets[0].slot, pets[1].slot, pets[1].serial, pets[1].item),
            (0, 1, 2, 400990076)
        );
    }
    #[test]
    #[ignore = "private I exchange catalog"]
    fn wrong_choice_and_full_avatar_bag_keep_the_source() {
        let id = 101580197;
        let mut row = user(json!([[65, 490004318, 1]]));
        for a in [
            open(490004318),
            choose(490004318, 0, 1, &[id], &[]),
            choose(490004318, 0, 0, &[id + 1], &[]),
            choose(490004318, 0, 0, &[id, id], &[]),
            choose(490004318, 0, 0, &[id], &[(id, 2)]),
            choose(490004318, 0, 0, &[id], &[(id, 1), (id, 0)]),
            choose(490004318, 0, 0, &[id], &[(333300000, 0)]),
        ] {
            assert!(run(&row, pool(), a, 0).is_err());
        }
        let mut state = row.state().unwrap();
        state["avatar_inventory"] = json!(
            (0..120)
                .map(|s| json!([s, id, 3, 1798300000, 1, 1]))
                .collect::<Vec<_>>()
        );
        row.state_json = state.to_string();
        assert!(run(&row, pool(), choose(490004318, 0, 0, &[id], &[]), 0).is_err());
        assert_eq!(row.state().unwrap(), state);
    }

    #[test]
    #[ignore = "private I exchange catalog"]
    fn verified_gift_expiries_and_native_new_avatar_packet() {
        use crate::avatar_inventory as inv;
        const NOW: i64 = 1798300000;
        for (id, job, days) in [
            (497000029, 0, 120),
            (10097844, 3, 15),
            (490004318, 0, 30),
            (10153497, 0, 7),
        ] {
            let mut row = user(json!([[65, id, 1]]));
            row.job = job;
            let (g, color, entries) = &catalog().unwrap()[&id].choices[0];
            let selected = entries.iter().map(|e| e[0]).collect::<Vec<_>>();
            let (next, _, Receipt::Gift(gift)) =
                run(&row, pool(), choose(id, *g, *color, &selected, &[]), 0).unwrap()
            else {
                panic!()
            };
            let seconds = days * 86400;
            let rows = choices::new_avatars(&next, &gift, NOW).unwrap();
            assert_eq!(rows.len(), selected.len());
            for b in rows {
                assert_eq!(b.len(), 168);
                assert_eq!(&b[9..13], &(seconds as u32).to_le_bytes());
                assert_eq!(&b[59..63], &((NOW + seconds) as u32).to_le_bytes());
            }
            let fresh = inv::read_bag(&next.state().unwrap());
            for a in fresh {
                assert_eq!(
                    inv::expiry(a.period, a.started, NOW + seconds - 1)
                        .unwrap()
                        .0,
                    1
                );
                assert_eq!(
                    inv::expiry(a.period, a.started, NOW + seconds).unwrap().0,
                    u32::MAX
                );
            }
        }
        assert!(!inv::valid_period(333300000, 120));
        assert!(!inv::valid_period(113590008, 15));
    }

    #[test]
    #[ignore = "private I exchange catalog"]
    fn priest_only_packages_and_jolin_bonus_keep_original_rules() {
        for (id, n) in [(490702262, 2), (497000034, 1)] {
            let mut who = user(json!([[65, id, 1]]));
            assert!(run(&who, pool(), open(id), 0).is_err());
            who.job = 14;
            let (next, _, _) = run(&who, pool(), open(id), 0).unwrap();
            let bag = crate::avatar_inventory::read_bag(&next.state().unwrap());
            assert_eq!(bag.len(), n);
            assert!(bag.iter().all(|v| v.period == 3));
        }
        let who = user(json!([[65, 490010014, 1]]));
        for roll in [29, 30, 9999] {
            let (next, _, _) = run(&who, pool(), open(490010014), roll).unwrap();
            let state = next.state().unwrap();
            assert_eq!(state["inventory"][0], json!([65, 490010019, 2]));
            if roll < 30 {
                assert_eq!(state["inventory"][1], json!([66, 490010020, 1]));
            } else {
                assert_eq!(state["inventory"].as_array().unwrap().len(), 1);
            }
        }
    }
}
