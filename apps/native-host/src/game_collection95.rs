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

const BAD: StoreError = StoreError::InvalidRecord;
const HASH: &str = "35d42f68fd4489a2e03e914586db8f774cc1a9371114885af45418b924ffa62c";
type Catalog = BTreeMap<u32, Rule>;
type Bag = Vec<(i32, i64, i64)>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    shop: u32,
    price: i64,
    cost: [u32; 2],
    level: u32,
    material: bool,
    #[serde(rename = "box")]
    is_box: bool,
    limit: i64,
    pools: Vec<Vec<[u32; 3]>>,
}
pub(crate) fn validate() -> Result<(), StoreError> {
    catalog().map(|_| ())
}

fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Option<Catalog>> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = std::env::var_os("DNF100_STORY86_DIR")?;
        crate::stage_resources::read(std::path::Path::new(&root), "collection95.json", HASH).ok()
    })
    .as_ref()
    .ok_or(BAD)
}

#[derive(Copy, Clone)]
enum Action {
    Buy { shop: u32, item: u32, count: u32 },
    Open { item: u32, slot: u16, count: u32 },
}
fn purchase(body: &[u8], room: &crate::room_loading::RoomRuntime) -> Result<Action, StoreError> {
    if body.len() != 17 || body[16] != 0 || (room.town, room.area) != (39, 0) {
        return Err(BAD);
    }
    let read = |i: usize| u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
    let (item, count, shop, npc) = (read(0), read(4), read(8), read(12));
    if !matches!((shop, npc), (10255, 200114) | (10256, 200115)) || !(1..=65535).contains(&count) {
        return Err(BAD);
    }
    Ok(Action::Buy { shop, item, count })
}
fn opening(body: &[u8], item: u32) -> Result<Action, StoreError> {
    if !(body.len() == 6 || body.len() == 8 && body[6..] == [0, 0]) {
        return Err(BAD);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let count = u32::from_le_bytes(body[2..6].try_into().unwrap());
    if !(1..=100).contains(&count) {
        return Err(BAD);
    }
    Ok(Action::Open { item, slot, count })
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
        let slot = (65..=176)
            .find(|&s| usable(s) && !self.bag.iter().any(|v| v.0 == s))
            .ok_or(BAD)?;
        self.bag.push((slot, i64::from(item), count));
        Ok((slot, count))
    }
}
fn position(state: &Value, rule: &Rule, slot: i32) -> bool {
    if rule.material {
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
            if shop == 0
                || shop != rule.shop
                || (rule.is_box && rule.pools.is_empty())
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
            let (slot, total) = s.credit(item, i64::from(count))?;
            Receipt::Shop(slot, i64::from(item), total)
        }
        Action::Open { item, slot, count } => {
            let rule = rules.get(&item).ok_or(BAD)?;
            if rule.pools.is_empty()
                || u32::from(physical.level) < rule.level
                || !(1..=100).contains(&count)
            {
                return Err(BAD);
            }
            s.debit(item, i64::from(count), Some(i32::from(slot)))?;
            let mut rewards = Vec::new();
            for _ in 0..count {
                for group in &rule.pools {
                    let sum = group.iter().map(|r| i64::from(r[1])).sum::<i64>();
                    let mut ticket = random.draw(DrawKind::NextMax, 0, sum)?;
                    if !(0..sum).contains(&ticket) {
                        return Err(BAD);
                    }
                    let &[id, _, qty] = group
                        .iter()
                        .find(|row| {
                            ticket -= i64::from(row[1]);
                            ticket < 0
                        })
                        .ok_or(BAD)?;
                    s.credit(id, i64::from(qty))?;
                    rewards.push(Reward {
                        item: i64::from(id),
                        count: i64::from(qty),
                        kind: "etc".into(),
                        model: 3,
                        ability: 0,
                        upgrade: 0,
                        forge: 0,
                    });
                }
            }
            Receipt::Gift(GiftPlan {
                slot,
                source: i64::from(item),
                open_count: count,
                inventory: s.bag.clone(),
                rewards,
                new_avatar_slots: vec![],
            })
        }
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
    let next = crate::tutorial_flags::write_received_items(physical, s.state, &s.bag, now, |id| {
        u32::try_from(id)
            .ok()
            .filter(|i| rules.contains_key(i))
            .map(|_| 0)
    })?
    .ok_or(BAD)?;
    let mut actual = crate::period_inventory::effective_inventory(&next.state()?, now);
    actual.sort_by_key(|r| r.0);
    if actual != s.bag {
        return Err(BAD);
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
    let (candidate, updated, receipt) = plan(
        catalog()?,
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
    send(w, 1, 160, &crate::dark_remodel::opened(&gift))?;
    let after = crate::inventory::runtime_row(&saved.snapshot, &saved.character, now)
        .map_err(db)?
        .state()
        .map_err(db)?;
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
            let body =
                crate::ordinary3_pickup::item_update(&after, slot, item, count, 0).map_err(db)?;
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
    if !matches!(opcode, 21 | 160) || !crate::campaign86::single_awakening() {
        return Ok(false);
    }
    let now = millis.div_euclid(1000);
    let action = if opcode == 21 {
        if body.len() < 12
            || !matches!(
                u32::from_le_bytes(body[8..12].try_into().unwrap()),
                10255 | 10256
            )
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
        if !catalog().is_ok_and(|c| c.get(&item).is_some_and(|r| !r.pools.is_empty())) {
            return Ok(false);
        }
        opening(body, item)
    };
    let result = if current_town_owner(s, svc)?
        && s.room_runtime.phase == "Town"
        && !s.anton_channel
        && s.anton86.is_none()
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
            if product.shop != 0 && product.is_box && product.pools.is_empty() {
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
        assert_eq!(
            paid.state().unwrap()["inventory"],
            json!([[121, 2681762, 1000]])
        );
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
}
