use dof100_domain::{
    TradeError, TradePhase,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
};
use dof100_native_host::{
    auth::hash_csharp_password,
    store::{
        AccountRepository, CharacterRecord, LocalGoldTrade, LocalTradeActor, LocalTradeError,
        NativeMysqlConfig, NativeMysqlStore, StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn stored(store: &NativeMysqlStore, actor: &LocalTradeActor) -> CharacterRecord {
    store
        .characters(&actor.account_id)
        .unwrap()
        .into_iter()
        .find(|r| r.id == actor.character_id)
        .unwrap()
}
fn gold(row: &CharacterRecord) -> u64 {
    row.state().unwrap()["gold"].as_u64().unwrap()
}
fn seed_role(sql: &mut Conn, row: &CharacterRecord, amount: u64) {
    let mut row = row.clone();
    let mut state = row.state().unwrap();
    state["gold"] = json!(amount);
    state["local_trade_test_unrelated"] = json!({"untouched":[1,2,3]});
    row.state_json = state.to_string();
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
        params! {"row"=>serde_json::to_string(&row).unwrap(),"id"=>row.id},
    )
    .unwrap();
}
fn ready(
    store: &NativeMysqlStore,
    a: &LocalTradeActor,
    b: &LocalTradeActor,
    now: u64,
) -> LocalGoldTrade {
    let mut trade = LocalGoldTrade::invite(a.clone(), b.clone(), now, 1000).unwrap();
    trade.answer(b, true, now + 1).unwrap();
    trade.offer_gold(store, a, 0, 30).unwrap();
    trade.offer_gold(store, b, 1, 5).unwrap();
    trade.lock(store, a, 2).unwrap();
    trade.lock(store, b, 2).unwrap();
    trade.confirm(a, 2).unwrap();
    trade.confirm(b, 2).unwrap();
    trade
}
fn seed_material(sql: &mut Conn, row: &CharacterRecord, stacks: Vec<Value>, restricted: bool) {
    let mut row = row.clone();
    let mut state = row.state().unwrap();
    let bag = state["inventory"].as_array_mut().unwrap();
    bag.retain(|r| {
        !r[0]
            .as_i64()
            .is_some_and(|slot| (121..=176).contains(&slot))
    });
    bag.extend(stacks);
    if restricted {
        state["inventory_locks"] = json!({"122":true});
        state["adventure_item_expiry"] = json!({"123":[3030,1798400000]});
    }
    row.state_json = state.to_string();
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
        params! {"row"=>serde_json::to_string(&row).unwrap(),"id"=>row.id},
    )
    .unwrap();
}
fn ready_material(
    store: &NativeMysqlStore,
    a: &LocalTradeActor,
    b: &LocalTradeActor,
    now: u64,
    amounts: [u64; 2],
) -> LocalGoldTrade {
    let mut trade = LocalGoldTrade::invite_material(a.clone(), b.clone(), now, 1000).unwrap();
    trade.answer(b, true, now + 1).unwrap();
    trade.offer_material(store, a, 0, 5, amounts[0]).unwrap();
    trade.offer_material(store, b, 1, 0, amounts[1]).unwrap();
    trade.lock(store, a, 2).unwrap();
    trade.lock(store, b, 2).unwrap();
    trade.confirm(a, 2).unwrap();
    trade.confirm(b, 2).unwrap();
    trade
}
#[test]
#[ignore = "loopback isolated MySQL; GitHub Actions only"]
fn local_gold_trade_mysql_atomicity_and_receipt() {
    let db = std::env::var("RUST_LOCAL_TRADE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_local_trade_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_LOCAL_TRADE_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    let now = 1_798_300_000i64;
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let mut actors = Vec::new();
    for (account, name) in [("local_gold_a", "本地甲"), ("local_gold_b", "本地乙")] {
        assert!(
            store
                .create_account(
                    account,
                    &hash_csharp_password("test-only-password").unwrap(),
                    now
                )
                .unwrap()
        );
        let name = NativeEncodedRoleName::from_decoded(profile, name).unwrap();
        let role = store
            .create_character(account, &name, 0, 0, 50, now)
            .unwrap()
            .unwrap();
        actors.push(LocalTradeActor {
            account_id: account.into(),
            character_id: role.id,
            session_generation: 1,
        });
    }
    let a = &actors[0];
    let b = &actors[1];
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password.clone())),
    )
    .unwrap();
    seed_role(&mut sql, &stored(&store, a), 100);
    seed_role(&mut sql, &stored(&store, b), 10);
    let baseline = [stored(&store, a), stored(&store, b)];
    let mut trade = ready(&store, a, b, now as u64);
    let rev = store.world_revision().unwrap();
    let mut new_session = b.clone();
    new_session.session_generation = 2;
    assert_eq!(
        trade.commit(&store, 2, [a, &new_session]),
        Err(LocalTradeError::Trade(TradeError::InvalidParty))
    );
    assert_eq!(store.world_revision().unwrap(), rev);
    assert_eq!([stored(&store, a), stored(&store, b)], baseline);
    // Fault-inject an ordinary second-row write failure in this fresh test schema.
    sql.query_drop(format!("CREATE TRIGGER local_trade_test_fail BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='test failure'; END IF; END",b.character_id)).unwrap();
    assert_eq!(
        trade.commit(&store, 2, [a, b]),
        Err(LocalTradeError::Store(StoreError::Unavailable))
    );
    assert_eq!(store.world_revision().unwrap(), rev);
    assert_eq!([stored(&store, a), stored(&store, b)], baseline);
    let failed_receipts: u64 = sql
        .exec_first(
            "SELECT COUNT(*) FROM cn100_documents WHERE document_key=:id",
            params! {"id"=>trade.id()},
        )
        .unwrap()
        .unwrap();
    assert_eq!(failed_receipts, 0);
    sql.query_drop("DROP TRIGGER local_trade_test_fail")
        .unwrap();
    let receipt = trade.commit(&store, 2, [a, b]).unwrap();
    assert_eq!(receipt.world_revision, rev + 1);
    assert_eq!(trade.phase(), TradePhase::Committed);
    assert_eq!(
        [gold(&receipt.characters[0]), gold(&receipt.characters[1])],
        [75, 35]
    );
    assert_eq!([stored(&store, a), stored(&store, b)], receipt.characters);
    for (i, prior) in baseline.iter().enumerate() {
        let mut expected = prior.state().unwrap();
        expected["gold"] = json!([75, 35][i]);
        assert_eq!(receipt.characters[i].state().unwrap(), expected);
    }
    let persisted: Value = serde_json::from_str(
        &sql.exec_first::<String, _, _>(
            "SELECT payload FROM cn100_documents WHERE document_key=:id",
            params! {"id"=>&receipt.id},
        )
        .unwrap()
        .unwrap(),
    )
    .unwrap();
    assert_eq!(persisted["AfterRevision"], json!(rev + 1));
    let after = NativeMysqlStore::open(config()).unwrap();
    assert_eq!(
        [gold(&stored(&after, a)), gold(&stored(&after, b))],
        [75, 35]
    );
    assert_eq!(
        trade.commit(&after, 2, [a, b]),
        Err(LocalTradeError::Trade(TradeError::WrongPhase))
    );
    assert_eq!(after.world_revision().unwrap(), rev + 1);
    let mut stale = ready(&after, a, b, now as u64 + 40);
    assert!(
        after
            .create_account(
                "local_gold_unrelated",
                &hash_csharp_password("test-only-password").unwrap(),
                now
            )
            .unwrap()
    );
    assert_eq!(
        stale.commit(&after, 2, [a, b]),
        Err(LocalTradeError::Trade(TradeError::StaleRevision))
    );
    assert_eq!(
        [gold(&stored(&after, a)), gold(&stored(&after, b))],
        [75, 35]
    );
    // The adjacent material-mode tests intentionally use the same fresh
    // isolated schema and current participants, but independently seed only
    // physical ordinary material stock before opening the next invitation.
    seed_material(
        &mut sql,
        &stored(&after, a),
        vec![
            json!([121, 3030, 20]),
            json!([122, 3030, 7]),
            json!([123, 3030, 5]),
            json!([124, 3027, 11]),
        ],
        true,
    );
    seed_material(
        &mut sql,
        &stored(&after, b),
        vec![json!([121, 3030, 4])],
        false,
    );
    let baseline = [stored(&after, a), stored(&after, b)];
    let rev = after.world_revision().unwrap();
    let mut not_authorized =
        LocalGoldTrade::invite_material(a.clone(), b.clone(), now as u64 + 80, 1000).unwrap();
    not_authorized.answer(b, true, now as u64 + 81).unwrap();
    assert_eq!(
        not_authorized.offer_material(&after, a, 0, 0, 21),
        Err(LocalTradeError::Trade(TradeError::InvalidOffer))
    );
    assert_eq!(not_authorized.generation(), 0);
    let mut forged = a.clone();
    forged.account_id = b.account_id.clone();
    assert_eq!(
        not_authorized.offer_material(&after, &forged, 0, 0, 1),
        Err(LocalTradeError::Trade(TradeError::InvalidParty))
    );
    not_authorized.cancel(a).unwrap();
    let mut material = ready_material(&after, a, b, now as u64 + 100, [15, 3]);
    assert_eq!(
        material.commit(&after, 2, [a, &new_session]),
        Err(LocalTradeError::Trade(TradeError::InvalidParty))
    );
    assert_eq!(after.world_revision().unwrap(), rev);
    sql.query_drop(format!("CREATE TRIGGER local_trade_test_fail BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='test failure'; END IF; END",b.character_id)).unwrap();
    assert_eq!(
        material.commit(&after, 2, [a, b]),
        Err(LocalTradeError::Store(StoreError::Unavailable))
    );
    assert_eq!([stored(&after, a), stored(&after, b)], baseline);
    assert_eq!(after.world_revision().unwrap(), rev);
    let receipts: u64 = sql
        .exec_first(
            "SELECT COUNT(*) FROM cn100_documents WHERE document_key=:id",
            params! {"id"=>material.id()},
        )
        .unwrap()
        .unwrap();
    assert_eq!(receipts, 0);
    sql.query_drop("DROP TRIGGER local_trade_test_fail")
        .unwrap();
    let receipt = material.commit(&after, 2, [a, b]).unwrap();
    assert_eq!(receipt.world_revision, rev + 1);
    for (i, prior) in baseline.iter().enumerate() {
        let mut expected = prior.state().unwrap();
        expected["gold"] = json!([70, 40][i]);
        let stack = expected["inventory"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r[0] == 121)
            .unwrap();
        stack[2] = json!([8, 16][i]);
        assert_eq!(receipt.characters[i].state().unwrap(), expected);
    }
    let saved: Value = serde_json::from_str(
        &sql.exec_first::<String, _, _>(
            "SELECT payload FROM cn100_documents WHERE document_key=:id",
            params! {"id"=>&receipt.id},
        )
        .unwrap()
        .unwrap(),
    )
    .unwrap();
    assert_eq!(saved["Kind"], "local-material-trade");
    assert_eq!(saved["MaterialOutgoing"], json!([15, 3]));
    let reopened = NativeMysqlStore::open(config()).unwrap();
    assert_eq!(
        [stored(&reopened, a), stored(&reopened, b)],
        receipt.characters
    );
    assert_eq!(
        material.commit(&reopened, 2, [a, b]),
        Err(LocalTradeError::Trade(TradeError::WrongPhase))
    );
    // Full destination tab: all occupied by other stock. Do not credit gold
    // or remove either owner's property when the physical placement fails.
    seed_material(
        &mut sql,
        &stored(&reopened, b),
        (121..=152).map(|slot| json!([slot, 3027, 10])).collect(),
        false,
    );
    let full = [stored(&reopened, a), stored(&reopened, b)];
    let rev = reopened.world_revision().unwrap();
    let mut denied = ready_material(&reopened, a, b, now as u64 + 140, [1, 0]);
    assert_eq!(
        denied.commit(&reopened, 2, [a, b]),
        Err(LocalTradeError::Store(StoreError::InvalidRecord))
    );
    assert_eq!([stored(&reopened, a), stored(&reopened, b)], full);
    assert_eq!(reopened.world_revision().unwrap(), rev);
    // A current role changing outside the previously locked snapshot still
    // invalidates the offer, even when the test fixture leaves the revision alone.
    let mut stale_material = ready_material(&reopened, a, b, now as u64 + 180, [8, 0]);
    seed_material(
        &mut sql,
        &stored(&reopened, b),
        vec![json!([121, 3027, 10])],
        false,
    );
    let fresh = [stored(&reopened, a), stored(&reopened, b)];
    assert_eq!(
        stale_material.commit(&reopened, 2, [a, b]),
        Err(LocalTradeError::Trade(TradeError::StaleRevision))
    );
    assert_eq!([stored(&reopened, a), stored(&reopened, b)], fresh);
    let mut whole = ready_material(&reopened, a, b, now as u64 + 220, [8, 0]);
    let receipt = whole.commit(&reopened, 2, [a, b]).unwrap();
    for (i, prior) in fresh.iter().enumerate() {
        let mut expected = prior.state().unwrap();
        expected["gold"] = json!([65, 45][i]);
        let bag = expected["inventory"].as_array_mut().unwrap();
        if i == 0 {
            bag.retain(|r| r[0] != 121);
        } else {
            bag.push(json!([122, 3030, 8]));
        }
        assert_eq!(receipt.characters[i].state().unwrap(), expected);
    }
    assert_eq!(
        [stored(&reopened, a), stored(&reopened, b)],
        receipt.characters
    );
    println!(
        "LOCAL_MATERIAL_TRADE_MYSQL_PASS conservation=true bound_state_preserved=true capacity_rejected=true atomic_rollback=true durable_receipt=true whole_stack=true stale_snapshot=true"
    );
    println!(
        "LOCAL_GOLD_TRADE_MYSQL_PASS atomic_commit=true rollback=true persistent_receipt=true reloaded=true stale_revision_rejected=true"
    );
}
