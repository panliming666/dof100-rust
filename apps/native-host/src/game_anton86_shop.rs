//! Growth Q itemshop/growth_anton.shp, tab 攻坚兑换. The raid shop
//! is offered by Wuun in the fleet lobby. Purchase and entry are separate commits.
use super::*;
use crate::{
    period_inventory, terranium_purchase as buy, terranium_sale::material_slot, tutorial_flags,
};
use dof100_domain::anton86::TICKET;
use serde_json::json;

fn lobby_shop() -> u32 {
    if crate::campaign86::q_profile() {
        10257
    } else {
        257
    }
}
const K_RAID_SHOP: u32 = 274;
// etc/additionalraidreward.etc category 3 also sends this explicit NPC.
const RAID_WINDOW_NPC: u32 = 619;
fn merchant() -> u32 {
    if crate::campaign86::q_profile() {
        328
    } else {
        330
    }
}
const STONE: u32 = 3341;
const PRICE: i64 = 1000;
const STONES_PER_TICKET: i64 = 50;

pub(super) fn routed(body: &[u8]) -> bool {
    (body.get(8..12) == Some(lobby_shop().to_le_bytes().as_slice())
        || crate::campaign86::k_profile()
            && !crate::campaign86::p_profile()
            && body.get(8..12) == Some(K_RAID_SHOP.to_le_bytes().as_slice()))
        && matches!(
            u32::from_le_bytes(body[..4].try_into().unwrap()),
            STONE | TICKET
        )
}

fn parse(body: &[u8]) -> Option<(u32, i64)> {
    if body.len() != 17 || !routed(body) || body[16] != 0 {
        return None;
    }
    // The raid window sends zero or its configured NPC. Keep the lobby,
    // level, quest, team and payment checks shared with the NPC path.
    let window = body[8..12] == K_RAID_SHOP.to_le_bytes();
    let npc = u32::from_le_bytes(body[12..16].try_into().ok()?);
    if npc != merchant() && !(window && matches!(npc, 0 | RAID_WINDOW_NPC)) {
        return None;
    }
    let item = u32::from_le_bytes(body[..4].try_into().ok()?);
    let count = u32::from_le_bytes(body[4..8].try_into().ok()?);
    if count == 0 || count > u32::from(u16::MAX) || (item == TICKET && count != 1) {
        return None;
    }
    Some((item, i64::from(count)))
}

fn order(
    row: &CharacterRecord,
    item: u32,
    count: i64,
    now: i64,
) -> Result<(CharacterRecord, i32, i64), StoreError> {
    let invalid = StoreError::InvalidRecord;
    if row.level != 86 || !inspect(row, now as u64)?.quest {
        return Err(invalid);
    }
    let mut state = row.state()?;
    crate::inventory::validate_fixed_slot_metadata(&state)?;
    let mut bag = period_inventory::effective_inventory(&state, now);
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Err(invalid);
    }
    if item == STONE {
        let gold = i64::from(crate::ordinary3_pickup::wallet(&state, "gold"));
        let debit = PRICE * count;
        if gold < debit {
            return Err(invalid);
        }
        state["gold"] = json!(gold - debit);
    } else {
        let mut left = STONES_PER_TICKET;
        for (slot, id, n) in &mut bag {
            if *id == i64::from(STONE)
                && material_slot(&state, *slot)
                && !tutorial_flags::locked(&state, *slot)
            {
                let debit = left.min(*n);
                *n -= debit;
                left -= debit;
            }
        }
        if left > 0 {
            return Err(invalid);
        }
        bag.retain(|r| r.2 > 0);
    }
    let open = |slot| material_slot(&state, slot) && !tutorial_flags::locked(&state, slot);
    let (slot, total) = if let Some(r) = bag.iter_mut().find(|r| {
        item == STONE && r.1 == i64::from(item) && open(r.0) && r.2 <= i64::from(i32::MAX) - count
    }) {
        r.2 += count;
        (r.0, r.2)
    } else {
        let slot = (121..=176)
            .find(|&slot| open(slot) && !bag.iter().any(|r| r.0 == slot))
            .ok_or(invalid)?;
        bag.push((slot, i64::from(item), count));
        (slot, count)
    };
    bag.sort_by_key(|r| r.0);
    let next = tutorial_flags::write_received_items(row, state, &bag, now, |id| {
        (id == i64::from(item)).then_some(0)
    })?
    .ok_or(invalid)?;
    let mut check = period_inventory::effective_inventory(&next.state()?, now);
    check.sort_by_key(|r| r.0);
    if check != bag {
        return Err(invalid);
    }
    Ok((next, slot, total))
}

fn shop_available(t: &Trial, lobby: (u32, u32)) -> bool {
    !t.raid.is_luke()
        && !t.paid
        && t.map.is_none()
        && t.raid.state() == AntonState::Recruiting
        && matches!(
            (lobby, t.team.is_some()),
            ((19, 1), false) | ((19, 2), true)
        )
}

pub(super) fn purchase(
    w: &mut SharedWriter,
    s: &mut Session,
    svc: &Services,
    body: &[u8],
    now: i64,
) -> io::Result<bool> {
    let plan = || -> Result<buy::Outcome, StoreError> {
        let t = s.anton86.as_ref().ok_or(StoreError::InvalidRecord)?;
        let lobby = (s.room_runtime.town, s.room_runtime.area);
        if !shop_available(t, lobby) {
            return Err(StoreError::InvalidRecord);
        }
        let (item, count) = parse(body).ok_or(StoreError::InvalidRecord)?;
        let physical = physical(s)?;
        let mut receipt = None;
        let saved = svc
            .store
            .prepare_session_command(&physical, |snapshot, row| {
                let (next, slot, total) = order(row, item, count, now)?;
                receipt = Some((slot, total));
                Ok((snapshot.globals.clone(), next, vec![]))
            })?;
        let (slot, total) = receipt.ok_or(StoreError::InvalidRecord)?;
        Ok(buy::shop_receipt(
            saved,
            physical,
            slot,
            i64::from(item),
            total,
        ))
    };
    let result = match plan() {
        Ok(outcome) => outcome,
        Err(StoreError::CommitOutcomeUnknown) => return Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => buy::shop_feedback_denial(
            "安徒恩攻坚商店 · 请核对任务、金币、魔刹石和材料栏空位。每次可兑换一张入场券。",
        )
        .map_err(db)?,
    };
    if let Some(saved) = &result.saved {
        s.selected = Some(saved.character.clone());
        s.owner_snapshot = Some(saved.snapshot.clone());
        s.adopt_roster_snapshot(&saved.snapshot);
    }
    crate::level_gold_shop::publish(result, now, |p| {
        send_packet(w, p).map_err(|_| StoreError::Unavailable)
    })
    .map_err(db)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::CharacterRecord;

    fn fighter(bag: Value) -> CharacterRecord {
        CharacterRecord {
            id: 7,
            account_id: "fixture".into(),
            slot: 0,
            name: "测试".into(),
            level: 86,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({
               "inventory":bag,"completed_quests":[12829],"gold":100000,"grow_type":1
            })
            .to_string(),
        }
    }

    #[test]
    fn starter86_shop_remains_available_during_recruitment_only() {
        let mut t = Trial::lobby(1, false);
        assert!(shop_available(&t, (19, 1)));
        assert!(!shop_available(&t, (19, 2)));
        assert!(!shop_available(&Trial::lobby(1, true), (19, 1)));
        let member = wire::Member::new(1, "测试", 0, 1).unwrap();
        t.team = Some(wire::Raid::new(GROUP, LINE, b"team".to_vec(), 7, member).unwrap());
        assert!(shop_available(&t, (19, 2)));
        assert!(!shop_available(&t, (19, 1)));
        assert!(!shop_available(&t, (32, 4)));
        t.paid = true;
        assert!(!shop_available(&t, (19, 2)));
    }
    #[test]
    fn starter86_raid_shop_alias_keeps_npc_and_price_scope() {
        let mut req = [STONE, 1, K_RAID_SHOP, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain([0])
            .collect::<Vec<_>>();
        assert_eq!(
            parse(&req),
            (crate::campaign86::k_profile() && !crate::campaign86::p_profile())
                .then_some((STONE, 1))
        );
        req[12..16].copy_from_slice(&RAID_WINDOW_NPC.to_le_bytes());
        assert_eq!(
            parse(&req),
            (crate::campaign86::k_profile() && !crate::campaign86::p_profile())
                .then_some((STONE, 1))
        );
        req[12..16].copy_from_slice(&5u32.to_le_bytes());
        assert_eq!(parse(&req), None);
        req[12] = 0;
        req[8..12].copy_from_slice(&lobby_shop().to_le_bytes());
        assert_eq!(parse(&req), None);
        req[12..16].copy_from_slice(&RAID_WINDOW_NPC.to_le_bytes());
        assert_eq!(parse(&req), None);
    }
    #[test]
    fn offer_and_ticket_require_the_expected_shop_and_unlocked_materials() {
        let mut b = [TICKET, 1, lobby_shop(), merchant()]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain([0])
            .collect::<Vec<_>>();
        assert_eq!(parse(&b), Some((TICKET, 1)));
        let mut wrong = b.clone();
        wrong[12..16].copy_from_slice(
            &(if crate::campaign86::q_profile() {
                330u32
            } else {
                328
            })
            .to_le_bytes(),
        );
        assert_eq!(parse(&wrong), None);
        for at in [0, 4, 8, 12, 16] {
            b[at] ^= 1;
            assert_eq!(parse(&b), None);
            b[at] ^= 1;
        }
        let mut r = fighter(json!([[121, STONE, 20], [122, STONE, 30]]));
        let (issued, _, n) = order(&r, TICKET, 1, 1).unwrap();
        assert_eq!(n, 1);
        assert_eq!(
            issued.state().unwrap()["inventory"],
            json!([[121, TICKET, 1]])
        );
        let thursday = 7 * 86400 - 7200;
        assert_eq!(inspect(&issued, thursday - 1).unwrap().tickets, 1);
        assert_eq!(inspect(&issued, thursday).unwrap().tickets, 0);
        let mut state = r.state().unwrap();
        state["inventory_locks"] = json!({"121":true});
        r.state_json = state.to_string();
        assert!(order(&r, TICKET, 1, 1).is_err());
        assert!(order(&r, STONE, 101, 1).is_err());
        let bag = (121..=152)
            .map(|slot| json!([slot, STONE, 51]))
            .collect::<Vec<_>>();
        assert!(order(&fighter(json!(bag)), TICKET, 1, 1).is_err());
        let mut r = fighter(json!([]));
        r.level = 90;
        assert!(order(&r, STONE, 50, 1).is_err());
    }
}
