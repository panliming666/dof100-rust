//! Seria shop 15 ordinary gold and shared cube offers. Danjin is independent.
use crate::{
    level_gold_shop,
    store::{NativeAccountSnapshot, NativeMysqlStore, StoreError},
    terranium_purchase::{self, Outcome},
    terranium_sale::{self, Context},
    town_entry::EntryPacket,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope, VerifiedSeriaCubeExchange, plan_seria_cube_exchange,
    },
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::num::NonZeroU64;
const NPC: u32 = 2;
const SHOP: u32 = 15;
const TITLE: i64 = 400330062;
const ROOM_FEEDBACK: &str = "赛丽亚 · 请在普通城镇的赛丽亚房间购买，未扣材料或金币。";
const BUY_FEEDBACK: &str = "赛丽亚 · 请检查购买数量、未锁定材料、金币和背包空间，未扣材料或金币。";
fn price(item: i64) -> Option<i64> {
    match item {
        1106 | 1112 => Some(100),
        1107 | 1113 => Some(200),
        1108 | 1114 => Some(400),
        2680313 | 2680314 | 2680328 | 2680329 => Some(100),
        TITLE => Some(1),
        _ => None,
    }
}
fn gift(item: i64) -> bool {
    matches!(item, 2680313 | 2680314 | 2680328 | 2680329)
}
fn capacity(item: i64) -> i64 {
    if gift(item) {
        1000
    } else {
        i64::from(i32::MAX)
    }
}
pub(crate) fn request(body: &[u8]) -> bool {
    if body.len() != 17 || body[16] != 0 {
        return false;
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    (price(item).is_some() || cube(body))
        && matches!((shop, npc), (SHOP, NPC) | (SHOP, 0) | (0, NPC))
}
pub(crate) fn cube(body: &[u8]) -> bool {
    body.len() == 17 && (3033..=3036).contains(&u32::from_le_bytes(body[..4].try_into().unwrap()))
}

pub(crate) fn exchange(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    body: &[u8],
    fixed: Option<i64>,
    observed: Option<&NativeAccountSnapshot>,
    peer: u32,
) -> Result<Outcome, StoreError> {
    let Some(selected) = context.selected.filter(|_| context.owner) else {
        return Ok(terranium_purchase::plain_shop_denial());
    };
    if !cube(body)
        || body[16] != 0
        || body[8..12] != SHOP.to_le_bytes()
        || body[12..16] != NPC.to_le_bytes()
        || context.runtime.phase != "Town"
    {
        return Ok(terranium_purchase::plain_shop_denial());
    }
    if context.runtime.town != 38 || context.runtime.area != 1 {
        return terranium_purchase::shop_feedback_denial(ROOM_FEEDBACK);
    }
    let invalid = || StoreError::InvalidRecord;
    let attempt = || {
        let observed = observed.ok_or_else(invalid)?;
        let live = store.account_snapshot(&selected.account_id)?;
        let revision = fixed.ok_or_else(invalid)?;
        if selected.level == 0
            || crate::selection_session::fixed_view_revision(&live, &selected.account_id)? != fixed
        {
            return Err(invalid());
        }
        let physical = crate::quest_shared_cube::physical_selected(observed, &live, selected)?;
        let old = crate::inventory::runtime_row(&live, &physical, context.now)?.state()?;
        let target =
            SharedMaterialKind::from_item(u32::from_le_bytes(body[..4].try_into().unwrap()))
                .ok_or_else(invalid)?;
        let quantity = u32::from_le_bytes(body[4..8].try_into().unwrap());
        let (globals, total) = exchange_plan(&live, &physical, revision, peer, target, quantity)?;
        let saved = store.save_native_world_stage(&live, &physical, &globals, true)?;
        Ok(terranium_purchase::material_receipt(
            saved,
            old,
            i32::from(target.slot()),
            i64::from(target.item()),
            i64::from(total),
        ))
    };
    match attempt() {
        Err(StoreError::InvalidRecord | StoreError::Unavailable | StoreError::RevisionConflict) => {
            terranium_purchase::shop_feedback_denial(BUY_FEEDBACK)
        }
        result => result,
    }
}

#[cfg(test)]
pub(crate) fn quest_exchange(
    s: &mut NativeAccountSnapshot,
    row: &crate::store::CharacterRecord,
    item: u32,
    qty: u32,
) {
    let rev = s.globals["AccountFixedMaterials"][&row.account_id]["Revision"]
        .as_i64()
        .unwrap();
    s.globals = exchange_plan(
        s,
        row,
        rev,
        1,
        SharedMaterialKind::from_item(item).unwrap(),
        qty,
    )
    .unwrap()
    .0;
}

fn exchange_plan(
    live: &NativeAccountSnapshot,
    physical: &crate::store::CharacterRecord,
    revision: i64,
    peer: u32,
    target: SharedMaterialKind,
    quantity: u32,
) -> Result<(Value, u32), StoreError> {
    let invalid = || StoreError::InvalidRecord;
    let owner = &physical.account_id;
    if live.account.id != *owner
        || !live.characters.contains(physical)
        || crate::selection_session::fixed_view_revision(live, owner)? != Some(revision)
    {
        return Err(invalid());
    }
    // The native owner is textual. As for local trades, ordinal 1 denotes
    // the sole validated owner of this single-world, single-account plan.
    // These aliases never leave this call or replace the SQL identity/CAS.
    let scope = SharedMaterialScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(1).map_err(|_| invalid())?,
        revision: u64::try_from(revision).map_err(|_| invalid())?,
    };
    let actor = SharedMaterialActorScope {
        account: scope,
        role: CharacterId::new(u64::from(physical.id)).map_err(|_| invalid())?,
        role_revision: u64::try_from(live.revision).map_err(|_| invalid())?,
        selection_generation: NonZeroU64::new(u64::from(peer)).ok_or_else(invalid)?,
    };
    let counts = live.globals["AccountFixedMaterials"][owner]["Counts"]
        .as_array()
        .ok_or_else(invalid)?;
    let rows = SharedMaterialKind::ALL
        .into_iter()
        .zip(counts)
        .map(|(kind, value)| {
            Ok(SharedMaterialRow {
                item: kind.item(),
                quantity: value.as_u64().ok_or_else(invalid)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    let balances = SharedMaterialBalances::restore_complete(scope, &rows).map_err(|_| invalid())?;
    let state = physical.state()?;
    let unlocked = |kind: SharedMaterialKind| {
        !terranium_sale::locked_for_craft(&state, i32::from(kind.slot()))
    };
    let proposal = plan_seria_cube_exchange(
        &balances,
        actor,
        VerifiedSeriaCubeExchange {
            scope: actor,
            target,
            quantity,
            original_shop_validated: true,
            current_owner_role_verified: true,
            source_unlocked: unlocked(SharedMaterialKind::ColorlessCube),
            target_unlocked: unlocked(target),
        },
    )
    .map_err(|_| invalid())?;
    let after = proposal.after();
    let mut globals = live.globals.clone();
    let pool = &mut globals["AccountFixedMaterials"][owner];
    pool["Revision"] = json!(i64::try_from(after.scope().revision).map_err(|_| invalid())?);
    pool["Counts"] = json!(after.rows().map(|row| row.quantity));
    Ok((globals, after.quantity(target)))
}
fn stage(state: &Value) -> i32 {
    state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3)
}
fn position(state: &Value, item: i64, slot: i32) -> bool {
    if item == TITLE {
        (9..=40 + stage(state) * 8).contains(&slot)
    } else if gift(item) {
        terranium_sale::material_slot(state, slot)
    } else {
        (65..=96 + stage(state) * 8).contains(&slot) || (3..=8).contains(&slot)
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    body: &[u8],
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let plain = || Ok(terranium_purchase::plain_shop_denial());
    let reject = || terranium_purchase::shop_feedback_denial(BUY_FEEDBACK);
    let Some(selected) = context.selected.filter(|_| context.owner) else {
        return plain();
    };
    if !request(body)
        || u32::from_le_bytes(body[8..12].try_into().unwrap()) != SHOP
        || u32::from_le_bytes(body[12..16].try_into().unwrap()) != NPC
        || context.runtime.phase != "Town"
    {
        return plain();
    }
    if context.runtime.town != 38 || context.runtime.area != 1 {
        return terranium_purchase::shop_feedback_denial(ROOM_FEEDBACK);
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let Some(price) = price(item) else {
        return plain();
    };
    let count = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
    if selected.level < 1
        || count == 0
        || count > i64::from(u16::MAX)
        || count > capacity(item)
        || item == TITLE && count != 1
    {
        return reject();
    }
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return reject();
        }
        Err(e) => return Err(e),
    };
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return reject();
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
        != selected_fixed_revision
    {
        return reject();
    }
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    let Ok(before) = crate::selection_switch::source_selected_physical(&snapshot, &runtime) else {
        return reject();
    };
    if &before != physical {
        return reject();
    }
    let mut state = runtime.state()?;
    let gold = i64::from(crate::ordinary3_pickup::wallet(&state, "gold"));
    let cost = count * price;
    if gold < cost {
        return reject();
    }
    let mut bag = crate::period_inventory::effective_inventory(&state, context.now);
    if bag.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return reject();
    }
    // PlaceInBag respects explicit original equipment, material, ordinary and
    // quick positions, including the separate one-copy title.
    let at = if item == TITLE {
        None
    } else {
        bag.iter().position(|i| {
            i.1 == item
                && i.2 <= capacity(item) - count
                && position(&state, item, i.0)
                && !terranium_sale::locked_for_craft(&state, i.0)
        })
    };
    let (slot, total) = if let Some(at) = at {
        bag[at].2 += count;
        (bag[at].0, bag[at].2)
    } else {
        let free = |slot: &i32| {
            position(&state, item, *slot)
                && !terranium_sale::locked_for_craft(&state, *slot)
                && !bag.iter().any(|i| i.0 == *slot)
        };
        let Some(slot) = (if item == TITLE {
            (9..=64).find(free)
        } else if gift(item) {
            (121..=176).find(free)
        } else {
            (65..=120).chain(3..=8).find(free)
        }) else {
            return reject();
        };
        bag.push((slot, item, count));
        (slot, count)
    };
    state["gold"] = json!(gold - cost);
    let order = state.clone();
    let maximum = crate::repair_catalog::max_durability(item as u32)?;
    let Some(mut row) = crate::tutorial_flags::write_received_items(
        &runtime,
        state,
        &bag,
        context.now,
        |new_item| (new_item == item).then_some(maximum),
    )?
    else {
        return reject();
    };
    let mut next_state = row.state()?;
    let mut actual = crate::period_inventory::effective_inventory(&next_state, context.now);
    actual.sort_by_key(|i| i.0);
    bag.sort_by_key(|i| i.0);
    if actual != bag {
        return reject();
    }
    crate::sale::preserve_order(&order, &mut next_state);
    row.state_json = next_state.to_string();
    let Ok(row) =
        crate::selection_switch::source_selected_physical(&snapshot, &row).and_then(|row| {
            crate::selection_switch::commit_projection(&snapshot, physical, &row, context.now)
        })
    else {
        return reject();
    };
    match store.save_native_character_no_cera_delta_stage(&snapshot, &row) {
        Ok(saved) => Ok(terranium_purchase::shop_receipt(
            saved, before, slot, item, total,
        )),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            reject()
        }
        Err(e) => Err(e),
    }
}
pub(crate) fn publish(
    outcome: Outcome,
    now: i64,
    send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    // Source HandleDaphneBuy has the same bare ACK, deltas, Gold wallet and
    // conditional NPC/collection quest tail for these ordinary gold SKUs.
    level_gold_shop::publish(outcome, now, send)
}

#[cfg(test)]
mod cube_tests {
    use super::*;
    use crate::store::{AccountRecord, CharacterRecord, NativeMysqlConfig};
    use mysql::{Conn, OptsBuilder, params, prelude::Queryable};

    const USER: &str = "cube_fixture";
    const NOW: i64 = 1_800_000_000;
    fn request_body(item: u32, count: u32) -> Vec<u8> {
        let mut b = [item, count, SHOP, NPC]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        b.push(0);
        b
    }
    fn fixture() -> NativeAccountSnapshot {
        let row = CharacterRecord {
            id:1,account_id:USER.into(),slot:0,favorite_slot:0,name:"cubeone".into(),level:42,job:2,
            state_json:json!({"level":42,"job":2,"gold":1234,"cera":0,"inventory":[],"accepted_quests":[],"completed_quests":[],"created":NOW-100}).to_string(),
            other:Default::default(),
        };
        NativeAccountSnapshot {
            revision: 9,
            globals: json!({"AccountCera":{(USER):0},"AccountFixedMaterials":{(USER):{"Version":1,"Revision":7,"Counts":[0,2,0,1,25,0,0,0,0,0,0,1]}}}),
            account: AccountRecord {
                id: USER.into(),
                created: NOW - 500,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![
                row.clone(),
                CharacterRecord {
                    id: 2,
                    slot: 1,
                    name: "cubetwo".into(),
                    ..row
                },
            ],
        }
    }

    #[test]
    fn seria_cube_prices_locks_and_stale_pool() {
        let original = fixture();
        for item in 3033..=3036 {
            let target = SharedMaterialKind::from_item(item).unwrap();
            assert!(request(&request_body(item, 5)));
            let (after, count) =
                exchange_plan(&original, &original.characters[0], 7, 2, target, 5).unwrap();
            let mut expected = original.globals.clone();
            let pool = &mut expected["AccountFixedMaterials"][USER];
            pool["Revision"] = json!(8);
            let at = (item - 3033) as usize;
            pool["Counts"][at] = json!(pool["Counts"][at].as_u64().unwrap() + 5);
            pool["Counts"][4] = json!(0);
            assert_eq!(pool["Counts"][at], count);
            assert_eq!(after, expected);
        }
        let target = SharedMaterialKind::Cube3033;
        let check = |s: &NativeAccountSnapshot, revision, n| {
            exchange_plan(s, &s.characters[0], revision, 2, target, n)
        };
        for n in [0, 6, 65536, u32::MAX] {
            assert!(check(&original, 7, n).is_err());
        }
        assert!(check(&original, 6, 1).is_err());
        assert!(!request(&request_body(3037, 1)));
        for slot in [363, 367] {
            let mut locked = fixture();
            let mut state = locked.characters[0].state().unwrap();
            state["inventory_locks"] = json!({(slot.to_string()):true});
            locked.characters[0].state_json = state.to_string();
            assert!(check(&locked, 7, 1).is_err());
        }
        let mut full = fixture();
        full.globals["AccountFixedMaterials"][USER]["Counts"][0] = json!(i32::MAX);
        assert!(check(&full, 7, 1).is_err());
        let mut overflow = fixture();
        overflow.globals["AccountFixedMaterials"][USER]["Revision"] = json!(i64::MAX);
        assert!(check(&overflow, i64::MAX, 1).is_err());
    }

    #[test]
    #[ignore = "requires a new empty loopback MySQL schema dedicated to this test"]
    fn seria_cube_mysql_commit_fail_retry_and_sibling_projection() {
        let port = std::env::var("SERIA_CUBE_PORT")
            .unwrap()
            .parse::<u16>()
            .unwrap();
        let db = std::env::var("SERIA_CUBE_DATABASE").unwrap();
        assert!(
            db.strip_prefix("dnf100_cube_test_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("SERIA_CUBE_TEST_PASSWORD").unwrap();
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(([127, 0, 0, 1], port).into(), &db, USER, password.clone())
                .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(port)
                .prefer_socket(false)
                .db_name(Some(db))
                .user(Some(USER))
                .pass(Some(password)),
        )
        .unwrap();
        let seed = fixture();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:body)",params!{"owner"=>USER,"body"=>serde_json::to_string(&seed.account).unwrap()}).unwrap();
        for row in &seed.characters {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ord,:body)",
                params!{"id"=>row.id,"owner"=>USER,"slot"=>row.slot,"name"=>&row.name,"ord"=>row.slot,"body"=>serde_json::to_string(row).unwrap()}).unwrap();
        }
        sql.exec_drop(
            "UPDATE cn100_world SET revision=9,globals_json=:body WHERE singleton=1",
            params! {"body"=>seed.globals.to_string()},
        )
        .unwrap();
        let read = || store.account_snapshot(USER).unwrap();
        let start = read();
        let buy = |seen: &NativeAccountSnapshot, index: usize, n: u32| {
            let selected =
                crate::selection_switch::source_selected_runtime(seen, &seen.characters[index])
                    .unwrap();
            let context = Context {
                selected: Some(&selected),
                owner: true,
                runtime: &crate::room_loading::RoomRuntime {
                    town: 38,
                    area: 1,
                    phase: "Town".into(),
                    ..Default::default()
                },
                window: None,
                now: NOW,
            };
            let result = exchange(
                &store,
                &context,
                &request_body(3034, n),
                crate::selection_session::fixed_view_revision(seen, USER).unwrap(),
                Some(seen),
                2,
            )
            .unwrap();
            let mut packets = Vec::new();
            publish(result, NOW, |p| {
                packets.push(p);
                Ok(())
            })
            .unwrap();
            packets
        };
        assert_eq!(buy(&start, 0, 6)[0].body, [0, 4, 0]);
        sql.query_drop("CREATE TRIGGER reject_cube BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cube rollback test'").unwrap();
        assert_eq!(buy(&start, 0, 2)[0].body, [0, 4, 0]);
        sql.query_drop("DROP TRIGGER reject_cube").unwrap();
        assert_eq!(read().globals, start.globals);
        assert_eq!(read().revision, start.revision);
        let packets = buy(&start, 0, 2);
        assert_eq!(
            packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(1, 21), (0, 14), (0, 14), (0, 14)]
        );
        assert_eq!(packets[0].body[0], 1);
        assert_eq!(&packets[0].body[23..27], &4u32.to_le_bytes());
        for (packet, slot, quantity) in [(&packets[1], 364u16, 4u32), (&packets[2], 367, 15)] {
            assert_eq!(&packet.body[3..5], &slot.to_le_bytes());
            assert_eq!(&packet.body[9..13], &quantity.to_le_bytes());
        }
        let first = read();
        assert_eq!(first.revision, 10);
        assert_eq!(
            first.globals["AccountFixedMaterials"][USER]["Counts"],
            json!([0, 4, 0, 1, 15, 0, 0, 0, 0, 0, 0, 1])
        );
        assert_eq!(first.globals["AccountFixedMaterials"][USER]["Revision"], 8);
        assert_eq!(first.characters, start.characters);
        assert_eq!(buy(&start, 1, 1)[0].body, [0, 4, 0]);
        assert_eq!(read().globals, first.globals);
        let last = buy(&first, 1, 3);
        assert_eq!(last[0].body[0], 1);
        assert_eq!(&last[2].body[5..9], &u32::MAX.to_le_bytes());
        assert_eq!(&last[2].body[9..13], &0u32.to_le_bytes());
        let end = read();
        assert_eq!(end.revision, 11);
        assert_eq!(
            end.globals["AccountFixedMaterials"][USER]["Counts"],
            json!([0, 7, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1])
        );
        assert_eq!(end.globals["AccountFixedMaterials"][USER]["Revision"], 9);
        assert_eq!(end.characters, start.characters);
        assert_eq!(buy(&end, 0, 1)[0].body, [0, 4, 0]);
        assert_eq!(read().revision, 11);
    }
}
