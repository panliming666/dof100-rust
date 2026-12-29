//! Ordinary confirmed role removal against a fresh, isolated synthetic world.
use super::game_weekly_roster_proof::{Clock, barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::io::Read;

fn confirmation(id: u16, name: &str) -> Vec<u8> {
    let mut body = id.to_le_bytes().to_vec();
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name.as_bytes());
    body
}
fn removal(stream: &mut TcpStream, seq: &mut u16, body: &[u8], success: Option<u16>, roster: bool) {
    request(stream, seq, 6, body);
    let frames = barrier(stream, seq);
    let expected = if let Some(id) = success {
        [&[1][..], &id.to_le_bytes()].concat()
    } else {
        vec![0, 20, 0]
    };
    let ack = frames.iter().position(|f| f[..3] == [1, 6, 0]).unwrap();
    assert_eq!(frames[ack][16..], expected);
    assert_eq!(frames.iter().any(|f| f[..3] == [0, 2, 0]), roster);
    if roster {
        assert!(frames.iter().position(|f| f[..3] == [0, 2, 0]).unwrap() > ack)
    }
}
#[test]
#[ignore = "fresh loopback MySQL, normal auth, exclusively synthetic roles"]
fn native_role_delete_tcp() {
    let db = std::env::var("RUST_ROLE_DELETE_TCP_DATABASE").unwrap();
    let isolated_user = std::env::var("RUST_ROLE_DELETE_SQL_USER").ok();
    assert!(
        db.strip_prefix("dnf100_role_delete_tcp_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            || isolated_user.as_ref().is_some_and(|user| user
                .strip_prefix("cn100_audit_")
                .is_some_and(|suffix| suffix.len() == 12
                    && suffix
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
                && db
                    .strip_prefix("dnf100_golden_rust_")
                    .is_some_and(|s| !s.is_empty()
                        && s.len() <= 23
                        && s.bytes().all(|b| b.is_ascii_digit())))
    );
    let user = isolated_user.as_deref().unwrap_or("cn100_audit");
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            user,
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let owner = "weekly_roster_owner";
    let foreign = "delete_synthetic_foreign";
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    for account in [owner, foreign] {
        assert_eq!(
            auth.register(
                &serde_json::to_vec(&json!({"account":account,"password":"economy-test-only"}))
                    .unwrap(),
                seconds
            )
            .unwrap()
            .status,
            200
        );
    }
    let name = |value: &str| {
        NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            value,
        )
        .unwrap()
    };
    let make = |account: &str, label: &str| {
        store
            .create_character(account, &name(label), 0, 0, 50, seconds)
            .unwrap()
            .unwrap()
    };
    let first = make(owner, "KeepA");
    let mut target = make(owner, "DeleteB");
    let blocked = make(owner, "KeepC");
    let other = make(foreign, "OtherD");
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some(user))
            .pass(Some(password.clone())),
    )
    .unwrap();
    let mut raw = target.state().unwrap();
    raw["exp"] = json!(1234);
    raw["completed_quests"] = json!([9758, 8892, 17000]);
    target.state_json = raw.to_string();
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:raw WHERE character_id=:id",
        params! {"raw"=>serde_json::to_string(&target).unwrap(),"id"=>target.id},
    )
    .unwrap();
    let mut globals = store.account_snapshot(owner).unwrap().globals;
    globals["Guilds"] = json!({"Serial":0,"Groups":{},"People":{(blocked.id.to_string()):{"Guild":1},(target.id.to_string()):{"Guild":0}},"Applications":{"1":{"Character":target.id}},"EnvelopeAccounts":{}});
    globals["NativeOptions"] = json!({(owner):{"Characters":{(target.id.to_string()):{"Values":""},(first.id.to_string()):{"Values":""}}}});
    sql.exec_drop(
        "UPDATE cn100_world SET globals_json=:raw WHERE singleton=1",
        params! {"raw"=>globals.to_string()},
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20184,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccdeda01", now);
    let unchanged = store.account_snapshot(owner).unwrap();
    removal(&mut stream, &mut seq, &[0], None, false);
    removal(
        &mut stream,
        &mut seq,
        &confirmation(target.id, "wrong"),
        None,
        true,
    );
    removal(
        &mut stream,
        &mut seq,
        &confirmation(other.id, &other.name),
        None,
        true,
    );
    removal(
        &mut stream,
        &mut seq,
        &confirmation(blocked.id, &blocked.name),
        None,
        true,
    );
    assert_eq!(
        store.account_snapshot(owner).unwrap().characters,
        unchanged.characters
    );
    assert_eq!(
        store.account_snapshot(owner).unwrap().revision,
        unchanged.revision
    );
    sql.query_drop("CREATE TRIGGER role_delete_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback proof'").unwrap();
    let body = confirmation(target.id, &target.name);
    // Actual fd72 HandleAsync evidence: SaveRosterRemoval propagates the
    // failed world save, so no ACK/roster is sent before the socket closes.
    request(&mut stream, &mut seq, 6, &body);
    let mut byte = [0u8];
    match stream.read(&mut byte) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
            ) => {}
        other => panic!("original deletion SQL close has no response prefix: {other:?}"),
    }
    assert_eq!(
        store.account_snapshot(owner).unwrap().characters,
        unchanged.characters
    );
    assert_eq!(
        store.account_snapshot(owner).unwrap().globals,
        unchanged.globals
    );
    sql.query_drop("DROP TRIGGER role_delete_fault").unwrap();
    drop(stream);
    let joined = join(addr, store.clone(), pending.clone(), "aabbccdeda03", now);
    stream = joined.0;
    seq = joined.1;
    let before_retry = store.account_snapshot(owner).unwrap();
    assert_eq!(before_retry.characters, unchanged.characters);
    assert_eq!(before_retry.globals, unchanged.globals);
    assert_eq!(
        before_retry.revision, unchanged.revision,
        "normal authentication/ordinary roster reconnect is read-only"
    );
    removal(&mut stream, &mut seq, &body, Some(target.id), true);
    let removed = store.account_snapshot(owner).unwrap();
    assert_eq!(removed.revision, before_retry.revision + 1);
    assert_eq!(removed.characters, vec![first.clone(), blocked.clone()]);
    assert_eq!(removed.globals["AdventureAccounts"][owner]["Retired"], 1234);
    assert_eq!(removed.globals["AdventureAccounts"][owner]["TreeQuests"], 1);
    assert_eq!(removed.globals["AdventureAccounts"][owner]["NeoQuests"], 2);
    assert_eq!(
        removed.globals["AdventureAccounts"][owner]["SanctuaryQuests"],
        1
    );
    assert_eq!(
        removed.globals["NativeOptions"][owner]["Characters"],
        json!({(first.id.to_string()):{"Values":""}})
    );
    assert_eq!(removed.globals["Guilds"]["Applications"], json!({}));
    removal(&mut stream, &mut seq, &body, None, true);
    assert_eq!(
        store.account_snapshot(owner).unwrap().revision,
        removed.revision
    );
    assert_eq!(store.characters(foreign).unwrap(), vec![other]);
    // The current role is never an offline removal target.
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let frames = barrier(&mut stream, &mut seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    removal(
        &mut stream,
        &mut seq,
        &confirmation(first.id, &first.name),
        None,
        true,
    );
    drop(stream);
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let (mut stream, mut seq) = join(addr, reopened.clone(), pending, "aabbccdeda02", now);
    removal(&mut stream, &mut seq, &body, None, true);
    assert_eq!(
        reopened
            .characters(owner)
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        vec![first.id, blocked.id]
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_ROLE_DELETE_TCP_PASS authenticated=true exact-identity=true guild=true rollback=true replay=true selected-guard=true reopen=true"
    );
    println!("NATIVE_ROLE_DELETE_SQL_CLOSE_PASS noAck=true reconnect=true fullRollback=true");
}
