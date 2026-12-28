//! Local-only deterministic costume exchange using the previously approved
//! ordinary synthetic session helper. The database and test role are disposable.
use super::super::super::{drain_to_idle, join, opcode, request, synthetic_fixture};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    store::{NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::json;
use std::sync::Arc;

const TOOL: u32 = 490706390;
const RESULT: u32 = 401550101;
fn snapshot(store: &NativeMysqlStore, owner: &str) -> NativeAccountSnapshot {
    let snapshot = store.account_snapshot(owner).unwrap();
    assert_eq!(snapshot.characters.len(), 1);
    snapshot
}
fn same(stage: &str, before: &NativeAccountSnapshot, after: &NativeAccountSnapshot) {
    if before.globals != after.globals {
        let mut changed = std::collections::BTreeSet::new();
        for map in [before.globals.as_object(), after.globals.as_object()]
            .into_iter()
            .flatten()
        {
            for key in map.keys() {
                if before.globals.get(key) != after.globals.get(key) {
                    let category = if key.len() <= 48
                        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        key.as_str()
                    } else {
                        "other"
                    };
                    changed.insert(category);
                }
            }
        }
        eprintln!(
            "ABSOLUTE_GLOBAL_MISMATCH stage={stage} keys={} revision_delta={}",
            changed.into_iter().collect::<Vec<_>>().join(","),
            after.revision.saturating_sub(before.revision)
        );
    }
    assert!(before.characters == after.characters);
    assert!(before.globals == after.globals);
    assert_eq!(before.revision, after.revision);
}
// The existing ordinary dispatcher can perform its own AdventureAccounts
// service-day login/challenge/Arad refresh after the first selected command.
// Settle this through the existing read-only query of this fixture's own
// already-held name, not through a costume form or another account lookup.
fn settle_existing_day(
    stream: &mut std::net::TcpStream,
    seq: &mut u16,
    store: &NativeMysqlStore,
    owner: &str,
    name: &NativeEncodedRoleName,
) -> NativeAccountSnapshot {
    let before = snapshot(store, owner);
    let mut body = (name.raw().len() as u32).to_le_bytes().to_vec();
    body.extend_from_slice(name.raw());
    request(stream, seq, 684, &body);
    let replies = drain_to_idle(stream);
    assert!(
        replies
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 684 && &f[16..] == [0, 1, 0])
    );
    let after = snapshot(store, owner);
    assert!(before.characters == after.characters);
    let mut old_other = before.globals.clone();
    let mut new_other = after.globals.clone();
    old_other
        .as_object_mut()
        .unwrap()
        .shift_remove("AdventureAccounts");
    new_other
        .as_object_mut()
        .unwrap()
        .shift_remove("AdventureAccounts");
    assert!(old_other == new_other);
    assert!((0..=3).contains(&after.revision.saturating_sub(before.revision)));
    // The second identical ordinary query must show the same-day settled
    // baseline, including exact world, role and revision equality.
    request(stream, seq, 684, &body);
    let replies = drain_to_idle(stream);
    assert!(
        replies
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 684 && &f[16..] == [0, 1, 0])
    );
    let settled = snapshot(store, owner);
    same("day_settled", &after, &settled);
    settled
}
fn form() -> [u8; 144] {
    let mut body = [0; 144];
    body[13..15].copy_from_slice(&65u16.to_le_bytes());
    body[16..20].copy_from_slice(&RESULT.to_le_bytes());
    body[20..22].copy_from_slice(&2u16.to_le_bytes());
    body[22..24].copy_from_slice(&4u16.to_le_bytes());
    for (index, (slot, item)) in [(3u16, 39022u32), (1, 39020), (4, 39023), (2, 39021)]
        .into_iter()
        .enumerate()
    {
        let offset = 24 + index * 6;
        body[offset..offset + 2].copy_from_slice(&slot.to_le_bytes());
        body[offset + 2..offset + 6].copy_from_slice(&item.to_le_bytes());
    }
    body
}
fn failure(frames: &[Vec<u8>]) -> bool {
    frames
        .iter()
        .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 1113 && &f[16..] == [0, 17, 0])
}
#[test]
#[ignore = "ordinary no-activity local deterministic exchange; disposable MySQL only"]
fn native_absolute_four_conserves_inputs_and_rollback() {
    let database = std::env::var("CN100_ABSOLUTE_FIXTURE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("absolute_fixture_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    );
    let username = std::env::var("CN100_ABSOLUTE_FIXTURE_DB_USER").unwrap();
    let password = std::env::var("CN100_ABSOLUTE_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_ABSOLUTE_FIXTURE_DB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let config = NativeMysqlConfig::local(
        (std::net::Ipv4Addr::LOCALHOST, port).into(),
        &database,
        &username,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    let owner = "craft_fixture_owner";
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    assert_eq!(
        registration
            .register(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":synthetic_fixture::login_secret()})
                )
                .unwrap(),
                seconds,
            )
            .unwrap()
            .status,
        200
    );
    let name = NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        "CraftA",
    )
    .unwrap();
    let mut role = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = role.state().unwrap();
    let mut bag = state["inventory"].as_array().cloned().unwrap_or_default();
    bag.retain(|item| item[0].as_u64() != Some(65));
    bag.push(json!([65, TOOL, 2]));
    state["inventory"] = json!(bag);
    state["avatar_inventory"] = json!([
        [1, 39020, 3, 0, 1, 0],
        [2, 39021, 3, 0, 1, 0],
        [3, 39022, 3, 0, 1, 0],
        [4, 39023, 3, 0, 1, 0],
        [5, 39024, 3, 0, 1, 4]
    ]);
    state["avatar_dyes"] = json!({
        "3":{"Item":39022,"Period":3,"Started":0,"Color":3},
        "5":{"Item":39024,"Period":3,"Started":0,"Color":4}
    });
    role.state_json = state.to_string();
    let before = snapshot(&store, owner);
    store
        .save_native_character_no_cera_delta_stage(&before, &role)
        .unwrap();

    let account = snapshot(&store, owner).account;
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "d00000000001", now);
    let baseline = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    let original = baseline.characters[0].state().unwrap();
    let mut open = [0; 10];
    open[..2].copy_from_slice(&65u16.to_le_bytes());
    open[6..10].copy_from_slice(&TOOL.to_le_bytes());
    request(&mut stream, &mut seq, 44, &open);
    let opened = drain_to_idle(&mut stream);
    assert!(
        opened
            .iter()
            .any(|f| f.len() > 16 && f[0] == 1 && opcode(f) == 44 && f[16] == 1)
    );
    same("open", &baseline, &snapshot(&store, owner));

    let mut eight = form();
    eight[22..24].copy_from_slice(&8u16.to_le_bytes());
    let mut wrong = form();
    wrong[16..20].copy_from_slice(&39020u32.to_le_bytes());
    let mut duplicate = form();
    duplicate[24..26].copy_from_slice(&1u16.to_le_bytes());
    for invalid in [eight, wrong, duplicate] {
        request(&mut stream, &mut seq, 1113, &invalid);
        assert!(failure(&drain_to_idle(&mut stream)));
        same("invalid", &baseline, &snapshot(&store, owner));
    }

    // This trigger is only on the one dynamically created isolated fixture
    // database. A failed ordinary row-save must not consume anything.
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(port)
            .db_name(Some(database))
            .user(Some(username))
            .pass(Some(password))
            .prefer_socket(false),
    )
    .unwrap();
    if let Err(error) = sql.query_drop("CREATE TRIGGER synthetic_absolute_reject BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'synthetic fixture rollback'") {
        if let mysql::Error::MySqlError(detail) = error {
            eprintln!("ABSOLUTE_TRIGGER_ERROR {}", detail.code);
        }
        panic!("isolated fixture trigger setup failed");
    }
    request(&mut stream, &mut seq, 1113, &form());
    assert!(failure(&drain_to_idle(&mut stream)));
    same("rollback", &baseline, &snapshot(&store, owner));
    sql.query_drop("DROP TRIGGER synthetic_absolute_reject")
        .unwrap();
    drop(sql);

    request(&mut stream, &mut seq, 1113, &form());
    let frames = drain_to_idle(&mut stream);
    let relevant: Vec<_> = frames
        .iter()
        .filter(|f| matches!(opcode(f), 1113 | 14))
        .collect();
    assert_eq!(relevant.len(), 6);
    let ack = &relevant[0][16..];
    assert_eq!(ack.len(), 55);
    assert_eq!(ack[0], 1);
    assert_eq!(ack[5..7], 3u16.to_le_bytes());
    assert_eq!(ack[7..11], RESULT.to_le_bytes());
    assert_eq!(ack[11..13], 2u16.to_le_bytes());
    assert_eq!(ack[15..23], [3, 0, 1, 0, 4, 0, 2, 0]);
    assert!(ack[23..].iter().all(|b| *b == 255));
    for (index, (slot, item)) in [(3u16, RESULT), (1, 0), (4, 0), (2, 0)]
        .into_iter()
        .enumerate()
    {
        let body = &relevant[index + 2][16..];
        assert_eq!(body[0], 1);
        assert_eq!(body[3..5], slot.to_le_bytes());
        assert_eq!(body[5..9], item.to_le_bytes());
    }
    let saved = snapshot(&store, owner);
    let after = saved.characters[0].state().unwrap();
    assert!(
        after["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry == &json!([65, TOOL, 1]))
    );
    assert_eq!(
        after["avatar_inventory"],
        json!([[3, RESULT, 3, seconds, 1, 2], [5, 39024, 3, 0, 1, 4]])
    );
    assert_eq!(after["avatar_dyes"]["5"], original["avatar_dyes"]["5"]);
    assert!(after["avatar_dyes"].get("3").is_none());
    assert!(saved.globals == baseline.globals);
    request(&mut stream, &mut seq, 1113, &form());
    assert!(failure(&drain_to_idle(&mut stream)));
    same("repeat", &saved, &snapshot(&store, owner));
    drop(stream);
    host.stop();

    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "d00000000002", now);
    let reloaded = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    let state = reloaded.characters[0].state().unwrap();
    assert_eq!(state["avatar_inventory"], after["avatar_inventory"]);
    assert_eq!(state["avatar_dyes"], after["avatar_dyes"]);
    request(&mut stream, &mut seq, 1113, &form());
    assert!(failure(&drain_to_idle(&mut stream)));
    same("relogin_repeat", &reloaded, &snapshot(&store, owner));
    drop(stream);
    host.stop();
    println!(
        "NATIVE_ABSOLUTE_FOUR_LOCAL_PASS commits=1 denied=6 sql_rollbacks=1 relogins=1 no_extra=true"
    );
}

// Independent normal same-grade clone-card regression. It shares only the
// previously approved local fixture/session and day-settling assertions.
const CLONE_RARE: u32 = 490710134;
const CLONE_UNIQUE: u32 = 490706392;
const RARE_INPUT: u32 = 401530038;
const RARE_CLONE: u32 = 42613;
const UNIQUE_INPUT: u32 = 401530109;
const UNIQUE_CLONE: u32 = 401530110;
fn clone_form(source: u16, slot: u32) -> [u8; 19] {
    let mut body = [0; 19];
    body[..2].copy_from_slice(&source.to_le_bytes());
    body[7..11].copy_from_slice(&65u32.to_le_bytes());
    body[11..15].copy_from_slice(&1u32.to_le_bytes());
    body[15..19].copy_from_slice(&slot.to_le_bytes());
    body
}
fn clone_failed(frames: &[Vec<u8>], source: u16) -> bool {
    let mut expected = vec![0, 19, 0];
    expected.extend(source.to_le_bytes());
    expected.push(0);
    expected.extend(65u32.to_le_bytes());
    frames.iter().any(|frame| {
        frame.len() >= 16 && frame[0] == 1 && opcode(frame) == 507 && frame[16..] == expected
    })
}
fn clone_receipts(frames: &[Vec<u8>], source: u16, slot: u16, output: u32, ability: u16) {
    let relevant: Vec<_> = frames
        .iter()
        .filter(|f| matches!(opcode(f), 507 | 14 | 916))
        .collect();
    assert_eq!(relevant.len(), 4);
    let mut expected = vec![1];
    expected.extend(source.to_le_bytes());
    expected.push(0);
    expected.extend(65u32.to_le_bytes());
    assert_eq!(&relevant[0][16..], expected.as_slice());
    assert_eq!(opcode(relevant[1]), 14);
    for frame in &relevant[2..] {
        let body = &frame[16..];
        assert_eq!(body[0], 1);
        assert_eq!(body[3..5], slot.to_le_bytes());
        assert_eq!(body[5..9], output.to_le_bytes());
        assert_eq!(body[14..16], ability.to_le_bytes());
    }
    assert_eq!(opcode(relevant[2]), 14);
    assert_eq!(opcode(relevant[3]), 916);
    assert_eq!(&relevant[2][16..], &relevant[3][16..]);
}
#[test]
#[ignore = "ordinary no-activity same-grade conversion; disposable synthetic store only"]
fn native_clone_one_same_grade_conservation() {
    let database = std::env::var("CN100_CLONE_FIXTURE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("clone_fixture_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    );
    let username = std::env::var("CN100_CLONE_FIXTURE_DB_USER").unwrap();
    let password = std::env::var("CN100_CLONE_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_CLONE_FIXTURE_DB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let config = NativeMysqlConfig::local(
        (std::net::Ipv4Addr::LOCALHOST, port).into(),
        &database,
        &username,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    let owner = "clone_fixture_owner";
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    assert_eq!(
        registration
            .register(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":synthetic_fixture::login_secret()})
                )
                .unwrap(),
                seconds,
            )
            .unwrap()
            .status,
        200
    );
    let name = NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        "CloneA",
    )
    .unwrap();
    let mut row = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = row.state().unwrap();
    let mut bag = state["inventory"].as_array().cloned().unwrap_or_default();
    bag.retain(|item| !matches!(item[0].as_u64(), Some(65 | 66)));
    bag.extend([json!([65, CLONE_RARE, 2]), json!([66, CLONE_UNIQUE, 1])]);
    state["inventory"] = json!(bag);
    state["avatar_inventory"] = json!([
        [1, RARE_INPUT, 3, 0, 1, 2],
        [2, UNIQUE_INPUT, 3, 0, 1, 1],
        [3, RARE_INPUT, 3, 0, 1, 4]
    ]);
    state["avatar_dyes"] = json!({
        "1":{"Item":RARE_INPUT,"Period":3,"Started":0,"Color":3},
        "3":{"Item":RARE_INPUT,"Period":3,"Started":0,"Color":4}
    });
    row.state_json = state.to_string();
    let before = snapshot(&store, owner);
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();

    let account = snapshot(&store, owner).account;
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "e00000000001", now);
    let baseline = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    let original = baseline.characters[0].state().unwrap();
    for (source, card) in [(65u16, CLONE_RARE), (66, CLONE_UNIQUE)] {
        let mut open = [0; 10];
        open[..2].copy_from_slice(&source.to_le_bytes());
        open[6..].copy_from_slice(&card.to_le_bytes());
        request(&mut stream, &mut seq, 44, &open);
        let frames = drain_to_idle(&mut stream);
        assert!(
            frames
                .iter()
                .any(|f| f.len() > 16 && f[0] == 1 && opcode(f) == 44 && f[16] == 1)
        );
        same("clone_open", &baseline, &snapshot(&store, owner));
    }
    let mut malformed = clone_form(65, 1);
    malformed[11] = 2;
    for (source, body) in [
        (65, clone_form(65, 2)),
        (66, clone_form(66, 1)),
        (65, clone_form(65, 119)),
        (65, malformed),
    ] {
        request(&mut stream, &mut seq, 507, &body);
        assert!(clone_failed(&drain_to_idle(&mut stream), source));
        same("clone_invalid", &baseline, &snapshot(&store, owner));
    }

    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(port)
            .db_name(Some(database))
            .user(Some(username))
            .pass(Some(password))
            .prefer_socket(false),
    )
    .unwrap();
    if let Err(error)=sql.query_drop("CREATE TRIGGER synthetic_clone_reject BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'synthetic clone fixture rollback'") {
        if let mysql::Error::MySqlError(detail)=error {
            eprintln!("CLONE_TRIGGER_ERROR {}",detail.code);
        }
        panic!("isolated clone fixture trigger setup failed");
    }
    request(&mut stream, &mut seq, 507, &clone_form(65, 1));
    assert!(clone_failed(&drain_to_idle(&mut stream), 65));
    same("clone_rollback", &baseline, &snapshot(&store, owner));
    sql.query_drop("DROP TRIGGER synthetic_clone_reject")
        .unwrap();
    drop(sql);

    request(&mut stream, &mut seq, 507, &clone_form(65, 1));
    clone_receipts(&drain_to_idle(&mut stream), 65, 1, RARE_CLONE, 2);
    let rare = snapshot(&store, owner);
    let rare_state = rare.characters[0].state().unwrap();
    assert!(
        rare_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry == &json!([65, CLONE_RARE, 1]))
    );
    assert_eq!(
        rare_state["avatar_inventory"],
        json!([
            [1, RARE_CLONE, 3, seconds, 1, 2],
            [2, UNIQUE_INPUT, 3, 0, 1, 1],
            [3, RARE_INPUT, 3, 0, 1, 4]
        ])
    );
    assert!(rare_state["avatar_dyes"].get("1").is_none());
    assert_eq!(rare_state["avatar_dyes"]["3"], original["avatar_dyes"]["3"]);
    assert!(rare.globals == baseline.globals);
    request(&mut stream, &mut seq, 507, &clone_form(65, 1));
    assert!(clone_failed(&drain_to_idle(&mut stream), 65));
    same("rare_repeat", &rare, &snapshot(&store, owner));

    request(&mut stream, &mut seq, 507, &clone_form(66, 2));
    clone_receipts(&drain_to_idle(&mut stream), 66, 2, UNIQUE_CLONE, 1);
    let unique = snapshot(&store, owner);
    let state = unique.characters[0].state().unwrap();
    assert!(
        state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry[0].as_u64() != Some(66))
    );
    assert_eq!(
        state["avatar_inventory"],
        json!([
            [1, RARE_CLONE, 3, seconds, 1, 2],
            [2, UNIQUE_CLONE, 3, seconds, 1, 1],
            [3, RARE_INPUT, 3, 0, 1, 4]
        ])
    );
    assert_eq!(state["avatar_dyes"], rare_state["avatar_dyes"]);
    assert!(unique.globals == baseline.globals);
    request(&mut stream, &mut seq, 507, &clone_form(66, 2));
    assert!(clone_failed(&drain_to_idle(&mut stream), 66));
    same("unique_repeat", &unique, &snapshot(&store, owner));
    drop(stream);
    host.stop();

    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "e00000000002", now);
    let relogged = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    let restored = relogged.characters[0].state().unwrap();
    assert_eq!(restored["avatar_inventory"], state["avatar_inventory"]);
    assert_eq!(restored["avatar_dyes"], state["avatar_dyes"]);
    request(&mut stream, &mut seq, 507, &clone_form(65, 1));
    assert!(clone_failed(&drain_to_idle(&mut stream), 65));
    same("clone_relogin", &relogged, &snapshot(&store, owner));
    drop(stream);
    host.stop();
    println!(
        "NATIVE_CLONE_ONE_LOCAL_PASS commits=2 denied=8 sql_rollbacks=1 relogins=1 unchanged_instance_count=true"
    );
}
