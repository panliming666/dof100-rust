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

// Independent R093/F146 local self-view. It uses the same already approved
// ordinary synthetic session and day-settling fixture, without new ownership
// grants, transport setup, peer visibility or login logic.
const OWNED_FACE: i32 = 410000054;
const PUBLIC_WEAPON: i32 = 27000;
const BEAST_PARTS: [u32; 8] = [
    401550200, 401560131, 401570102, 401500166, 401510139, 401540136, 401520115, 401530109,
];
fn skin_form(kind: i32, choices: &[i32]) -> [u8; 44] {
    let mut body = [0; 44];
    body[..4].copy_from_slice(&kind.to_le_bytes());
    for (index, &choice) in choices.iter().enumerate() {
        let at = 4 + index * 4;
        body[at..at + 4].copy_from_slice(&choice.to_le_bytes());
    }
    body
}
fn skin_receipt(frames: &[Vec<u8>], request: &[u8], choices: &[i32], kind: u8) {
    let mut ack = vec![1];
    ack.extend_from_slice(request);
    assert!(
        frames
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 1565 && f[16..] == ack)
    );
    let mut expected = vec![kind];
    if kind == 1 {
        expected
            .extend((choices.iter().filter(|&&choice| choice != 0).count() as u16).to_le_bytes());
        for &choice in choices.iter().filter(|&&choice| choice != 0) {
            expected.extend(choice.to_le_bytes());
        }
    } else {
        for &choice in choices {
            expected.extend(choice.to_le_bytes());
        }
    }
    assert!(
        frames
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 0 && opcode(f) == 1546 && f[16..] == expected)
    );
}
fn skin_failed(frames: &[Vec<u8>]) -> bool {
    frames
        .iter()
        .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 1565 && &f[16..] == [0, 20, 0])
}
fn own_visual(frame: &[u8], weapon: Option<i32>, beast_action: u8) -> bool {
    frame.len() >= 154
        && frame[0] == 0
        && opcode(frame) == 2
        && frame[16] == 0
        && frame[152..154] == [beast_action, 0]
        && weapon.is_none_or(|weapon| frame[141..145] == weapon.to_le_bytes())
}
fn only_skin_changed(
    before: &NativeAccountSnapshot,
    after: &NativeAccountSnapshot,
    kind: u8,
    choices: &[i32],
) {
    let old = before.characters[0].state().unwrap();
    let mut expected = old.clone();
    if expected
        .get("skin_choices_cn")
        .is_none_or(serde_json::Value::is_null)
    {
        expected["skin_choices_cn"] = json!({});
    }
    expected["skin_choices_cn"][kind.to_string()] = json!(choices);
    assert!(after.characters[0].state().unwrap() == expected);
    let mut header = after.characters[0].clone();
    header.state_json = before.characters[0].state_json.clone();
    assert!(header == before.characters[0]);
    assert!(after.globals == before.globals);
    assert_eq!(after.revision, before.revision + 1);
}
#[test]
#[ignore = "normal existing self-owned skin forms and visual state; disposable MySQL only"]
fn native_skin_current_owner_preserves_visual() {
    let database = std::env::var("CN100_SKIN_FIXTURE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("skin_fixture_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    );
    let username = std::env::var("CN100_SKIN_FIXTURE_DB_USER").unwrap();
    let password = std::env::var("CN100_SKIN_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_SKIN_FIXTURE_DB_PORT")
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
    let owner = "skin_fixture_owner";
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
        "SkinA",
    )
    .unwrap();
    let mut row = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    // Existing held synthetic costume set and one pre-existing face ledger,
    // not an unlock, purchase or reward request.
    let mut state = row.state().unwrap();
    let mut equipment = state["equipment"].as_array().cloned().unwrap_or_default();
    equipment.retain(|entry| entry[0].as_u64().is_none_or(|slot| slot >= 8));
    equipment.extend(
        BEAST_PARTS
            .iter()
            .enumerate()
            .map(|(slot, item)| json!([slot, item])),
    );
    state["equipment"] = json!(equipment);
    state["worn_avatars"] = json!(
        BEAST_PARTS
            .iter()
            .enumerate()
            .map(|(slot, item)| json!([slot, item, 3, 0, 0]))
            .collect::<Vec<_>>()
    );
    row.state_json = state.to_string();
    let before = snapshot(&store, owner);
    // Use the same normal checked fixture save as the other native appearance
    // tests, including ordinary zero-wallet reconciliation before selecting.
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    let before = snapshot(&store, owner);
    let row = before.characters[0].clone();
    let mut globals = before.globals.clone();
    if globals
        .get("AdventureAccounts")
        .is_none_or(serde_json::Value::is_null)
    {
        globals["AdventureAccounts"] = json!({});
    }
    if globals["AdventureAccounts"]
        .get(owner)
        .is_none_or(serde_json::Value::is_null)
    {
        globals["AdventureAccounts"][owner] = json!({});
    }
    globals["AdventureAccounts"][owner]["Emotes"] = json!({"Account":[OWNED_FACE],"Selected":{}});
    store
        .save_native_world_stage(&before, &row, &globals, true)
        .unwrap();
    let account = snapshot(&store, owner).account;
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "f00000000001", now);
    let baseline = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    assert_eq!(
        baseline.globals["AdventureAccounts"][owner]["Emotes"]["Account"],
        json!([OWNED_FACE])
    );

    for (kind, choices) in [
        (0u8, vec![20000, 50000]),
        (1, vec![430000161, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (2, vec![1]),
        (3, vec![OWNED_FACE, 0, 0, 0]),
    ] {
        let before = snapshot(&store, owner);
        let body = skin_form(i32::from(kind), &choices);
        request(&mut stream, &mut seq, 1565, &body);
        skin_receipt(&drain_to_idle(&mut stream), &body, &choices, kind);
        only_skin_changed(&before, &snapshot(&store, owner), kind, &choices);
    }
    let before = snapshot(&store, owner);
    request(&mut stream, &mut seq, 1551, &OWNED_FACE.to_le_bytes());
    let frames = drain_to_idle(&mut stream);
    let mut expected = before.characters[0].id.to_le_bytes().to_vec();
    expected.extend(OWNED_FACE.to_le_bytes());
    assert!(
        frames
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 0 && opcode(f) == 1523 && f[16..] == expected)
    );
    same("skin_owned_playback", &before, &snapshot(&store, owner));

    // The current legitimate complete set already supports its ordinary
    // visual action; the subsequent weapon summary must preserve that state.
    let mut beast = [0; 20];
    beast[16..20].copy_from_slice(&2i32.to_le_bytes());
    request(&mut stream, &mut seq, 1786, &beast);
    let frames = drain_to_idle(&mut stream);
    assert!(
        frames
            .iter()
            .any(|f| f.len() > 16 && f[0] == 1 && opcode(f) == 1786 && f[16] == 1)
    );
    assert!(frames.iter().any(|f| own_visual(f, None, 2)));
    same("skin_beast", &before, &snapshot(&store, owner));

    let choice = skin_form(4, &[PUBLIC_WEAPON]);
    request(&mut stream, &mut seq, 1565, &choice);
    let frames = drain_to_idle(&mut stream);
    skin_receipt(&frames, &choice, &[PUBLIC_WEAPON], 4);
    assert!(frames.iter().any(|f| own_visual(f, Some(PUBLIC_WEAPON), 2)));
    let saved = snapshot(&store, owner);
    only_skin_changed(&before, &saved, 4, &[PUBLIC_WEAPON]);
    let mut malformed = skin_form(2, &[2]);
    malformed[43] = 1;
    for body in [
        skin_form(0, &[50000, 20000]),
        skin_form(1, &[430000162]),
        skin_form(2, &[999999]),
        skin_form(3, &[410000089]),
        skin_form(4, &[29000]),
        malformed,
    ] {
        request(&mut stream, &mut seq, 1565, &body);
        assert!(skin_failed(&drain_to_idle(&mut stream)));
        same("skin_invalid", &saved, &snapshot(&store, owner));
    }
    let identical = skin_form(2, &[1]);
    request(&mut stream, &mut seq, 1565, &identical);
    skin_receipt(&drain_to_idle(&mut stream), &identical, &[1], 2);
    same("skin_repeat", &saved, &snapshot(&store, owner));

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
    if let Err(error)=sql.query_drop("CREATE TRIGGER synthetic_skin_reject BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'synthetic skin fixture rollback'") {
        if let mysql::Error::MySqlError(detail)=error {
            eprintln!("SKIN_TRIGGER_ERROR {}",detail.code);
        }
        panic!("isolated skin fixture trigger setup failed");
    }
    request(&mut stream, &mut seq, 1565, &skin_form(2, &[2]));
    assert!(skin_failed(&drain_to_idle(&mut stream)));
    same("skin_rollback", &saved, &snapshot(&store, owner));
    sql.query_drop("DROP TRIGGER synthetic_skin_reject")
        .unwrap();
    drop(sql);
    drop(stream);
    host.stop();

    let (host, mut stream, mut seq, entry) = join(store.clone(), &account, "f00000000002", now);
    assert!(entry.iter().any(|f| own_visual(f, Some(PUBLIC_WEAPON), 1)));
    let reloaded = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    assert_eq!(
        reloaded.characters[0].state().unwrap()["skin_choices_cn"],
        saved.characters[0].state().unwrap()["skin_choices_cn"]
    );
    request(&mut stream, &mut seq, 1551, &OWNED_FACE.to_le_bytes());
    let frames = drain_to_idle(&mut stream);
    assert!(
        frames
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 0 && opcode(f) == 1523 && f[16..] == expected)
    );
    same("skin_relogin_playback", &reloaded, &snapshot(&store, owner));
    drop(stream);
    host.stop();
    println!(
        "NATIVE_SKIN_OWN_LOCAL_PASS commits=5 denied=7 sql_rollbacks=1 replay_no_write=true own_playbacks=2 beast_preserved=true relogins=1"
    );
}

// F141: an existing complete set stays in the same character's inventory as
// its native piece is removed and worn again. No grant or peer fixture.
fn avatar_move_form(a: (u8, u16, u32), b: (u8, u16, u32)) -> [u8; 28] {
    let mut body = [0; 28];
    body[0] = a.0;
    body[1..3].copy_from_slice(&a.1.to_le_bytes());
    body[3..7].copy_from_slice(&a.2.to_le_bytes());
    body[7..11].copy_from_slice(&1u32.to_le_bytes());
    body[11] = b.0;
    body[12..14].copy_from_slice(&b.1.to_le_bytes());
    body[14..18].copy_from_slice(&b.2.to_le_bytes());
    body
}
fn avatar_move_ack(frames: &[Vec<u8>], success: bool) -> bool {
    frames
        .iter()
        .any(|f| f.len() > 16 && f[0] == 1 && opcode(f) == 19 && f[16] == u8::from(success))
}
#[test]
#[ignore = "ordinary isolated existing own avatar move fixture; Actions only"]
fn native_avatar_move_current_owner() {
    let database = std::env::var("CN100_AVATAR_MOVE_FIXTURE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("avatar_move_fixture_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    );
    let username = std::env::var("CN100_AVATAR_MOVE_FIXTURE_DB_USER").unwrap();
    let password = std::env::var("CN100_AVATAR_MOVE_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_AVATAR_MOVE_FIXTURE_DB_PORT")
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
    let owner = "wear_fixture_owner";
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
        "WearA",
    )
    .unwrap();
    let mut row = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = row.state().unwrap();
    let mut equipment = state["equipment"].as_array().cloned().unwrap_or_default();
    equipment.retain(|entry| entry[0].as_u64().is_none_or(|slot| slot >= 8));
    equipment.extend(
        BEAST_PARTS
            .iter()
            .enumerate()
            .map(|(slot, item)| json!([slot, item])),
    );
    equipment.sort_by_key(|entry| entry[0].as_i64().unwrap());
    state["equipment"] = json!(equipment);
    state["worn_avatars"] = json!(
        BEAST_PARTS
            .iter()
            .enumerate()
            .map(|(slot, item)| json!([slot, item, 3, 0, 2]))
            .collect::<Vec<_>>()
    );
    state["avatar_inventory"] = json!([
        [1, 39020, 1, seconds - 7 * 86400, 1, 0],
        [2, 43000, 3, 0, 1, 0],
        [3, BEAST_PARTS[1], 3, 0, 1, 2]
    ]);
    row.state_json = state.to_string();
    let before = snapshot(&store, owner);
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    let account = snapshot(&store, owner).account;
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "a00000000001", now);
    let original = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    let state = original.characters[0].state().unwrap();
    let head = BEAST_PARTS[0];
    let worn = state["worn_avatars"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a[0] == 0)
        .unwrap();
    assert_eq!(worn, &json!([0, head, 3, 0, 2]));
    let mut action = [0; 20];
    action[16..20].copy_from_slice(&2i32.to_le_bytes());
    request(&mut stream, &mut seq, 1786, &action);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| own_visual(f, None, 2))
    );
    same("avatar_action", &original, &snapshot(&store, owner));
    for (slot, item) in [(1, 39020), (2, 43000), (3, BEAST_PARTS[1])] {
        request(
            &mut stream,
            &mut seq,
            19,
            &avatar_move_form((1, slot, item), (3, 0, head)),
        );
        let frames = drain_to_idle(&mut stream);
        assert!(avatar_move_ack(&frames, false));
        same("avatar_invalid", &original, &snapshot(&store, owner));
    }
    let remove = avatar_move_form((3, 0, head), (1, 4, u32::MAX));
    request(&mut stream, &mut seq, 19, &remove);
    let frames = drain_to_idle(&mut stream);
    assert!(avatar_move_ack(&frames, true));
    assert!(frames.iter().any(|f| f.len() >= 154
        && f[0] == 0
        && opcode(f) == 2
        && f[16] == 0
        && f[152..154] == [0, 255]));
    let removed = snapshot(&store, owner);
    let moved = removed.characters[0].state().unwrap();
    assert!(
        moved["equipment"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a[0] != 0)
    );
    assert!(
        moved["worn_avatars"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a[0] != 0)
    );
    assert!(
        moved["avatar_inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == &json!([4, head, 3, 0, 1, 2]))
    );
    assert_eq!(removed.revision, original.revision + 1);
    assert_eq!(removed.globals, original.globals);
    request(&mut stream, &mut seq, 19, &remove);
    assert!(avatar_move_ack(&drain_to_idle(&mut stream), false));
    same("avatar_replay", &removed, &snapshot(&store, owner));
    let wear = avatar_move_form((1, 4, head), (3, 0, u32::MAX));
    request(&mut stream, &mut seq, 19, &wear);
    let frames = drain_to_idle(&mut stream);
    assert!(avatar_move_ack(&frames, true));
    assert!(frames.iter().any(|f| own_visual(f, None, 1)));
    let restored = snapshot(&store, owner);
    let restored_state = restored.characters[0].state().unwrap();
    if restored_state != state {
        let categories: std::collections::BTreeSet<_> =
            [state.as_object(), restored_state.as_object()]
                .into_iter()
                .flatten()
                .flat_map(|map| map.keys())
                .filter(|key| state.get(*key) != restored_state.get(*key))
                .map(|key| {
                    if key.len() <= 48
                        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        key.as_str()
                    } else {
                        "other"
                    }
                })
                .collect();
        eprintln!(
            "AVATAR_STATE_MISMATCH keys={}",
            categories.into_iter().collect::<Vec<_>>().join(",")
        );
    }
    assert!(restored_state == state);
    assert_eq!(restored.revision, removed.revision + 1);
    assert_eq!(restored.globals, original.globals);
    drop(stream);
    host.stop();
    let (host, mut stream, mut seq, entry) = join(store.clone(), &account, "a00000000002", now);
    assert!(entry.iter().any(|f| own_visual(f, None, 1)));
    let reloaded = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    assert_eq!(reloaded.characters[0].state().unwrap(), state);
    drop(stream);
    host.stop();
    println!(
        "NATIVE_AVATAR_MOVE_OWN_PASS commits=2 denied=4 visual_cleared=true attributes_preserved=true relogins=1"
    );
}

fn dye_form(source: u16, target: u16) -> [u8; 4] {
    let mut body = [0; 4];
    body[..2].copy_from_slice(&source.to_le_bytes());
    body[2..].copy_from_slice(&target.to_le_bytes());
    body
}
fn dye_receipt(frames: &[Vec<u8>], target: u16, color: u16) -> bool {
    let mut body = vec![1];
    body.extend(target.to_le_bytes());
    body.extend(4u32.to_le_bytes());
    body.extend(color.to_le_bytes());
    body.extend([0; 2]);
    frames
        .iter()
        .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 490 && f[16..] == body)
}
fn dye_denied(frames: &[Vec<u8>]) -> bool {
    frames
        .iter()
        .any(|f| f.len() >= 16 && f[0] == 1 && opcode(f) == 490 && f[16..] == [0, 17, 0])
}
fn dye_count(state: &serde_json::Value, slot: i32, item: u32) -> i64 {
    state["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r[0] == slot && r[1] == item)
        .map_or(0, |r| r[2].as_i64().unwrap())
}
// Source mode-zero own appearance starts the eight avatar parts after
// its variable encoded name. Check actual head item and color row.
fn own_dyed_head(frame: &[u8], avatar: u32, color: u16) -> bool {
    if frame.len() < 16 || frame[0] != 0 || opcode(frame) != 2 {
        return false;
    }
    let body = &frame[16..];
    if body.len() < 157 || body[0] != 0 {
        return false;
    }
    let name_len = u32::from_le_bytes(body[147..151].try_into().unwrap()) as usize;
    let Some(at) = 157usize.checked_add(name_len) else {
        return false;
    };
    let Some(row) = body.get(at..at.saturating_add(13)) else {
        return false;
    };
    body.get(at - 1) == Some(&14)
        && row[0] == 0
        && row[1..5] == avatar.to_le_bytes()
        && row[5..9] == 4u32.to_le_bytes()
        && row[9..11] == color.to_le_bytes()
}
#[test]
#[ignore = "ordinary isolated existing own dye and wear fixture; Actions only"]
fn native_dye_current_owner() {
    let database = std::env::var("CN100_DYE_FIXTURE_DATABASE").unwrap();
    assert!(database.strip_prefix("dye_fixture_").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
    }));
    let username = std::env::var("CN100_DYE_FIXTURE_DB_USER").unwrap();
    let password = std::env::var("CN100_DYE_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_DYE_FIXTURE_DB_PORT")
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
    let owner = "dye_fixture_owner";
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
        "DyeA",
    )
    .unwrap();
    let mut row = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = row.state().unwrap();
    let dye = 490704669u32;
    let eraser = 490704668u32;
    let avatar = 39000u32;
    let mut bag = state["inventory"].as_array().cloned().unwrap_or_default();
    bag.retain(|r| r[0] != 65 && r[0] != 66);
    bag.push(json!([65, dye, 2]));
    bag.push(json!([66, eraser, 1]));
    bag.sort_by_key(|r| r[0].as_i64().unwrap());
    state["inventory"] = json!(bag);
    state["avatar_inventory"] = json!([
        [1, avatar, 3, 0, 1, 2],
        [2, avatar, 1, seconds - 7 * 86400, 1, 2],
        [3, avatar, 3, 0, 1, 2]
    ]);
    state["avatar_locks"] = json!({"3":false});
    row.state_json = state.to_string();
    let before = snapshot(&store, owner);
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    let account = snapshot(&store, owner).account;
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "b00000000001", now);
    let original = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    let original_state = original.characters[0].state().unwrap();
    assert_eq!(dye_count(&original_state, 65, dye), 2);
    assert_eq!(dye_count(&original_state, 66, eraser), 1);
    // Wrong target, actual expired and actual locked instances each leave
    // the source dye and complete authoritative record untouched.
    for target in [2, 3, 9] {
        request(&mut stream, &mut seq, 490, &dye_form(65, target));
        assert!(dye_denied(&drain_to_idle(&mut stream)));
        same("dye_invalid", &original, &snapshot(&store, owner));
    }
    request(&mut stream, &mut seq, 490, &dye_form(65, 1));
    assert!(dye_receipt(&drain_to_idle(&mut stream), 1, 24));
    let dyed = snapshot(&store, owner);
    let dyed_state = dyed.characters[0].state().unwrap();
    assert_eq!(
        dyed_state["avatar_inventory"],
        original_state["avatar_inventory"]
    );
    assert_eq!(
        dyed_state["avatar_dyes"]["1"],
        json!({"Item":avatar,"Period":3,"Started":0,"Color":24})
    );
    assert_eq!(dye_count(&dyed_state, 65, dye), 1);
    assert_eq!(dye_count(&dyed_state, 66, eraser), 1);
    assert_eq!(dyed.revision, original.revision + 1);
    assert_eq!(dyed.globals, original.globals);
    request(&mut stream, &mut seq, 490, &dye_form(65, 1));
    assert!(dye_denied(&drain_to_idle(&mut stream)));
    same("dye_replay", &dyed, &snapshot(&store, owner));
    // Wear the original dyed instance and relog while still wearing it.
    request(
        &mut stream,
        &mut seq,
        19,
        &avatar_move_form((1, 1, avatar), (3, 0, u32::MAX)),
    );
    let frames = drain_to_idle(&mut stream);
    assert!(avatar_move_ack(&frames, true));
    assert!(frames.iter().any(|f| own_dyed_head(f, avatar, 24)));
    let worn = snapshot(&store, owner);
    let worn_state = worn.characters[0].state().unwrap();
    assert_eq!(
        worn_state["avatar_dyes"]["65536"],
        dyed_state["avatar_dyes"]["1"]
    );
    assert!(worn_state["avatar_dyes"].get("1").is_none());
    assert_eq!(worn.revision, dyed.revision + 1);
    assert_eq!(worn.globals, dyed.globals);
    drop(stream);
    host.stop();
    let (host, mut stream, mut seq, entry) = join(store.clone(), &account, "b00000000002", now);
    assert!(entry.iter().any(|f| own_dyed_head(f, avatar, 24)));
    let reloaded = settle_existing_day(&mut stream, &mut seq, &store, owner, &name);
    assert_eq!(
        reloaded.characters[0].state().unwrap()["avatar_dyes"],
        worn_state["avatar_dyes"]
    );
    request(
        &mut stream,
        &mut seq,
        19,
        &avatar_move_form((3, 0, avatar), (1, 1, u32::MAX)),
    );
    assert!(avatar_move_ack(&drain_to_idle(&mut stream), true));
    let returned = snapshot(&store, owner);
    let returned_state = returned.characters[0].state().unwrap();
    assert_eq!(returned_state["avatar_dyes"], dyed_state["avatar_dyes"]);
    assert_eq!(
        returned_state["avatar_inventory"],
        dyed_state["avatar_inventory"]
    );
    request(&mut stream, &mut seq, 490, &dye_form(66, 1));
    assert!(dye_receipt(&drain_to_idle(&mut stream), 1, 0));
    let erased = snapshot(&store, owner);
    let erased_state = erased.characters[0].state().unwrap();
    assert!(erased_state.get("avatar_dyes").is_none());
    assert_eq!(
        erased_state["avatar_inventory"],
        original_state["avatar_inventory"]
    );
    assert_eq!(dye_count(&erased_state, 65, dye), 1);
    assert_eq!(dye_count(&erased_state, 66, eraser), 0);
    assert_eq!(erased.revision, returned.revision + 1);
    assert_eq!(erased.globals, returned.globals);
    request(&mut stream, &mut seq, 490, &dye_form(66, 1));
    assert!(dye_denied(&drain_to_idle(&mut stream)));
    same("dye_erase_replay", &erased, &snapshot(&store, owner));
    drop(stream);
    host.stop();
    println!(
        "NATIVE_DYE_OWN_PASS dyes=2 moves=2 denied=5 relogins=1 exact_consumption=true tint_preserved=true"
    );
}
