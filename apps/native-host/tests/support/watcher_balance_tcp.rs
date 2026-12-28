//! Ordinary current-owner C4 with existing synthetic migrated balances.
//! Fixture installation is not a gameplay acquisition or qualification.
use super::{Clock, fence, host, join_slot, op, synthetic_fixture};
use dof100_domain::{
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_level_progression::experience_for_level,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore},
    town_entry::{EntryPacket, validate_ordinary_entry_character},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicU64};

fn snapshot(store: &NativeMysqlStore, owner: &str) -> NativeAccountSnapshot {
    store.account_snapshot(owner).unwrap()
}
fn character(snapshot: &NativeAccountSnapshot, id: u16) -> &CharacterRecord {
    snapshot.characters.iter().find(|row| row.id == id).unwrap()
}
fn balance(row: &CharacterRecord) -> Option<Value> {
    row.state().unwrap().get("watcher_gauge").cloned()
}
fn set_fixture(store: &NativeMysqlStore, owner: &str, id: u16, gauge: Option<Value>) {
    let before = snapshot(store, owner);
    let mut row = character(&before, id).clone();
    let mut state = row.state().unwrap();
    if let Some(gauge) = gauge {
        state["watcher_gauge"] = gauge;
    } else {
        state.as_object_mut().unwrap().remove("watcher_gauge");
    }
    row.state_json = state.to_string();
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
}
fn verify_assets(before: &CharacterRecord, after: &CharacterRecord) {
    assert_eq!(before.id, after.id);
    assert_eq!(before.account_id, after.account_id);
    let a = before.state().unwrap();
    let b = after.state().unwrap();
    for key in [
        "watcher_gauge",
        "inventory",
        "equipment",
        "avatar_inventory",
        "pet_inventory",
        "talisman_inventory",
        "medal_inventory",
        "jade_inventory",
        "miang_compasses",
        "gold",
        "cera",
        "watcher_box_ready",
        "watcher_pursuit",
        "watcher_visit",
    ] {
        assert_eq!(a.get(key), b.get(key), "existing state preserved");
    }
}
fn observe(entry: &[Vec<u8>], selected_id: u16, expected: i32) {
    let acknowledgments: Vec<_> = entry.iter().filter(|f| f[0] == 1 && op(f) == 4).collect();
    assert_eq!(acknowledgments.len(), 1);
    let ack = acknowledgments[0];
    assert_eq!(ack[16], 1);
    assert_eq!(
        u16::from_le_bytes(ack[25..27].try_into().unwrap()),
        selected_id
    );
    let views: Vec<_> = entry
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 0 && op(f) == 2086)
        .collect();
    assert_eq!(views.len(), 1, "one own balance notification");
    let (at, view) = views[0];
    assert!(at > 0 && at + 1 < entry.len());
    assert_eq!((entry[at - 1][0], op(&entry[at - 1])), (0, 715));
    assert_eq!((entry[at + 1][0], op(&entry[at + 1])), (1, 897));
    assert_eq!(view[16..], expected.to_le_bytes(), "exact source balance");
}

fn observe_store(packets: &[EntryPacket], expected: i32) {
    let views: Vec<_> = packets
        .iter()
        .enumerate()
        .filter(|(_, p)| (p.class, p.opcode) == (0, 2086))
        .collect();
    assert_eq!(
        views.len(),
        1,
        "one direct ordinary store balance notification"
    );
    let (at, packet) = views[0];
    assert!(at > 0 && at + 1 < packets.len());
    assert_eq!((packets[at - 1].class, packets[at - 1].opcode), (0, 715));
    assert_eq!((packets[at + 1].class, packets[at + 1].opcode), (1, 897));
    assert_eq!(packet.body, expected.to_le_bytes(), "exact source balance");
}

#[test]
#[ignore = "actual legitimate C4 with immutable synthetic migrated existing balance, isolated SQL only"]
fn native_watcher_balance_readonly() {
    let db = std::env::var("CN100_WATCHER_RUST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("watcher_balance_rs_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let fixture_id = std::env::var("CN100_WATCHER_FIXTURE_ID").expect("ephemeral fixture identity");
    assert!(fixture_id.len() == 12 && fixture_id.bytes().all(|b| b.is_ascii_hexdigit()));
    let owner = format!("watcher_{fixture_id}");
    let source_path =
        std::env::var_os("CN100_WATCHER_SOURCE_FIXTURE").expect("fixed source getter");
    assert!(std::fs::metadata(&source_path).unwrap().len() < 8192);
    let source: Value = serde_json::from_slice(&std::fs::read(source_path).unwrap()).unwrap();
    assert_eq!(source["Format"], 1);
    assert_eq!(source["Source"], "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    assert_eq!(source["Values"].as_object().unwrap().len(), 14);
    let expect = |name: &str| i32::try_from(source["Values"][name].as_i64().unwrap()).unwrap();
    assert_eq!(
        (
            expect("absent"),
            expect("null"),
            expect("zero"),
            expect("one"),
            expect("max"),
            expect("other")
        ),
        (0, 0, 0, 1, 300_000, 123_456)
    );
    let user = std::env::var("CN100_WATCHER_DB_USER").unwrap();
    let password = std::env::var("CN100_WATCHER_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_WATCHER_DB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let config = NativeMysqlConfig::local(
        (std::net::Ipv4Addr::LOCALHOST, port).into(),
        &db,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    assert_eq!(
        registration
            .register(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":synthetic_fixture::login_secret()})
                )
                .unwrap(),
                seconds
            )
            .unwrap()
            .status,
        200
    );
    let mut ids = Vec::new();
    for suffix in ["A", "B"] {
        let label = format!("W{}{suffix}", &fixture_id[..8]);
        let name = NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            &label,
        )
        .unwrap();
        let mut row = store
            .create_character(&owner, &name, 0, 0, 50, seconds)
            .unwrap()
            .unwrap();
        ids.push(row.id);
        // This is a synthetic existing legal migration row, never a gameplay award.
        row.level = 100;
        let mut state = row.state().unwrap();
        state["level"] = json!(100);
        state["exp"] = json!(experience_for_level(100).unwrap());
        state["tutorial_finished"] = json!(true);
        row.state_json = state.to_string();
        let before = snapshot(&store, &owner);
        store
            .save_native_character_no_cera_delta_stage(&before, &row)
            .unwrap();
    }
    let (a, b) = (ids[0], ids[1]);
    set_fixture(&store, &owner, b, Some(json!(123_456)));
    let account = snapshot(&store, &owner).account;
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(port)
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password))
            .prefer_socket(false),
    )
    .unwrap();
    let mut views = 0;
    let mut store_views = 0;
    for (gauge, expected) in [
        (None, expect("absent")),
        (Some(Value::Null), expect("null")),
        (Some(json!(0)), expect("zero")),
        (Some(json!(1)), expect("one")),
        (Some(json!(300_000)), expect("max")),
    ] {
        set_fixture(&store, &owner, a, gauge.clone());
        let before = snapshot(&store, &owner);
        assert_eq!(balance(character(&before, a)), gauge);
        assert_eq!(balance(character(&before, b)), Some(json!(123_456)));
        assert!(validate_ordinary_entry_character(character(&before, a)).is_ok());
        // Verify the actual persisted PascalCase StateJson field and the
        // independently stored positive sibling value before applying SQL guards.
        let state_rows: u64 = sql.query_first("SELECT COUNT(*) FROM cn100_characters WHERE JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.StateJson'))='STRING'").unwrap().unwrap();
        assert_eq!(state_rows, 2);
        let positive_sibling: u64 = sql.query_first("SELECT COUNT(*) FROM cn100_characters WHERE JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.StateJson')),'$.watcher_gauge')=123456").unwrap().unwrap();
        assert_eq!(positive_sibling, 1);
        // Permit ordinary selection bookkeeping, forbid any physical balance update.
        sql.query_drop("CREATE TRIGGER synthetic_watcher_readonly BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NOT (JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.watcher_gauge') <=> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.watcher_gauge')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated display changed balance'; END IF; END").unwrap();
        for _ in 0..2 {
            let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
            let (mut stream, mut seq, entry) =
                join_slot(addr, store.clone(), pending, &account, now, 0, &fixture_id);
            observe(&entry, a, expected);
            let _ = fence(&mut stream, &mut seq);
            drop(stream);
            game.stop();
            let after = snapshot(&store, &owner);
            verify_assets(character(&before, a), character(&after, a));
            assert_eq!(character(&before, b), character(&after, b));
            views += 1;
        }
        if expected == expect("max") {
            let before_b = snapshot(&store, &owner);
            let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
            let (mut stream, mut seq, entry) =
                join_slot(addr, store.clone(), pending, &account, now, 1, &fixture_id);
            observe(&entry, b, expect("other"));
            let _ = fence(&mut stream, &mut seq);
            drop(stream);
            game.stop();
            let after_b = snapshot(&store, &owner);
            verify_assets(character(&before_b, b), character(&after_b, b));
            assert_eq!(character(&before_b, a), character(&after_b, a));
            views += 1;
            // Existing store fallback's public ordinary entry operation, from
            // each freshly read own physical row after the real TCP sessions
            // have stopped. No forced fallback, stale roster or phase changes.
            for (id, sibling, expected) in [(a, b, expect("max")), (b, a, expect("other"))] {
                let before_store = snapshot(&store, &owner);
                let selected = character(&before_store, id);
                let ready = store
                    .prepare_ordinary_town_entry(selected, seconds, true, true)
                    .unwrap();
                assert_eq!(ready.character.id, id);
                assert_eq!(ready.character.account_id, owner);
                observe_store(&ready.packets, expected);
                let after_store = snapshot(&store, &owner);
                verify_assets(selected, character(&after_store, id));
                assert_eq!(
                    character(&before_store, sibling),
                    character(&after_store, sibling)
                );
                store_views += 1;
            }
        }
        sql.query_drop("DROP TRIGGER synthetic_watcher_readonly")
            .unwrap();
    }
    let row = character(&snapshot(&store, &owner), a).clone();
    let mut rejected = 0;
    for (name, value) in [
        ("negative", json!(-1)),
        ("above", json!(300_001)),
        ("overflow", json!(2_147_483_648i64)),
        ("fraction", json!(1.5)),
        ("string", json!("1")),
        ("boolean", json!(true)),
        ("array", json!([])),
        ("object", json!({})),
    ] {
        assert_eq!(expect(name), -1);
        let mut invalid = row.clone();
        let mut state = row.state().unwrap();
        state["watcher_gauge"] = value;
        invalid.state_json = state.to_string();
        assert!(validate_ordinary_entry_character(&invalid).is_err());
        rejected += 1;
    }
    assert_eq!((views, store_views, rejected), (11, 2, 8));
    println!(
        "NATIVE_WATCHER_BALANCE_READONLY_PASS views=11 direct_store_views=2 malformed=8 sibling_selected=true order=exact physical_balance_writes=zero relogin=true"
    );
}
