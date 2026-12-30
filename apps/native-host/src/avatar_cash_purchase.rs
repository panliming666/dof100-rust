//! Fixed ordinary C64 single-style purchase; twelve permanent hats only.
//! Source fd72: CashShopCatalog, AvatarOptionRules, PlanPurchaseItem and
//! ordinary homogeneous CashCart. Durable writes use the existing owner,
//! selected-row CAS and account Cera debit transaction only.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

// Exact original permanent hat catalog, not a product-ID range or generic
// avatar allowlist. All entries share price, period, jobs and options.
const HATS: [(u32, i64); 12] = [
    (120002, 39032),
    (120005, 39033),
    (120008, 39034),
    (120011, 39035),
    (120014, 39040),
    (120017, 39041),
    (120020, 39042),
    (120023, 39043),
    (120026, 39044),
    (120029, 39045),
    (120032, 39047),
    (120035, 39046),
];

fn source_item(product: u32) -> Option<i64> {
    HATS.iter()
        .find(|(id, _)| *id == product)
        .map(|(_, item)| *item)
}

#[cfg(test)]
const PRODUCT: u32 = 120002;
#[cfg(test)]
const ITEM: i64 = 39032;
const PERIOD: i32 = 3;
const COST: i64 = 4500;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    product: u32,
    period: u8,
    ability: u8,
}

/// Exact ordinary single plain legacy line for these fixed source catalog SKUs.
/// Other cart shapes/products remain outside this service.
pub fn parse_request(body: &[u8]) -> Option<Request> {
    if body.len() != 19
        || !matches!(body[0], 0 | 2)
        || body[1..5] != [0, 1, 0, 0]
        || body[11..].iter().any(|&v| v != 0)
    {
        return None;
    }
    let product = u32::from_le_bytes(body[7..11].try_into().ok()?);
    source_item(product)?;
    Some(Request {
        product,
        period: body[6],
        ability: body[5],
    })
}

fn cera(row: Option<&CharacterRecord>) -> i64 {
    row.and_then(|row| row.state().ok())
        .and_then(|state| state["cera"].as_i64())
        .filter(|amount| (0..=i64::from(i32::MAX)).contains(amount))
        .unwrap_or(0)
}

pub struct Plan {
    pub character: CharacterRecord,
    product: u32,
    item: i64,
    slot: i32,
    purchased_at: i64,
    ability: i32,
}

/// Strictly retain existing, canonical source avatar rows. A malformed
/// document must not be interpreted as an empty inventory and overwritten.
fn existing_rows(state: &Value) -> Option<Vec<Value>> {
    if state
        .get("avatar_expansion_stage")
        .is_some_and(|v| v.as_i64().is_none_or(|n| !(0..=45).contains(&n)))
    {
        return None;
    }
    let mut result = Vec::new();
    let mut occupied = BTreeSet::new();
    if let Some(raw) = state.get("avatar_inventory") {
        for row in raw.as_array()? {
            let values = row.as_array().filter(|v| v.len() == 6)?;
            let slot = values[0].as_i64().filter(|s| (0..=479).contains(s))?;
            values[1]
                .as_i64()
                .filter(|i| (1..=i64::from(u32::MAX)).contains(i))?;
            values[2].as_i64().filter(|p| (1..=3).contains(p))?;
            values[3].as_i64()?;
            values[4].as_i64().filter(|n| *n > 0)?;
            i32::try_from(values[5].as_i64()?).ok()?;
            if !occupied.insert(slot) {
                return None;
            }
            result.push(row.clone());
        }
    }
    Some(result)
}

/// Plan one of twelve paid permanent swordman/demonic-swordman hats. The SKU, price,
/// eligible jobs and options are fixed by the source, never supplied by a
/// caller. This requires the exact already owned physical role and wallet.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(item) = source_item(request.product) else {
        return Ok(None);
    };
    let amount = cera(Some(row));
    if row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|existing| existing == row)
        || snapshot.globals["AccountCera"][row.account_id.as_str()].as_i64() != Some(amount)
        || amount < COST
        || request.period != PERIOD as u8
        || !matches!(row.job, 0 | 9)
        || request.ability > 4
        || now < 0
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let Some(mut items) = existing_rows(&state) else {
        return Ok(None);
    };
    let last = 119 + i32::from(crate::avatar_inventory::extra_slots(&state));
    let occupied: BTreeSet<i32> = items
        .iter()
        .filter_map(|r| r[0].as_i64().and_then(|s| i32::try_from(s).ok()))
        .collect();
    // Do not normalize or relocate anomalous old rows outside the actual bag.
    if occupied.iter().any(|slot| *slot > last) {
        return Ok(None);
    }
    let Some(slot) = (0..=last).find(|slot| !occupied.contains(slot)) else {
        return Ok(None);
    };
    let ability = i32::from(request.ability);
    items.push(json!([slot, item, PERIOD, now, 1, ability]));
    items.sort_by_key(|row| row[0].as_i64().expect("validated slot"));
    state["avatar_inventory"] = Value::Array(items);
    state["cera"] = json!(amount - COST);
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    let character = commit_projection(snapshot, row, &next, now)?;
    Ok(Some(Plan {
        character,
        product: request.product,
        item,
        slot,
        purchased_at: now,
        ability,
    }))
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
fn reject(product: u32, error: u8, amount: i64) -> Outcome {
    let mut body = vec![0, error, 0, 0];
    body.extend(u32::MAX.to_le_bytes());
    body.extend(product.to_le_bytes());
    body.extend([0; 12]);
    Outcome {
        prepared: None,
        packets: vec![packet(1, 64, body), wallet(amount)],
        publication_failure: None,
    }
}

fn success_packets(planned: &Plan, amount: i64) -> Result<Vec<EntryPacket>, StoreError> {
    let mut ack = vec![1, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(planned.product.to_le_bytes());
    ack.extend([0; 14]);
    let avatar = crate::avatar_inventory::Avatar {
        slot: planned.slot,
        item: planned.item,
        period: PERIOD,
        started: planned.purchased_at,
        count: 1,
        ability: planned.ability,
    };
    // Original NewAvatar916 is the plain AvatarRow168 (no dye projection).
    let body = crate::avatar_inventory::bag_row(&avatar, planned.purchased_at)?;
    Ok(vec![
        packet(1, 64, ack),
        packet(0, 916, body),
        wallet(amount - COST),
    ])
}

/// The existing native owner/selection authority and Cera transaction are
/// mandatory. Failure has no write or avatar grant; commit outcome unknown
/// remains unknown, rather than encouraging a double payment.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current_owner: bool,
    phase: &str,
    request: Request,
    now: i64,
) -> Result<Outcome, StoreError> {
    if source_item(request.product).is_none() {
        return Ok(reject(request.product, 20, 0));
    }
    // Current-owner/phase and the cached physical authority are checked
    // before any wallet-dependent response. A rejected old or foreign view
    // never receives an account balance from this new handler.
    let Some(selected) = selected.filter(|_| current_owner && phase == "Town") else {
        return Ok(reject(request.product, 20, 0));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(reject(request.product, 20, 0));
        }
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        || !requested.is_some_and(|old| {
            old.row.id == selected.id
                && old.row.account_id == selected.account_id
                && old.row.state_json == selected.state_json
                && fixed_view_revision(&snapshot, &selected.account_id).ok()
                    == Some(old.fixed_revision)
        })
    {
        return Ok(reject(request.product, 20, 0));
    }
    let physical = source_selected_physical(&snapshot, selected)?;
    let amount = cera(Some(&physical));
    if snapshot.account.id != physical.account_id
        || !snapshot.characters.iter().any(|row| row == &physical)
        || cera(Some(selected)) != amount
        || snapshot.globals["AccountCera"][physical.account_id.as_str()].as_i64() != Some(amount)
    {
        return Ok(reject(request.product, 20, 0));
    }
    if request.period != PERIOD as u8 || request.ability == 255 {
        return Ok(reject(request.product, 20, amount));
    }
    if amount < COST {
        return Ok(reject(request.product, 11, amount));
    }
    let planned = match plan(&snapshot, &physical, request, now) {
        Ok(Some(planned)) => planned,
        Ok(None) | Err(StoreError::InvalidRecord) => {
            return Ok(reject(request.product, 20, amount));
        }
        Err(error) => return Err(error),
    };
    let saved = match store.save_native_cera_debit_stage(&snapshot, &planned.character, COST) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject(request.product, 20, amount)),
    };
    // Publish only after the durable transaction, retaining its committed row
    // if preparing the display fails. A permanent row has no time-dependent
    // serialization failure for its exact valid source metadata.
    let (packets, publication_failure) = match success_packets(&planned, amount) {
        Ok(packets) => (packets, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRecord, NativeMysqlConfig};

    const NOW: i64 = 1_798_300_000;

    fn row(id: u16, owner: &str, job: u8, amount: i32, avatars: Value) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: owner.into(),
            slot: id - 1,
            name: format!("Fixture{id}"),
            level: 10,
            job,
            state_json: json!({"cera": amount, "avatar_inventory":avatars, "unknown":"keep+me", "inventory":[]}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }

    fn account(owner: &str) -> AccountRecord {
        AccountRecord {
            id: owner.into(),
            created: 0,
            password_hash: None,
            other: Default::default(),
        }
    }

    fn empty_material_view() -> Value {
        json!({"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]})
    }

    fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 3,
            globals: json!({
                "AccountCera": {(row.account_id.clone()):cera(Some(row))},
                "AccountFixedMaterials": {(row.account_id.clone()): empty_material_view()}
            }),
            account: account(&row.account_id),
            characters: vec![row.clone()],
        }
    }

    fn request(ability: u8) -> Request {
        Request {
            product: PRODUCT,
            period: 3,
            ability,
        }
    }

    #[test]
    fn only_plain_single_source_sku_is_recognized() {
        let mut body = vec![0, 0, 1, 0, 0, 2, 3];
        body.extend(PRODUCT.to_le_bytes());
        body.extend([0; 8]);
        assert_eq!(parse_request(&body), Some(request(2)));
        for (at, val) in [
            (0, 1),
            (1, 1),
            (2, 2),
            (3, 1),
            (4, 1),
            (7, 1),
            (11, 1),
            (18, 1),
        ] {
            let mut invalid = body.clone();
            invalid[at] = val;
            assert!(parse_request(&invalid).is_none());
        }
    }

    #[test]
    fn fixed_source_style_is_paid_and_allocated_as_separate_sorted_instance() {
        let row = row(
            1,
            "fixture",
            0,
            10_000,
            json!([[2, 39032, 3, NOW - 10, 1, 0], [0, 39032, 3, NOW - 20, 1, 1]]),
        );
        let snap = snapshot(&row);
        let first = plan(&snap, &row, request(4), NOW).unwrap().unwrap();
        let state = first.character.state().unwrap();
        assert_eq!(first.slot, 1);
        assert_eq!(
            state["avatar_inventory"],
            json!([
                [0, 39032, 3, NOW - 20, 1, 1],
                [1, 39032, 3, NOW, 1, 4],
                [2, 39032, 3, NOW - 10, 1, 0]
            ])
        );
        assert_eq!(state["cera"], 5500);
        assert_eq!(state["inventory"], row.state().unwrap()["inventory"]);
        assert_eq!(state["unknown"], "keep+me");
        assert!(first.character.state_json.contains("\\u002B"));
        assert_eq!(row.state().unwrap()["cera"], 10_000);
        let packets = success_packets(&first, 10_000).unwrap();
        assert_eq!(
            packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(1, 64), (0, 916), (0, 53)]
        );
        assert_eq!(packets[0].body.len(), 24);
        assert_eq!(packets[1].body.len(), 168);
        assert_eq!(&packets[1].body[14..16], &4u16.to_le_bytes());
        assert_eq!(&packets[2].body[1..5], &5500u32.to_le_bytes());
    }

    fn source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-hat-twelve-fd72.json"
        ))
        .unwrap()
    }

    fn plain_body(product: u32, ability: u8) -> Vec<u8> {
        let mut body = vec![0, 0, 1, 0, 0, ability, 3];
        body.extend(product.to_le_bytes());
        body.extend([0; 8]);
        body
    }

    #[test]
    fn every_fixed_source_option_and_job_preserves_exact_permanent_display() {
        let fixture = source_fixture();
        assert_eq!(
            fixture["source_commit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 12);
        let mut exact = Vec::new();
        // Compare the full source metadata and layouts rather than selected
        // byte substrings. 12 named products x 2 source jobs x 5 options.
        for entry in family {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            exact.push((product, item));
            assert_eq!(entry["price_cera"], 4500);
            assert_eq!(entry["period"], 3);
            assert_eq!(entry["quantity"], 1);
            assert_eq!(entry["jobs"], json!([0, 9]));
            assert_eq!(entry["options"], json!([0, 1, 2, 3, 4]));
            assert_eq!(entry["native_model_job_mask"], 513);
            assert_eq!(entry["equipment_kind"], "[hat avatar]");
            assert_eq!(entry["ordinary_offer_overlap"], false);
            assert_eq!(entry["package_commodity"], false);
            assert_eq!(source_item(product), Some(item));
            for unrelated in [product - 2, product - 1, 120038, 120086, 105522, 999999] {
                assert!(parse_request(&plain_body(unrelated, 0)).is_none());
            }
            for job in [0, 9] {
                for ability in 0..=4 {
                    let row = row(1, "fixture", job, 4500, json!([]));
                    let request = parse_request(&plain_body(product, ability)).unwrap();
                    let planned = plan(&snapshot(&row), &row, request, NOW).unwrap().unwrap();
                    assert_eq!(
                        planned.character.state().unwrap()["avatar_inventory"],
                        json!([[0, item, 3, NOW, 1, ability]])
                    );
                    assert_eq!(planned.character.state().unwrap()["cera"], 0);
                    let packets = success_packets(&planned, 4500).unwrap();
                    let mut expected_ack = [0_u8; 24];
                    expected_ack[0] = 1;
                    expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                    let mut expected_avatar = [0_u8; 168];
                    expected_avatar[0] = 1;
                    expected_avatar[1] = 1;
                    expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                    expected_avatar[14] = ability;
                    let expected_wallet = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                    assert_eq!(
                        packets
                            .iter()
                            .map(|p| (p.class, p.opcode, p.compressed))
                            .collect::<Vec<_>>(),
                        [(1, 64, false), (0, 916, false), (0, 53, false)]
                    );
                    assert_eq!(packets[0].body, expected_ack);
                    assert_eq!(packets[1].body, expected_avatar);
                    assert_eq!(packets[2].body, expected_wallet);
                }
            }
            let wrong_job = row(1, "fixture", 1, 4500, json!([]));
            let valid = parse_request(&plain_body(product, 0)).unwrap();
            assert!(
                plan(&snapshot(&wrong_job), &wrong_job, valid, NOW)
                    .unwrap()
                    .is_none()
            );
            let allowed = row(1, "fixture", 0, 4500, json!([]));
            let wrong_option = parse_request(&plain_body(product, 5)).unwrap();
            assert!(
                plan(&snapshot(&allowed), &allowed, wrong_option, NOW)
                    .unwrap()
                    .is_none()
            );
            let mut bad_period = plain_body(product, 0);
            bad_period[6] = 2;
            assert!(
                plan(
                    &snapshot(&allowed),
                    &allowed,
                    parse_request(&bad_period).unwrap(),
                    NOW
                )
                .unwrap()
                .is_none()
            );
        }
        assert_eq!(exact.as_slice(), &HATS);
    }

    #[test]
    fn unsupported_owner_wallet_options_job_period_and_legacy_corruption_never_plan() {
        for (job, amount, req) in [
            (1, 10_000, request(0)),
            (0, 4499, request(0)),
            (0, 10_000, request(5)),
            (
                0,
                10_000,
                Request {
                    product: PRODUCT,
                    period: 2,
                    ability: 0,
                },
            ),
            (0, 10_000, request(255)),
        ] {
            let row = row(1, "fixture", job, amount, json!([]));
            assert!(plan(&snapshot(&row), &row, req, NOW).unwrap().is_none());
        }
        let row = row(1, "fixture", 9, 4500, json!([]));
        let mut snap = snapshot(&row);
        assert!(plan(&snap, &row, request(0), NOW).unwrap().is_some());
        snap.account.id = "other-fixture".into();
        assert!(plan(&snap, &row, request(0), NOW).unwrap().is_none());
        let mut snap = snapshot(&row);
        snap.globals["AccountCera"]["fixture"] = json!(4501);
        assert!(plan(&snap, &row, request(0), NOW).unwrap().is_none());
        for bad in [
            json!(null),
            json!({}),
            json!([[0, 39032, 3, 0, 1, 0], [0, 39032, 3, 0, 1, 0]]),
            json!([[0, 39032, 3, 0, 1, 0], [1, 39032, 3, 0, 1, "bad"]]),
            json!([[300, 39032, 3, 0, 1, 0]]),
        ] {
            let row = self::row(1, "fixture", 0, 5000, bad);
            assert!(
                plan(&snapshot(&row), &row, request(0), NOW)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn full_bag_no_purchase_and_existing_legacy_capacity_preserved() {
        let full = json!(
            (0..=119)
                .map(|slot| json!([slot, 39032, 3, 0, 1, 0]))
                .collect::<Vec<_>>()
        );
        let row = row(1, "fixture", 0, 4500, full.clone());
        assert!(
            plan(&snapshot(&row), &row, request(1), NOW)
                .unwrap()
                .is_none()
        );
        let mut expanded = row.clone();
        let mut state = row.state().unwrap();
        state["avatar_expansion_stage"] = json!(1);
        expanded.state_json = state.to_string();
        let next = plan(&snapshot(&expanded), &expanded, request(1), NOW)
            .unwrap()
            .unwrap();
        assert_eq!(next.slot, 120);
        assert_eq!(next.character.state().unwrap()["avatar_expansion_stage"], 1);
        assert_eq!(next.character.state().unwrap()["cera"], 0);
        let mut malformed = expanded.clone();
        state["avatar_expansion_stage"] = json!("bad");
        malformed.state_json = state.to_string();
        assert!(
            plan(&snapshot(&malformed), &malformed, request(1), NOW)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    #[ignore = "requires fresh dedicated loopback MySQL avatar-purchase test schema"]
    fn actual_isolated_avatar_payment_rolls_back_and_uses_current_owner() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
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
        let owner = "fixture-avatar-owner";
        let selected = row(1, owner, 0, 10_000, json!([]));
        let sibling = row(2, owner, 0, 10_000, json!([[0, 39032, 3, 0, 1, 0]]));
        let another = row(3, "fixture-other-owner", 0, 7777, json!([]));
        for (ordinal, role) in [&selected, &another].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)", params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [&selected, &sibling, &another].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",params!{"globals"=>json!({"AccountCera":{(owner):10000, "fixture-other-owner":7777}, "AccountFixedMaterials":{(owner):empty_material_view(), "fixture-other-owner":empty_material_view()}}).to_string()}).unwrap();
        let before = store.account_snapshot(owner).unwrap();
        let authority = RequestedRoster::from_physical(&before, &selected).unwrap();
        // A separate synthetic external document revision changes only the
        // hidden fixed-material credential, never its zero counts or role
        // bytes. The old view must not debit or disclose the account wallet.
        let mut changed_globals = before.globals.clone();
        changed_globals["AccountFixedMaterials"][owner]["Revision"] = json!(1);
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+1,globals_json=:globals WHERE singleton=1",
            params! {"globals"=>changed_globals.to_string()},
        )
        .unwrap();
        let revised = store.account_snapshot(owner).unwrap();
        assert_eq!(revised.characters, before.characters);
        assert_eq!(
            revised.globals["AccountFixedMaterials"][owner]["Counts"],
            before.globals["AccountFixedMaterials"][owner]["Counts"]
        );
        assert_eq!(
            revised.globals["AccountCera"],
            before.globals["AccountCera"]
        );
        let hidden_stale = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(hidden_stale.prepared.is_none());
        assert_eq!(hidden_stale.packets[1].body, wallet(0).body);
        let after_hidden = store.account_snapshot(owner).unwrap();
        assert_eq!(after_hidden.revision, revised.revision);
        assert_eq!(after_hidden.globals, revised.globals);
        assert_eq!(after_hidden.characters, revised.characters);
        // Renew this ordinary fixture from the actual new account snapshot;
        // no reset or replacement of durable balances/progress.
        let before = after_hidden;
        let authority = RequestedRoster::from_physical(&before, &selected).unwrap();
        let foreign_before = store.account_snapshot(&another.account_id).unwrap();
        let assert_unchanged = || {
            let after = store.account_snapshot(owner).unwrap();
            assert_eq!(after.revision, before.revision);
            assert_eq!(after.characters, before.characters);
            assert_eq!(after.globals, before.globals);
        };
        for (current_owner, phase) in [(false, "Town"), (true, "Dungeon")] {
            let denied = execute(
                &store,
                Some(&selected),
                Some(&authority),
                current_owner,
                phase,
                request(1),
                NOW,
            )
            .unwrap();
            assert!(denied.prepared.is_none());
            assert_eq!(denied.packets[1].body, wallet(0).body);
        }
        let mut stale_authority = authority.clone();
        stale_authority.row.state_json = "{}".to_owned();
        let denied = execute(
            &store,
            Some(&selected),
            Some(&stale_authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(denied.prepared.is_none());
        assert_eq!(denied.packets[1].body, wallet(0).body);
        assert_unchanged();
        sql.query_drop("CREATE TRIGGER avatar_purchase_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated avatar purchase fault'").unwrap();
        let failed = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        sql.query_drop("DROP TRIGGER avatar_purchase_fault")
            .unwrap();
        assert!(failed.prepared.is_none());
        assert_eq!(failed.packets.len(), 2);
        assert_unchanged();
        let result = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(result.publication_failure.is_none());
        let saved = result.prepared.unwrap();
        let after = store.account_snapshot(owner).unwrap();
        assert_eq!(after.characters, saved.snapshot.characters);
        assert_eq!(after.globals["AccountCera"][owner], 5500);
        assert_eq!(
            after.globals["AccountFixedMaterials"],
            before.globals["AccountFixedMaterials"]
        );
        assert_eq!(
            saved.character.state().unwrap()["avatar_inventory"],
            json!([[0, ITEM, PERIOD, NOW, 1, 1]])
        );
        assert_eq!(
            after
                .characters
                .iter()
                .find(|r| r.id == 2)
                .unwrap()
                .state()
                .unwrap()["avatar_inventory"],
            sibling.state().unwrap()["avatar_inventory"]
        );
        assert!(after.characters.iter().all(|r| cera(Some(r)) == 5500));
        let foreign_after = store.account_snapshot(&another.account_id).unwrap();
        assert_eq!(foreign_after.characters, foreign_before.characters);
        assert_eq!(
            foreign_after.globals["AccountCera"][&another.account_id],
            7777
        );
        let stale = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(stale.prepared.is_none());
        assert_eq!(stale.packets[1].body, wallet(0).body);
        assert_eq!(
            store.account_snapshot(owner).unwrap().characters,
            after.characters
        );
    }

    #[test]
    #[ignore = "fresh dedicated loopback MySQL permanent hats family test schema"]
    fn actual_isolated_permanent_hats_twelve_paid_family() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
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
        let owner = "fixture-hats-owner";
        let old_hats = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 39033, 3, NOW - 200, 1, 1]
        ]);
        // Existing synthetic paid wallet, all 12 ordinary goods paid at source cost.
        let selected = row(1, owner, 9, 54_000, old_hats.clone());
        let sibling = row(2, owner, 0, 54_000, json!([[0, 39032, 3, NOW - 300, 1, 0]]));
        let foreign = row(3, "fixture-hats-foreign", 9, 7777, json!([]));
        for (ordinal, role) in [&selected, &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [&selected, &sibling, &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owner):54000, "fixture-hats-foreign":7777},
                "AccountFixedMaterials":{(owner):empty_material_view(),"fixture-hats-foreign":empty_material_view()}}).to_string()}).unwrap();
        let initial = store.account_snapshot(owner).unwrap();
        let initial_auth = RequestedRoster::from_physical(&initial, &selected).unwrap();
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        let mut current = selected.clone();
        let mut balance = 54_000_i64;
        let mut expected_hats = old_hats.as_array().unwrap().clone();
        let fixture = source_fixture();
        for (index, entry) in fixture["family"].as_array().unwrap().iter().enumerate() {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            let ability = (index % 5) as u8;
            let request = parse_request(&plain_body(product, ability)).unwrap();
            let before = store.account_snapshot(owner).unwrap();
            let authority = RequestedRoster::from_physical(&before, &current).unwrap();
            if index == 0 || index == 5 {
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    false,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                assert_eq!(denied.packets[1].body, wallet(0).body);
                let mut stale = authority.clone();
                stale.fixed_revision = Some(42);
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&stale),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[1].body, wallet(0).body);
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Dungeon",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[1].body, wallet(0).body);
                sql.query_drop("CREATE TRIGGER hat_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated permanent hat family fault'").unwrap();
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                sql.query_drop("DROP TRIGGER hat_family_fault").unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                let unchanged = store.account_snapshot(owner).unwrap();
                assert_eq!(unchanged.revision, before.revision);
                assert_eq!(unchanged.globals, before.globals);
                assert_eq!(unchanged.characters, before.characters);
            }

            let result = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(result.publication_failure.is_none());
            let saved = result.prepared.unwrap();
            balance -= COST;
            let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
            expected_hats.push(json!([slot, item, 3, NOW, 1, ability]));
            expected_hats.sort_by_key(|row| row[0].as_u64().unwrap());
            let mut expected_ack = [0_u8; 24];
            expected_ack[0] = 1;
            expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
            expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
            let mut expected_avatar = [0_u8; 168];
            expected_avatar[0] = 1;
            expected_avatar[1] = 1;
            expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
            expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
            expected_avatar[14] = ability;
            assert_eq!(
                result
                    .packets
                    .iter()
                    .map(|p| (p.class, p.opcode, p.compressed))
                    .collect::<Vec<_>>(),
                [(1, 64, false), (0, 916, false), (0, 53, false)]
            );
            assert_eq!(result.packets[0].body, expected_ack);
            assert_eq!(result.packets[1].body, expected_avatar);
            assert_eq!(result.packets[2].body, wallet(balance).body);
            assert_eq!(
                saved.character.state().unwrap()["avatar_inventory"],
                json!(expected_hats)
            );
            assert_eq!(saved.character.state().unwrap()["cera"], balance);
            let after = store.account_snapshot(owner).unwrap();
            assert_eq!(after.revision, before.revision + 1);
            assert_eq!(after.characters, saved.snapshot.characters);
            assert_eq!(after.globals["AccountCera"][owner], balance);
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
            let sibling_after = after.characters.iter().find(|r| r.id == 2).unwrap();
            assert_eq!(
                sibling_after.state().unwrap()["avatar_inventory"],
                sibling.state().unwrap()["avatar_inventory"]
            );
            current = saved.character;
        }
        assert_eq!(balance, 0);
        let reloaded = store.account_snapshot(owner).unwrap();
        assert_eq!(
            reloaded.characters.iter().find(|r| r.id == 1),
            Some(&current)
        );
        assert_eq!(
            current.state().unwrap()["avatar_inventory"]
                .as_array()
                .unwrap()
                .len(),
            14
        );
        let request = parse_request(&plain_body(PRODUCT, 0)).unwrap();
        let stale = execute(
            &store,
            Some(&selected),
            Some(&initial_auth),
            true,
            "Town",
            request,
            NOW,
        )
        .unwrap();
        assert!(stale.prepared.is_none());
        assert_eq!(stale.packets[1].body, wallet(0).body);
        let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
        let insufficient = execute(
            &store,
            Some(&current),
            Some(&authority),
            true,
            "Town",
            request,
            NOW,
        )
        .unwrap();
        assert!(insufficient.prepared.is_none());
        assert_eq!(insufficient.packets[0].body[1], 11);
        let unchanged = store.account_snapshot(owner).unwrap();
        assert_eq!(unchanged.revision, reloaded.revision);
        assert_eq!(unchanged.globals, reloaded.globals);
        assert_eq!(unchanged.characters, reloaded.characters);
        let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
        assert_eq!(foreign_after.characters, foreign_before.characters);
        assert_eq!(
            foreign_after.globals["AccountCera"]["fixture-hats-foreign"],
            7777
        );
    }
}
