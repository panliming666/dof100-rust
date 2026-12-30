//! Original C1 C64 item14/item15 and fd72 three ordinary dye supplies.
//! Only fixed homogeneous plain catalog SKUs; no automatic dye action.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical, source_selected_runtime},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
const DYE_CAP: i64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub product: u32,
    pub item: i64,
    pub count: i64,
    pub price: i64,
}
pub fn offer(product: u32) -> Option<Offer> {
    let (item, count, price) = match product {
        100014 => (14, 1, 600),
        100015 => (14, 5, 2500),
        100016 => (14, 10, 4500),
        100017 => (14, 30, 12000),
        100018 => (15, 1, 150),
        100019 => (15, 10, 1400),
        100020 => (15, 30, 3900),
        100021 => (15, 50, 6000),
        105522 => (490704668, 1, 50),
        105523 => (490704669, 1, 100),
        105524 => (490704670, 1, 100),
        _ => return None,
    };
    Some(Offer {
        product,
        item,
        count,
        price,
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub product: u32,
    pub count: u8,
}
impl Request {
    pub(crate) fn needs_warm_town(self) -> bool {
        matches!(self.product, 105522..=105524)
    }

    fn supported_count(self) -> bool {
        if self.needs_warm_town() {
            self.count == 1
        } else {
            (1..=32).contains(&self.count)
        }
    }
}
pub fn parse_request(body: &[u8]) -> Option<Request> {
    if body.len() < 19 || !matches!(body[0], 0 | 2) || body[1] != 0 || body[3] != 0 {
        return None;
    }
    let count = body[2];
    if !(1..=32).contains(&count) || body.len() != 4 + 15 * usize::from(count) {
        return None;
    }
    let product = u32::from_le_bytes(body[7..11].try_into().ok()?);
    offer(product)?;
    for line in body[4..].chunks_exact(15) {
        if line[0] != 0
            || line[1] != body[5]
            || line[2] != body[6]
            || u32::from_le_bytes(line[3..7].try_into().ok()?) != product
            || line[7..].iter().any(|v| *v != 0)
        {
            return None;
        }
    }
    let request = Request { product, count };
    request.supported_count().then_some(request)
}
fn cera(row: Option<&CharacterRecord>) -> i64 {
    row.and_then(|row| row.state().ok())
        .and_then(|state| state["cera"].as_i64())
        .filter(|amount| i32::try_from(*amount).is_ok())
        .unwrap_or(0)
        .max(0)
}
pub struct Plan {
    pub character: CharacterRecord,
    pub slot: i32,
    pub total: i64,
    pub is_new: bool,
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(offer) = offer(request.product).filter(|_| request.supported_count()) else {
        return Ok(None);
    };
    let amount = cera(Some(row));
    let cost = offer.price * i64::from(request.count);
    if row.account_id != snapshot.account.id || amount < cost {
        return Ok(None);
    }
    if request.needs_warm_town()
        && (now < 0
            || !snapshot.characters.iter().any(|r| r == row)
            || !canonical_dye_bag(&row.state()?)
            || snapshot.globals["AccountCera"][row.account_id.as_str()].as_i64() != Some(amount))
    {
        return Ok(None);
    }
    let runtime = source_selected_runtime(snapshot, row)?;
    let mut state = runtime.state()?;
    // The new dye-supply path refuses a malformed old bag instead of treating parse
    // failures as an empty inventory. Existing older SKU behavior is unchanged.
    if request.needs_warm_town() && !canonical_dye_bag(&state) {
        return Ok(None);
    }
    let mut items = crate::period_inventory::effective_inventory(&state, now);
    let credit = offer.count * i64::from(request.count);
    let cap = if request.needs_warm_town() {
        DYE_CAP
    } else {
        i64::from(i32::MAX)
    };
    let end = 96 + crate::tutorial_flags::expansion(&state);
    let merge = items.iter().position(|old| {
        old.1 == offer.item
            && old.2 <= cap - credit
            && !crate::tutorial_flags::locked(&state, old.0)
            && ((3..=8).contains(&old.0) || (65..=end).contains(&old.0))
    });
    let (slot, total, is_new) = if let Some(index) = merge {
        items[index].2 += credit;
        (items[index].0, items[index].2, false)
    } else {
        let used = items
            .iter()
            .map(|item| item.0)
            .collect::<std::collections::BTreeSet<_>>();
        if used.len() != items.len() {
            return Ok(None);
        }
        let Some(slot) = (3..=8)
            .chain(65..=end)
            .find(|slot| !used.contains(slot) && !crate::tutorial_flags::locked(&state, *slot))
        else {
            return Ok(None);
        };
        items.push((slot, offer.item, credit));
        (slot, credit, true)
    };
    state["cera"] = serde_json::json!(amount - cost);
    let Some(next) =
        crate::tutorial_flags::write_received_items(&runtime, state, &items, now, |new_item| {
            (new_item == offer.item).then_some(0)
        })?
    else {
        return Ok(None);
    };
    let physical = source_selected_physical(snapshot, &next)?;
    let character = commit_projection(snapshot, row, &physical, now)?;
    Ok(Some(Plan {
        character,
        slot,
        total,
        is_new,
    }))
}
// Validate only canonical rows (and reject duplicates), without interpreting
// damaged documents as empty before a new asset transaction.
fn canonical_dye_bag(state: &serde_json::Value) -> bool {
    let Some(raw) = state.get("inventory") else {
        return true;
    };
    let Some(rows) = raw.as_array() else {
        return false;
    };
    let mut used = std::collections::BTreeSet::new();
    rows.iter().all(|row| {
        let Some(values) = row.as_array().filter(|r| r.len() == 3) else {
            return false;
        };
        let Some(slot) = values[0].as_i64().and_then(|v| i32::try_from(v).ok()) else {
            return false;
        };
        values[1].as_i64().is_some_and(|item| {
            (1..i64::from(u32::MAX)).contains(&item) && (slot >= 3 || (slot == 1 && item == 1))
        }) && values[2]
            .as_i64()
            .is_some_and(|count| (1..=i64::from(i32::MAX)).contains(&count))
            && used.insert(slot)
    })
}

pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub publication_failure: Option<StoreError>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn wallet(amount: i64) -> EntryPacket {
    let mut body = vec![1];
    body.extend((amount as u32).to_le_bytes());
    body.extend([0; 8]);
    packet(0, 53, body)
}
fn reject(request: Request, error: u8, amount: i64) -> Outcome {
    let mut body = vec![0, error, 0, 0];
    body.extend(u32::MAX.to_le_bytes());
    body.extend(request.product.to_le_bytes());
    body.extend([0; 12]);
    Outcome {
        prepared: None,
        packets: vec![packet(1, 64, body), wallet(amount)],
        publication_failure: None,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current_owner: bool,
    request: Request,
    now: i64,
) -> Result<Outcome, StoreError> {
    let guarded_dye = request.needs_warm_town();
    let amount = cera(selected);
    // The new products never expose a wallet before the current owner and
    // cached raw/hidden authority are validated; preserve older SKU outputs.
    let early_amount = if guarded_dye { 0 } else { amount };
    let Some(offer) = offer(request.product).filter(|_| !guarded_dye || request.supported_count())
    else {
        return Ok(reject(request, 20, early_amount));
    };
    let cost = offer.price * i64::from(request.count);
    if !guarded_dye && cost > amount {
        return Ok(reject(request, 11, amount));
    }
    let Some(selected) = selected.filter(|_| current_owner) else {
        return Ok(reject(request, 20, early_amount));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(reject(request, 20, early_amount));
        }
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        || !requested.is_some_and(|old| {
            old.row.id == selected.id
                && old.row.account_id == selected.account_id
                && (!guarded_dye || old.row.state_json == selected.state_json)
                && fixed_view_revision(&snapshot, &selected.account_id).ok()
                    == Some(old.fixed_revision)
        })
    {
        return Ok(reject(request, 20, early_amount));
    }
    let physical = source_selected_physical(&snapshot, selected)?;
    if guarded_dye {
        if snapshot.account.id != physical.account_id
            || !snapshot.characters.iter().any(|row| row == &physical)
            || cera(Some(&physical)) != amount
            || snapshot.globals["AccountCera"][physical.account_id.as_str()].as_i64()
                != Some(amount)
        {
            return Ok(reject(request, 20, 0));
        }
        if cost > amount {
            return Ok(reject(request, 11, amount));
        }
    }
    let planned = match plan(&snapshot, &physical, request, now) {
        Ok(Some(planned)) => planned,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(request, 20, amount)),
        Err(error) => return Err(error),
    };
    let saved = match store.save_native_cera_debit_stage(&snapshot, &planned.character, cost) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject(request, 20, amount)),
    };
    let mut packets = Vec::new();
    for index in 0..request.count {
        let mut ack = vec![1, 0];
        ack.extend(u32::MAX.to_le_bytes());
        ack.extend(request.product.to_le_bytes());
        ack.extend(u32::from(index).to_le_bytes());
        ack.extend(u32::from(request.count - 1).to_le_bytes());
        ack.extend([0; 6]);
        packets.push(packet(1, 64, ack));
    }
    let publish = (|| {
        let mut body = vec![0, 1, 0];
        body.extend(
            dof100_wire::InventoryRow153 {
                slot: planned.slot as u16,
                template: offer.item as u32,
                quantity: planned.total as u32,
                attributes: [0; 143],
            }
            .encode(),
        );
        let opcode = if planned.is_new { 916 } else { 14 };
        crate::craft::NativeCraftView::read_display(&saved.character.state()?)?
            .project_packet(0, opcode, &mut body)?;
        packets.push(packet(0, opcode, body));
        packets.push(wallet(amount - cost));
        Ok::<(), StoreError>(())
    })();
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure: publish.err(),
    })
}

#[cfg(test)]
mod paid_dye_tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::{Value, json};

    const NOW: i64 = 1_798_300_000;
    const SOURCE: [(u32, i64, i64); 3] = [
        (105522, 490704668, 50),
        (105523, 490704669, 100),
        (105524, 490704670, 100),
    ];

    fn body(product: u32, count: u8) -> Vec<u8> {
        let mut body = vec![0, 0, count, 0];
        for _ in 0..count {
            body.extend([0, 0, 0]);
            body.extend(product.to_le_bytes());
            body.extend([0; 8]);
        }
        body
    }

    fn row(amount: i64, inventory: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "fixture-dye".into(),
            slot: 0,
            name: "FixtureDye".into(),
            level: 10,
            job: 0,
            state_json: json!({"cera":amount,"inventory":inventory,
                "avatar_inventory":[[0,39032,3,NOW-10,1,1]],
                "avatar_dyes":{"0":{"Item":39032,"Period":3,"Started":NOW-10,"Color":3}},
                "unknown":"keep"})
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }

    fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            revision: 3,
            globals: json!({
                "AccountCera": {(row.account_id.clone()):cera(Some(row))},
                "AccountFixedMaterials": {(row.account_id.clone()):{
                    "Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]
                }}
            }),
            characters: vec![row.clone()],
        }
    }

    #[test]
    fn exact_three_source_offers_and_no_new_cart_shapes() {
        for (product, item, cost) in SOURCE {
            let parsed = parse_request(&body(product, 1)).unwrap();
            assert_eq!(parsed.product, product);
            assert_eq!(parsed.count, 1);
            assert!(parsed.needs_warm_town());
            assert_eq!(
                offer(product),
                Some(Offer {
                    product,
                    item,
                    count: 1,
                    price: cost
                })
            );
            assert!(parse_request(&body(product, 2)).is_none());
            let mut related = body(product, 1);
            related[18] = 1;
            assert!(parse_request(&related).is_none());
        }
        assert!(offer(105521).is_none());
        assert!(offer(105525).is_none());
        for product in 100014..=100021 {
            assert!(!parse_request(&body(product, 32)).unwrap().needs_warm_town());
        }
    }

    #[test]
    fn paid_dye_three_catalog_rows_preserve_avatar_state_and_existing_inventory() {
        for (product, item, cost) in SOURCE {
            let row = row(cost, json!([[4, 14, 1]]));
            let old = row.state().unwrap();
            let next = plan(
                &snapshot(&row),
                &row,
                parse_request(&body(product, 1)).unwrap(),
                NOW,
            )
            .unwrap()
            .unwrap();
            let state = next.character.state().unwrap();
            assert_eq!((next.slot, next.total, next.is_new), (3, 1, true));
            assert_eq!(state["inventory"], json!([[3, item, 1], [4, 14, 1]]));
            assert_eq!(state["cera"], 0);
            assert_eq!(state["avatar_inventory"], old["avatar_inventory"]);
            assert_eq!(state["avatar_dyes"], old["avatar_dyes"]);
            assert_eq!(state["unknown"], "keep");
            assert_eq!(row.state().unwrap(), old);
        }
    }

    #[test]
    fn dye_stack_cap_lock_and_full_bag_follow_source() {
        for (product, item, cost) in SOURCE {
            let request = parse_request(&body(product, 1)).unwrap();
            let almost = row(cost, json!([[65, item, 999]]));
            let next = plan(&snapshot(&almost), &almost, request, NOW)
                .unwrap()
                .unwrap();
            assert_eq!((next.slot, next.total, next.is_new), (65, 1000, false));
            let full_stack = row(cost, json!([[65, item, 1000]]));
            let next = plan(&snapshot(&full_stack), &full_stack, request, NOW)
                .unwrap()
                .unwrap();
            assert_eq!((next.slot, next.total, next.is_new), (3, 1, true));
            assert_eq!(
                next.character.state().unwrap()["inventory"],
                json!([[3, item, 1], [65, item, 1000]])
            );

            let mut locked = almost.clone();
            let mut state = locked.state().unwrap();
            state["inventory_locks"] = json!({"3":1,"65":1});
            locked.state_json = state.to_string();
            let next = plan(&snapshot(&locked), &locked, request, NOW)
                .unwrap()
                .unwrap();
            assert_eq!((next.slot, next.total, next.is_new), (4, 1, true));

            let mut stock = vec![[65, item, 1000]];
            stock.extend((3..=8).chain(66..=96).map(|slot| [slot, 14, 1]));
            let full = row(cost, json!(stock));
            assert!(
                plan(&snapshot(&full), &full, request, NOW)
                    .unwrap()
                    .is_none()
            );
            let mut expanded = full.clone();
            let mut state = expanded.state().unwrap();
            state["inventory_expansion_stage"] = json!(1);
            expanded.state_json = state.to_string();
            let next = plan(&snapshot(&expanded), &expanded, request, NOW)
                .unwrap()
                .unwrap();
            assert_eq!((next.slot, next.total, next.is_new), (97, 1, true));
        }
    }

    #[test]
    fn new_paid_dyes_refuse_invalid_wallet_owner_and_malformed_bag() {
        for (product, item, cost) in SOURCE {
            let request = parse_request(&body(product, 1)).unwrap();
            let poor = row(cost - 1, json!([]));
            assert!(
                plan(&snapshot(&poor), &poor, request, NOW)
                    .unwrap()
                    .is_none()
            );
            let valid = row(cost, json!([]));
            let mut wrong = snapshot(&valid);
            wrong.account.id = "other-fixture".into();
            assert!(plan(&wrong, &valid, request, NOW).unwrap().is_none());
            let mut wrong = snapshot(&valid);
            wrong.globals["AccountCera"]["fixture-dye"] = json!(cost + 1);
            assert!(plan(&wrong, &valid, request, NOW).unwrap().is_none());
            let mut wrong = snapshot(&valid);
            wrong.characters[0].state_json = "{}".into();
            assert!(plan(&wrong, &valid, request, NOW).unwrap().is_none());
            for bag in [
                json!(null),
                json!([[3, item, "bad"]]),
                json!([[3, item, 1], [3, 14, 1]]),
            ] {
                let invalid = row(cost, bag);
                assert!(
                    plan(&snapshot(&invalid), &invalid, request, NOW)
                        .unwrap()
                        .is_none()
                );
            }
        }
    }

    #[test]
    #[ignore = "fresh dedicated disposable loopback MySQL paid dye supply schema"]
    fn actual_isolated_paid_dyes_owner_rollback_and_exact_receipts() {
        use crate::store::NativeMysqlConfig;
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};

        let database = std::env::var("RUST_DYE_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_dye_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_DYE_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();

        let selected = row(300, json!([[65, 490704668, 999]]));
        let mut sibling = row(300, json!([]));
        sibling.id = 2;
        sibling.slot = 1;
        sibling.name = "FixtureSibling".into();
        let mut other = row(50, json!([]));
        other.id = 3;
        other.name = "FixtureForeign".into();
        other.account_id = "fixture-foreign".into();
        let mut snap = snapshot(&selected);
        snap.globals["AccountCera"]["fixture-foreign"] = json!(50);
        snap.globals["AccountFixedMaterials"]["fixture-foreign"] =
            snap.globals["AccountFixedMaterials"]["fixture-dye"].clone();
        for (ordinal, role) in [&selected, &other].into_iter().enumerate() {
            let account = snapshot(role).account;
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",
                params!{"id"=>&account.id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account).unwrap()}).unwrap();
        }
        for (ordinal, role) in [&selected, &sibling, &other].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,
                    "ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop(
            "UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params! {"globals"=>snap.globals.to_string()},
        )
        .unwrap();
        let owner = &selected.account_id;
        let initial = store.account_snapshot(owner).unwrap();
        let foreign = store.account_snapshot(&other.account_id).unwrap();
        let initial_auth = RequestedRoster::from_physical(&initial, &selected).unwrap();
        let request = parse_request(&body(105522, 1)).unwrap();
        let denied = execute(
            &store,
            Some(&selected),
            Some(&initial_auth),
            false,
            request,
            NOW,
        )
        .unwrap();
        assert!(denied.prepared.is_none());
        assert_eq!(denied.packets[1].body, wallet(0).body);
        let mut stale = initial_auth.clone();
        stale.fixed_revision = Some(1);
        let denied = execute(&store, Some(&selected), Some(&stale), true, request, NOW).unwrap();
        assert!(denied.prepared.is_none());
        assert_eq!(denied.packets[1].body, wallet(0).body);
        sql.query_drop("CREATE TRIGGER dye_purchase_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated dye purchase fault'").unwrap();
        let denied = execute(
            &store,
            Some(&selected),
            Some(&initial_auth),
            true,
            request,
            NOW,
        )
        .unwrap();
        sql.query_drop("DROP TRIGGER dye_purchase_fault").unwrap();
        assert!(denied.prepared.is_none());
        let unchanged = store.account_snapshot(owner).unwrap();
        assert_eq!(unchanged.revision, initial.revision);
        assert_eq!(unchanged.globals, initial.globals);
        assert_eq!(unchanged.characters, initial.characters);

        let original = selected.state().unwrap();
        let mut current = selected.clone();
        let mut balance = 300;
        for (index, (product, item, cost)) in SOURCE.into_iter().enumerate() {
            let before = store.account_snapshot(owner).unwrap();
            let auth = RequestedRoster::from_physical(&before, &current).unwrap();
            let result = execute(
                &store,
                Some(&current),
                Some(&auth),
                true,
                parse_request(&body(product, 1)).unwrap(),
                NOW,
            )
            .unwrap();
            assert!(result.publication_failure.is_none());
            let saved = result.prepared.unwrap();
            balance -= cost;
            let slot = [65, 3, 4][index];
            let total = if index == 0 { 1000 } else { 1 };
            let opcode = if index == 0 { 14 } else { 916 };
            let mut ack = vec![1, 0];
            ack.extend(u32::MAX.to_le_bytes());
            ack.extend(product.to_le_bytes());
            ack.extend([0; 14]);
            let mut item_body = vec![0, 1, 0];
            item_body.extend(
                dof100_wire::InventoryRow153 {
                    slot,
                    template: item as u32,
                    quantity: total,
                    attributes: [0; 143],
                }
                .encode(),
            );
            assert_eq!(
                result
                    .packets
                    .iter()
                    .map(|p| (p.class, p.opcode, p.compressed))
                    .collect::<Vec<_>>(),
                [(1, 64, false), (0, opcode, false), (0, 53, false)]
            );
            assert_eq!(result.packets[0].body, ack);
            assert_eq!(result.packets[1].body, item_body);
            assert_eq!(result.packets[2].body, wallet(balance).body);
            let after = store.account_snapshot(owner).unwrap();
            assert_eq!(after.characters, saved.snapshot.characters);
            assert_eq!(after.globals["AccountCera"][owner.as_str()], balance);
            assert_eq!(
                after.globals["AccountFixedMaterials"],
                initial.globals["AccountFixedMaterials"]
            );
            assert!(
                after
                    .characters
                    .iter()
                    .all(|row| cera(Some(row)) == balance)
            );
            let sibling_after = after
                .characters
                .iter()
                .find(|row| row.id == 2)
                .unwrap()
                .state()
                .unwrap();
            assert_eq!(sibling_after["inventory"], json!([]));
            assert_eq!(
                saved.character.state().unwrap()["avatar_dyes"],
                original["avatar_dyes"]
            );
            assert_eq!(
                saved.character.state().unwrap()["avatar_inventory"],
                original["avatar_inventory"]
            );
            current = saved.character;
        }
        assert_eq!(
            current.state().unwrap()["inventory"],
            json!([[3, 490704669, 1], [4, 490704670, 1], [65, 490704668, 1000]])
        );
        let after = store.account_snapshot(owner).unwrap();
        let denied = execute(
            &store,
            Some(&selected),
            Some(&initial_auth),
            true,
            request,
            NOW,
        )
        .unwrap();
        assert!(denied.prepared.is_none());
        assert_eq!(denied.packets[1].body, wallet(0).body);
        assert_eq!(
            store.account_snapshot(owner).unwrap().characters,
            after.characters
        );
        let foreign_after = store.account_snapshot(&other.account_id).unwrap();
        assert_eq!(foreign_after.characters, foreign.characters);
        assert_eq!(foreign_after.globals["AccountCera"]["fixture-foreign"], 50);
    }
}
