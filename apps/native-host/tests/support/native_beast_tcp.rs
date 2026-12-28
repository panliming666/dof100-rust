//! Isolated ordinary-role visual smoke using the existing training test's
//! normal local session fixture. No new transport or login implementation.
use super::{frame, join, opcode, request, synthetic_fixture};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use serde_json::json;
use std::{net::TcpStream, sync::Arc, time::Duration};

// One previously supported native set; fixture only, never an award path.
const PARTS: [u32; 8] = [
    401550200, 401560131, 401570102, 401500166, 401510139, 401540136, 401520115, 401530109,
];
fn action(stream: &mut TcpStream, seq: &mut u16, value: i32) {
    let mut body = [0; 20];
    body[16..].copy_from_slice(&value.to_le_bytes());
    request(stream, seq, 1786, &body);
}
fn read_ack(stream: &mut TcpStream, success: bool) {
    let reply = frame(stream).unwrap();
    assert_eq!(reply[0], 1);
    assert_eq!(opcode(&reply), 1786);
    if success {
        assert_eq!(&reply[16..], [1]);
    } else {
        assert_eq!(&reply[16..], [0, 19, 0]);
    }
}
fn summary_is(frame: &[u8], expected: (u8, u8)) -> bool {
    frame.len() > 153
        && frame[0] == 0
        && opcode(frame) == 2
        && frame[16] == 0
        && frame[152..154] == [expected.0, expected.1]
}
fn read_summary(stream: &mut TcpStream, expected: (u8, u8)) {
    assert!(summary_is(&frame(stream).unwrap(), expected));
}
fn read_detail(stream: &mut TcpStream) {
    let detail = frame(stream).unwrap();
    assert_eq!(detail[0], 0);
    assert_eq!(opcode(&detail), 2);
    assert_eq!(detail[16], 1);
}
fn own_row(store: &NativeMysqlStore, owner: &str) -> CharacterRecord {
    let snapshot = store.account_snapshot(owner).unwrap();
    assert_eq!(snapshot.characters.len(), 1);
    snapshot.characters[0].clone()
}

#[test]
#[ignore = "normal synthetic current-role native host; isolated local MySQL only"]
fn normal_native_visual_set_and_relogin() {
    let database = std::env::var("CN100_BEAST_FIXTURE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("beast_fixture_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    );
    let db_user = std::env::var("CN100_BEAST_FIXTURE_DB_USER").unwrap();
    let db_pass = std::env::var("CN100_BEAST_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_BEAST_FIXTURE_DB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let config = NativeMysqlConfig::local(
        (std::net::Ipv4Addr::LOCALHOST, port).into(),
        &database,
        &db_user,
        db_pass,
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    let owner = "visual_fixture_owner";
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
        "BeastA",
    )
    .unwrap();
    let mut row = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    // Seed only this newly created synthetic role via the store's ordinary
    // checked state-save path. The actual command has no archive write.
    let mut state = row.state().unwrap();
    let mut equipment = state["equipment"].as_array().cloned().unwrap_or_default();
    equipment.retain(|part| part[0].as_u64().is_none_or(|slot| slot >= 8));
    equipment.extend(
        PARTS
            .iter()
            .enumerate()
            .map(|(slot, item)| json!([slot, item])),
    );
    state["equipment"] = json!(equipment);
    state["worn_avatars"] = json!(
        PARTS
            .iter()
            .enumerate()
            .map(|(slot, item)| json!([slot, item, 3, 0, 0]))
            .collect::<Vec<_>>()
    );
    row.state_json = state.to_string();
    let before = store.account_snapshot(owner).unwrap();
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();

    let account = store.account_snapshot(owner).unwrap().account;
    let (host, mut stream, mut seq, entry) = join(store.clone(), &account, "b00000000001", now);
    assert!(entry.iter().any(|f| summary_is(f, (1, 0))));
    let baseline = own_row(&store, owner);
    action(&mut stream, &mut seq, 2);
    read_ack(&mut stream, true);
    read_summary(&mut stream, (2, 0));
    read_detail(&mut stream);
    action(&mut stream, &mut seq, 2);
    read_ack(&mut stream, true);
    read_summary(&mut stream, (2, 0));
    action(&mut stream, &mut seq, 4);
    read_ack(&mut stream, false);
    // Pure unit tests cover the exact controlled timer boundary; this real
    // transport smoke only waits for normal expiry to avoid wall-clock races.
    std::thread::sleep(Duration::from_millis(1100));
    action(&mut stream, &mut seq, 3);
    read_ack(&mut stream, true);
    read_summary(&mut stream, (3, 0));
    read_detail(&mut stream);
    assert!(own_row(&store, owner) == baseline);
    drop(stream);
    host.stop();

    let (host, mut stream, mut seq, entry) = join(store.clone(), &account, "b00000000002", now);
    assert!(entry.iter().any(|f| summary_is(f, (1, 0))));
    assert!(!entry.iter().any(|f| summary_is(f, (3, 0))));
    action(&mut stream, &mut seq, 2);
    read_ack(&mut stream, true);
    read_summary(&mut stream, (2, 0));
    read_detail(&mut stream);
    drop(stream);
    host.stop();

    let before = store.account_snapshot(owner).unwrap();
    let mut incomplete = before.characters[0].clone();
    let mut state = incomplete.state().unwrap();
    state["worn_avatars"].as_array_mut().unwrap().pop();
    incomplete.state_json = state.to_string();
    store
        .save_native_character_no_cera_delta_stage(&before, &incomplete)
        .unwrap();
    let (host, mut stream, mut seq, entry) = join(store.clone(), &account, "b00000000003", now);
    assert!(entry.iter().any(|f| summary_is(f, (0, 255))));
    let baseline = own_row(&store, owner);
    action(&mut stream, &mut seq, 2);
    read_ack(&mut stream, false);
    read_summary(&mut stream, (0, 255));
    assert!(own_row(&store, owner) == baseline);
    drop(stream);
    host.stop();
    println!("NATIVE_BEAST_LOCAL_SELF_PASS actions=6 relogins=2 archive_unchanged=true");
}

#[path = "avatar_option_tcp.rs"]
mod avatar_option_tcp;
