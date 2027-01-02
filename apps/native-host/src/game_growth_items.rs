//! Growth P. FreshRoot LegacyJars.OpenLegacyJarAsync / CashShopPurchased,
//! Serve100 LocalTeleportPackets and LocalTeleportRules. Resolve from the
//! physical character and commit once before any successful publication.
use super::*;
use crate::town_movement::resume::{Position, TownResumeCatalog};

enum Outcome {
    Warp(Position),
    Jar(u16, i32, u32, u32),
    Cash(u32, i64),
}

fn product(body: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(7..11)?.try_into().ok()?))
}

fn prepare(
    stock: &mut Stock<'_>,
    row: &CharacterRecord,
    opcode: u16,
    body: &[u8],
    millis: i64,
    random: &mut impl LootRandom,
) -> Result<Outcome, StoreError> {
    match opcode {
        64 => {
            let sku = product(body).ok_or(BAD)?;
            let &[item, price, job] = stock
                .rules
                .get(&0)
                .and_then(|r| r.offers.get(&sku))
                .ok_or(BAD)?;
            if body.len() != 19
                || !matches!(body[0], 0 | 2)
                || body[1..6] != [0, 1, 0, 0, 255]
                || !matches!(body[6], 0 | 255)
                || body[11..] != [0; 8]
                || price == 0
                || (job != 255 && job != u32::from(row.job))
            {
                return Err(BAD);
            }
            let reward = stock.rules.get(&item).ok_or(BAD)?;
            if !choices::sale_compatible(reward, row, stock.rules) {
                return Err(BAD);
            }
            let amount = stock.state["cera"]
                .as_i64()
                .filter(|v| *v >= i64::from(price))
                .ok_or(BAD)?;
            stock.credit(item, 1)?;
            stock.state["cera"] = json!(amount - i64::from(price));
            Ok(Outcome::Cash(sku, i64::from(price)))
        }
        27 => {
            if body.len() != 4 || body[..2] != [0, 0] {
                return Err(BAD);
            }
            let source = u16::from_le_bytes([body[2], body[3]]);
            let item = stock
                .bag
                .iter()
                .find(|r| r.0 == i32::from(source))
                .and_then(|r| u32::try_from(r.1).ok())
                .ok_or(BAD)?;
            let jar = stock.rules.get(&item).ok_or(BAD)?;
            let gold = stock.state["gold"].as_i64().ok_or(BAD)?;
            let free = jar.fee == 0
                && ((crate::campaign86::q_profile() && item == 10094738)
                    || (crate::campaign86::s_profile()
                        && matches!(item, 490703723 | 490700959 | 497000054)));
            if (jar.fee <= 0 && !free)
                || gold < jar.fee
                || jar.lottery.is_empty()
                || u32::from(row.level) < jar.level
            {
                return Err(BAD);
            }
            stock.debit(item, 1, Some(i32::from(source)))?;
            let total = jar.lottery.iter().map(|r| i64::from(r[1])).sum::<i64>();
            let mut pick = random.draw(DrawKind::NextMax, 0, total)?;
            if !(0..total).contains(&pick) {
                return Err(BAD);
            }
            let &[reward, _, count] = jar
                .lottery
                .iter()
                .find(|r| {
                    pick -= i64::from(r[1]);
                    pick < 0
                })
                .ok_or(BAD)?;
            let (slot, _) = stock.credit(reward, i64::from(count))?;
            stock.state["gold"] = json!(gold - jar.fee);
            Ok(Outcome::Jar(source, slot, reward, count))
        }
        237 => {
            if !matches!(body.len(), 16 | 17)
                || body.get(16).is_some_and(|m| *m != 1)
                || body[6] != 0
                || row.job >= 16
            {
                return Err(BAD);
            }
            let item = u32::from_le_bytes(body[2..6].try_into().unwrap());
            let slot = i32::from(u16::from_le_bytes([body[0], body[1]]));
            let pos = Position {
                town: u32::from_le_bytes(body[7..11].try_into().unwrap()),
                area: u32::from(body[11]),
                x: i32::from(u16::from_le_bytes([body[12], body[13]])),
                y: i32::from(u16::from_le_bytes([body[14], body[15]])),
                dir: 5,
            };
            let last = stock
                .state
                .get("teleport_potion_ms")
                .map_or(Some(0), Value::as_i64)
                .ok_or(BAD)?;
            let destinations = TownResumeCatalog::pinned()?;
            if item != 2600014
                || row.level < 60
                || last < 0
                || millis.saturating_sub(last) < 10000
                || pos.x >= 32767
                || pos.y >= 32767
                || !destinations.potion_allowed(row, pos)?
            {
                return Err(BAD);
            }
            stock.debit(item, 1, Some(slot))?;
            stock.state["teleport_potion_ms"] = json!(millis);
            if destinations.contains_public_region(pos.town, pos.area) {
                stock.state["last_public_town"] = json!(pos);
            }
            Ok(Outcome::Warp(pos))
        }
        _ => Err(BAD),
    }
}

fn execute(
    s: &Session,
    svc: &Services,
    opcode: u16,
    body: &[u8],
    millis: i64,
) -> Result<(PreparedSessionCommand, Value, Outcome), StoreError> {
    let now = millis / 1000;
    let selected = s.selected.as_ref().ok_or(BAD)?;
    let observed = s.owner_snapshot.as_ref().ok_or(BAD)?;
    let live = svc.store.account_snapshot(&selected.account_id)?;
    let physical = crate::quest_shared_cube::physical_selected(observed, &live, selected)?;
    if crate::selection_session::fixed_view_revision(&live, &physical.account_id)?
        != s.roster_authority
            .get(&physical.id)
            .and_then(|a| a.fixed_revision)
    {
        return Err(BAD);
    }
    let before = crate::inventory::runtime_row(&live, &physical, now)?.state()?;
    let state = physical.state()?;
    let bag = crate::period_inventory::effective_inventory(&state, now);
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Err(BAD);
    }
    let mut stock = Stock {
        rules: catalog()?,
        bag,
        state,
        pool: Value::Null,
        changed: false,
    };
    let outcome = prepare(
        &mut stock,
        &physical,
        opcode,
        body,
        millis,
        &mut TrustedLootRandom,
    )?;
    if stock.changed {
        return Err(BAD);
    }
    stock.bag.sort_by_key(|r| r.0);
    let candidate = crate::tutorial_flags::write_received_items(
        &physical,
        stock.state,
        &stock.bag,
        now,
        durability,
    )?
    .ok_or(BAD)?;
    let mut actual = crate::period_inventory::effective_inventory(&candidate.state()?, now);
    actual.sort_by_key(|r| r.0);
    if actual != stock.bag {
        return Err(BAD);
    }
    let next = crate::selection_switch::commit_projection(&live, &physical, &candidate, now)?;
    let saved = if let Outcome::Cash(_, cost) = outcome {
        svc.store.save_native_cera_debit_stage(&live, &next, cost)?
    } else {
        svc.store
            .save_native_world_no_cera_delta_stage(&live, &next, &live.globals, true)?
    };
    Ok((saved, before, outcome))
}

pub(in crate::game) fn reject_purchase(
    w: &mut SharedWriter,
    s: &Session,
    body: &[u8],
) -> io::Result<()> {
    let sku = product(body).unwrap_or_default();
    let mut ack = vec![0, 20, 0, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(sku.to_le_bytes());
    ack.extend([0; 12]);
    send(w, 1, 64, &ack)?;
    send(w, 0, 53, &close_shop_cera(s.selected.as_ref()))
}

pub(in crate::game) fn handle(
    w: &mut SharedWriter,
    s: &mut Session,
    svc: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    let sku = product(body).unwrap_or_default();
    if opcode == 64 && !(1500001..=1504286).contains(&sku) {
        return Ok(false);
    }
    let room = &s.room_runtime;
    let result = if current_town_owner(s, svc)?
        && room.phase == "Town"
        && room.backpack_init_sent
        && !room.player_dead
        && room.dungeon_id == 0
        && room.active_dungeon_route.is_none()
        && !s.anton_channel
        && s.anton86.is_none()
        && s.ordinary_run.is_none()
    {
        execute(s, svc, opcode, body, now as i64)
    } else {
        Err(BAD)
    };
    let (saved, before, outcome) = match result {
        Ok(v) => v,
        Err(StoreError::InvalidRecord | StoreError::RevisionConflict | StoreError::Unavailable) => {
            if opcode == 64 {
                reject_purchase(w, s, body)?;
            } else if opcode == 237 {
                send(w, 1, 237, &[0, 0, 0])?;
            } else {
                send(w, 1, 27, &[0, 20, 0])?;
            }
            return Ok(true);
        }
        Err(e) => return Err(db(e)),
    };
    title_bead_delivery::adopt_saved(s, &saved).map_err(db)?;
    match outcome {
        Outcome::Cash(product, _) => {
            let mut ack = vec![1, 0];
            ack.extend(u32::MAX.to_le_bytes());
            ack.extend(product.to_le_bytes());
            ack.extend([0; 14]);
            send(w, 1, 64, &ack)?;
        }
        Outcome::Jar(source, slot, item, n) => {
            let state = saved.character.state().map_err(db)?;
            let reward = crate::ordinary3_pickup::item_update(
                &state,
                slot,
                i64::from(item),
                i64::from(n),
                durability(i64::from(item)).ok_or_else(|| db(BAD))?,
            )
            .map_err(db)?;
            let mut ack = vec![1];
            ack.extend(source.to_le_bytes());
            ack.extend(&reward[3..]);
            ack.extend([0; 4]);
            send(w, 1, 27, &ack)?;
            let gold = state["gold"].as_i64().ok_or_else(|| db(BAD))?;
            send(
                w,
                0,
                14,
                &crate::ordinary3_pickup::item_update(&state, 0, 0, gold, 0).map_err(db)?,
            )?;
        }
        Outcome::Warp(pos) => {
            let r = &mut s.room_runtime;
            r.town = pos.town;
            r.area = pos.area;
            r.x = pos.x;
            r.y = pos.y;
            r.dir = pos.dir;
            r.seria_motion = None;
            r.pending_story_walk = None;
            r.in_login_room = false;
            send(w, 1, 237, &[1])?;
            for p in
                crate::town_exit::location_packets(&saved.character, &r.movement_view().location)
            {
                send(w, p.class, p.opcode, &p.body)?;
            }
        }
    }
    publish_inventory(w, &saved, before, (now / 1000) as i64)?;
    if opcode == 64 {
        send(w, 0, 53, &close_shop_cera(s.selected.as_ref()))?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Pick(i64);
    impl LootRandom for Pick {
        fn draw(&mut self, _: DrawKind, lo: i64, hi: i64) -> Result<i64, StoreError> {
            assert!((lo..hi).contains(&self.0));
            Ok(self.0)
        }
    }
    fn who() -> CharacterRecord {
        CharacterRecord{id:1,level:86,name:"test".into(),account_id:"test".into(),slot:0,job:0,favorite_slot:0,other:Default::default(),state_json:json!({"gold":15000000,"cera":50000,"inventory":[],"equipment":[],"completed_quests":[3427,3697]}).to_string()}
    }
    fn stock(row: &CharacterRecord, bag: Bag) -> Stock<'static> {
        Stock {
            rules: catalog().unwrap(),
            state: row.state().unwrap(),
            bag,
            pool: Value::Null,
            changed: false,
        }
    }
    #[test]
    #[ignore = "private S index"]
    fn starter86_s_legacy_jars() {
        if !crate::campaign86::s_profile() {
            return;
        }
        let c = catalog().unwrap();
        let row = who();
        for (item, n) in [(490703723, 8), (490700959, 24), (497000054, 849)] {
            let jar = &c[&item];
            assert_eq!(jar.lottery.len(), n);
            let mut offset = 0;
            for &[reward, weight, count] in &jar.lottery {
                let mut s = stock(&row, vec![(81, i64::from(item), 1)]);
                let result =
                    prepare(&mut s, &row, 27, &[0, 0, 81, 0], 100000, &mut Pick(offset)).unwrap();
                assert!(matches!(result,Outcome::Jar(81,_,id,num) if id==reward && num==count));
                assert_eq!(s.state["gold"], 15000000);
                assert!(durability(i64::from(reward)).is_some(), "{item} {reward}");
                offset += i64::from(weight);
            }
        }
    }
    #[test]
    #[ignore = "private P index"]
    fn starter86_teleport_elvengard_streets_keep_last_resume_point() {
        let row = who();
        for (area, x, y) in [(2u8, 379u16, 274u16), (2, 771, 260), (0, 1020, 224)] {
            let mut s = stock(&row, vec![(69, 2600014, 200000)]);
            let prior = json!({"Town":39,"Area":0,"X":1658,"Y":287,"Dir":5});
            s.state["last_public_town"] = prior.clone();
            let packet = |area, x: u16, y: u16| {
                let mut b = [69, 0, 78, 172, 39, 0, 0, 38, 0, 0, 0, area, 0, 0, 0, 0, 1];
                b[12..14].copy_from_slice(&x.to_le_bytes());
                b[14..16].copy_from_slice(&y.to_le_bytes());
                b
            };
            for invalid in [
                packet(1, 450, 234),
                packet(3, 150, 260),
                packet(2, 1, 240),
                packet(255, 300, 230),
            ] {
                assert!(prepare(&mut s, &row, 237, &invalid, 100000, &mut Pick(0)).is_err());
                assert_eq!(s.bag[0].2, 200000);
                assert!(s.state["teleport_potion_ms"].is_null());
            }
            let req = packet(area, x, y);
            let Ok(Outcome::Warp(dest)) = prepare(&mut s, &row, 237, &req, 100000, &mut Pick(0))
            else {
                panic!("valid C237 rejected")
            };
            assert_eq!(
                dest,
                Position {
                    town: 38,
                    area: area.into(),
                    x: x.into(),
                    y: y.into(),
                    dir: 5
                }
            );
            assert!(
                !TownResumeCatalog::pinned()
                    .unwrap()
                    .allowed(&row, dest)
                    .unwrap()
            );
            assert!(prepare(&mut s, &row, 237, &req, 109999, &mut Pick(0)).is_err());
            assert_eq!(s.bag[0].2, 199999);
            assert_eq!(s.state["last_public_town"], prior);
        }
    }
    #[test]
    #[ignore = "private P index"]
    fn starter86_growth_routes() {
        if !crate::campaign86::p_profile() {
            return;
        }
        let row = who();
        for b in [
            [76, 0, 78, 172, 39, 0, 0, 54, 0, 0, 0, 1, 88, 2, 11, 2, 1],
            [76, 0, 78, 172, 39, 0, 0, 14, 0, 0, 0, 2, 230, 1, 12, 1, 1],
        ] {
            let mut s = stock(&row, vec![(76, 2600014, 200000)]);
            assert!(matches!(
                prepare(&mut s, &row, 237, &b, 100000, &mut Pick(0)),
                Ok(Outcome::Warp(_))
            ));
            assert_eq!(s.bag[0].2, 199999);
            assert!(prepare(&mut s, &row, 237, &b, 100001, &mut Pick(0)).is_err());
            let mut forged = b;
            forged[12..16].fill(255);
            assert!(prepare(&mut s, &row, 237, &forged, 120000, &mut Pick(0)).is_err());
            assert_eq!(s.bag[0].2, 199999);
        }
        let mut cursor = 0;
        let rules = catalog().unwrap();
        for &[id, w, qty] in &rules[&497000087].lottery {
            let mut s = stock(&row, vec![(81, 497000087, 1)]);
            assert!(
                matches!(prepare(&mut s,&row,27,&[0,0,81,0],100000,&mut Pick(cursor)),Ok(Outcome::Jar(81,_,item,n)) if item==id&&n==qty)
            );
            assert_eq!(s.state["gold"], 0);
            assert_eq!(s.bag.len(), 1);
            assert_eq!(
                s.bag[0],
                (
                    if id == 3330 { 121 } else { 9 },
                    i64::from(id),
                    i64::from(qty)
                )
            );
            cursor += i64::from(w);
        }
        let mut s = stock(&row, vec![(81, 497000087, 1)]);
        s.state["gold"] = json!(14999999);
        assert!(prepare(&mut s, &row, 27, &[0, 0, 81, 0], 100000, &mut Pick(0)).is_err());
        assert_eq!(s.bag, [(81, 497000087, 1)]);

        for (sku, item, price, style) in [
            (1504200u32, 495003064, 28888, 0),
            (1504286, 495003152, 39900, 255),
        ] {
            let mut b = vec![0, 0, 1, 0, 0, 255, style];
            b.extend(sku.to_le_bytes());
            b.extend([0; 8]);
            let mut s = stock(&row, vec![]);
            assert!(
                matches!(prepare(&mut s,&row,64,&b,100000,&mut Pick(0)),Ok(Outcome::Cash(_,v)) if v==price)
            );
            assert_eq!(s.bag, [(65, item, 1)]);
            assert_eq!(s.state["cera"], 50000 - price);
            assert!(prepare(&mut s, &row, 64, &b, 100000, &mut Pick(0)).is_err());
            assert_eq!(s.bag, [(65, item, 1)]);
        }
    }
    #[test]
    #[ignore = "private P index"]
    fn starter86_all_wardrobe_offers_match_their_actual_grants() {
        if !crate::campaign86::p_profile() {
            return;
        }
        let c = catalog().unwrap();
        let mut row = who();
        let mut blocked = Vec::new();
        for (&sku, &[item, price, job]) in &c[&0].offers {
            let rule = &c[&item];
            let mut permitted = false;
            for j in 0..16 {
                if job != 255 && job != j {
                    continue;
                }
                row.job = j as u8;
                if choices::sale_compatible(rule, &row, c) {
                    permitted = true;
                    break;
                }
            }
            if !permitted {
                blocked.push(sku);
                let mut s = stock(&row, vec![]);
                let mut b = vec![0, 0, 1, 0, 0, 255, 0];
                b.extend(sku.to_le_bytes());
                b.extend([0; 8]);
                s.state["cera"] = json!(price);
                assert!(prepare(&mut s, &row, 64, &b, 100000, &mut Pick(0)).is_err());
                assert!(s.bag.is_empty());
                assert_eq!(s.state["cera"], price);
            }
        }
        if crate::campaign86::s_profile() {
            assert_eq!(c[&0].offers.len(), 4286);
            assert!(blocked.is_empty(), "{blocked:?}");
        } else {
            assert_eq!(blocked, vec![1501320, 1501321, 1501322, 1501323, 1502204]);
        }
    }
    #[test]
    #[ignore = "private P index"]
    fn starter86_fixed_costume_boxes_and_real_coat_selections() {
        if !crate::campaign86::p_profile() {
            return;
        }
        let c = catalog().unwrap();
        for (&item, r) in c.iter().filter(|(_, r)| r.package && r.opens()) {
            let mut row = who();
            let jobs = r.pools.iter().flatten().fold(r.jobs, |m, p| {
                m & c[&p[0]].avatar.as_ref().map_or(u16::MAX, |a| a.1)
            });
            assert_ne!(jobs, 0, "inconsistent job mask {item}");
            row.job = jobs.trailing_zeros() as u8;
            let mut s = stock(&row, vec![(65, i64::from(item), 1)]);
            choices::open_box(&mut s, &row, (item, 65, 1, &[]), 1798300000, &mut Pick(0))
                .unwrap_or_else(|e| panic!("package {item} {e:?}"));
        }
        for item in [5050520, 76000002, 76000004] {
            let row = who();
            let ids = &c[&item].choices[0].2;
            let mut b = vec![65, 0, 1, 0, 0, 0, 0, 0];
            for id in ids {
                b.extend(id[0].to_le_bytes());
            }
            b.push(ids.len() as u8);
            for id in ids {
                let part = c[&id[0]].avatar.as_ref().unwrap().0;
                b.extend(id[0].to_le_bytes());
                b.push(match part {
                    0 | 1 => 4,
                    2 | 6 => 2,
                    3 => 15,
                    7 if item == 5050520 => 6,
                    7 => 4,
                    _ => 0,
                });
            }
            b.push(0);
            let mut s = stock(&row, vec![(65, i64::from(item), 1)]);
            let g = choices::open_box(&mut s, &row, (item, 65, 1, &b), 1798300000, &mut Pick(0))
                .unwrap();
            assert_eq!(g.new_avatar_slots.len(), 8);
            assert!(g.rewards.iter().any(|v| v.ability == 15));
        }
    }
}
