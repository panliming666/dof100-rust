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
    println!(
        "LOCAL_GOLD_TRADE_MYSQL_PASS atomic_commit=true rollback=true persistent_receipt=true reloaded=true stale_revision_rejected=true"
    );
}
