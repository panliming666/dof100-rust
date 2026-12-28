//! Ordinary costume-adjustment local smoke. The already accepted normal
//! synthetic session fixture supplies the transport and login; this test does
//! not implement a new authentication path.
use super::super::{drain_to_idle, join, opcode, request, synthetic_fixture};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use serde_json::json;
use std::sync::Arc;

const TICKET: u32 = 2660834;
const COSTUME: u32 = 39000;
// Every additional non-event native source ticket is used exactly once in
// the primary table, then each original supplemental grade is exercised.
const ADDITIONAL: [(u16, u32, u16, u32, u8); 11] = [
    (66, 490019056, 3, 39032, 1),
    (67, 490707646, 3, 39032, 2),
    (68, 2660452, 4, 39085, 1),
    (69, 490016131, 4, 39085, 2),
    (70, 490019055, 4, 39085, 3),
    (71, 490707647, 4, 39085, 4),
    (72, 490706391, 5, 401500166, 2),
    (73, 490707648, 5, 401500166, 3),
    (74, 490019056, 6, 39020, 2),
    (75, 2660452, 7, 39028, 3),
    (76, 2660834, 8, 39404, 1),
];
fn own_row(store: &NativeMysqlStore, owner: &str) -> CharacterRecord {
    let snapshot = store.account_snapshot(owner).unwrap();
    assert_eq!(snapshot.characters.len(), 1);
    snapshot.characters[0].clone()
}
fn change_at(source: u16, ticket: u32, slot: u16, item: u32, option: u8) -> [u8; 13] {
    let mut body = [0; 13];
    body[..2].copy_from_slice(&source.to_le_bytes());
    body[2..6].copy_from_slice(&ticket.to_le_bytes());
    body[6..8].copy_from_slice(&slot.to_le_bytes());
    body[8..12].copy_from_slice(&item.to_le_bytes());
    body[12] = option;
    body
}
fn change(option: u8) -> [u8; 13] {
    change_at(65, TICKET, 1, COSTUME, option)
}
fn open_at(source: u16, ticket: u32) -> [u8; 10] {
    let mut body = [0; 10];
    body[..2].copy_from_slice(&source.to_le_bytes());
    body[6..10].copy_from_slice(&ticket.to_le_bytes());
    body
}
fn body_is(frame: &[u8], class: u8, op: u16, body: &[u8]) -> bool {
    frame.len() >= 16 && frame[0] == class && opcode(frame) == op && &frame[16..] == body
}
#[test]
#[ignore = "ordinary synthetic role costume adjustment; isolated local store"]
fn native_costume_option_open_commit_repeat_relogin() {
    let database = std::env::var("CN100_OPTION_FIXTURE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("option_fixture_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    );
    let username = std::env::var("CN100_OPTION_FIXTURE_DB_USER").unwrap();
    let password = std::env::var("CN100_OPTION_FIXTURE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_OPTION_FIXTURE_DB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let config = NativeMysqlConfig::local(
        (std::net::Ipv4Addr::LOCALHOST, port).into(),
        &database,
        &username,
        password,
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    let owner = "option_fixture_owner";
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
        "OptA",
    )
    .unwrap();
    let mut row = store
        .create_character(owner, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = row.state().unwrap();
    let mut bag = state["inventory"].as_array().cloned().unwrap_or_default();
    bag.retain(|item| {
        item[0]
            .as_u64()
            .is_none_or(|slot| !(65..=76).contains(&slot))
    });
    bag.push(json!([65, TICKET, 2]));
    bag.extend(
        ADDITIONAL
            .iter()
            .map(|(source, ticket, _, _, _)| json!([source, ticket, 1])),
    );
    state["inventory"] = json!(bag);
    state["avatar_inventory"] = json!([
        [1, COSTUME, 3, 0, 1, 0],
        [2, COSTUME, 3, 0, 1, 4],
        [3, 39032, 3, 0, 1, 0],
        [4, 39085, 3, 0, 1, 0],
        [5, 401500166, 3, 0, 1, 1],
        [6, 39020, 3, 0, 1, 0],
        [7, 39028, 3, 0, 1, 0],
        [8, 39404, 3, 0, 1, 0],
        [9, 41081, 3, 0, 1, 0],
    ]);
    state["avatar_dyes"] = json!({"1":{"Item":COSTUME,"Period":3,"Started":0,"Color":3}});
    row.state_json = state.to_string();
    let snapshot = store.account_snapshot(owner).unwrap();
    store
        .save_native_character_no_cera_delta_stage(&snapshot, &row)
        .unwrap();

    let account = store.account_snapshot(owner).unwrap().account;
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "c00000000001", now);
    let baseline = own_row(&store, owner);
    let original = baseline.state().unwrap();
    request(&mut stream, &mut seq, 44, &open_at(65, TICKET));
    let opened = drain_to_idle(&mut stream);
    assert!(
        opened
            .iter()
            .any(|f| f.len() > 16 && f[0] == 1 && opcode(f) == 44 && f[16] == 1)
    );
    assert!(own_row(&store, owner) == baseline);

    request(&mut stream, &mut seq, 451, &change(2));
    let updated = drain_to_idle(&mut stream);
    assert!(updated.iter().any(|f| body_is(f, 1, 451, &[1, 1, 0, 2])));
    assert!(updated.iter().any(|f| f.len() > 31
        && f[0] == 0
        && opcode(f) == 14
        && f[16] == 1
        && f[19..21] == 1u16.to_le_bytes()
        && f[30..32] == 2u16.to_le_bytes()));
    let saved = own_row(&store, owner);
    let state = saved.state().unwrap();
    assert!(
        state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item == &json!([65, TICKET, 1]))
    );
    assert_eq!(
        state["avatar_inventory"][0],
        json!([1, COSTUME, 3, 0, 1, 2])
    );
    assert_eq!(
        state["avatar_inventory"][1],
        original["avatar_inventory"][1]
    );
    assert_eq!(state["avatar_dyes"], original["avatar_dyes"]);
    for option in [2, 255] {
        request(&mut stream, &mut seq, 451, &change(option));
        let denied = drain_to_idle(&mut stream);
        assert!(denied.iter().any(|f| body_is(f, 1, 451, &[0, 17, 0])));
        assert!(own_row(&store, owner) == saved);
    }
    // A genuine grade-four ticket cannot modify an ordinary high-grade
    // costume. Denial leaves both instances and the ticket untouched.
    request(
        &mut stream,
        &mut seq,
        451,
        &change_at(72, 490706391, 3, 39032, 1),
    );
    let denied = drain_to_idle(&mut stream);
    assert!(denied.iter().any(|f| body_is(f, 1, 451, &[0, 17, 0])));
    assert!(own_row(&store, owner) == saved);
    // This genuine rare supplemental copy has option 25 only for job 9,
    // not the current job 0. The ticket used here must remain available.
    request(
        &mut stream,
        &mut seq,
        451,
        &change_at(75, 2660452, 9, 41081, 25),
    );
    let denied = drain_to_idle(&mut stream);
    assert!(denied.iter().any(|f| body_is(f, 1, 451, &[0, 17, 0])));
    assert!(own_row(&store, owner) == saved);

    for (source, ticket, slot, item, option) in ADDITIONAL {
        let before = own_row(&store, owner);
        let before_state = before.state().unwrap();
        request(&mut stream, &mut seq, 44, &open_at(source, ticket));
        let opened = drain_to_idle(&mut stream);
        assert!(
            opened
                .iter()
                .any(|f| f.len() > 16 && f[0] == 1 && opcode(f) == 44 && f[16] == 1)
        );
        assert!(own_row(&store, owner) == before);
        request(
            &mut stream,
            &mut seq,
            451,
            &change_at(source, ticket, slot, item, option),
        );
        let updated = drain_to_idle(&mut stream);
        assert!(
            updated
                .iter()
                .any(|f| body_is(f, 1, 451, &[1, slot as u8, 0, option]))
        );
        assert!(updated.iter().any(|f| f.len() > 31
            && f[0] == 0
            && opcode(f) == 14
            && f[16] == 1
            && f[19..21] == slot.to_le_bytes()
            && f[30..32] == u16::from(option).to_le_bytes()));
        let after = own_row(&store, owner).state().unwrap();
        let expected_bag = before_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry[0].as_u64() != Some(u64::from(source)))
            .cloned()
            .collect::<Vec<_>>();
        // Compare by slots, not serialization order. Only this ticket copy
        // may disappear; the original costume template retains all fields.
        let mut expected_bag = expected_bag;
        expected_bag.sort_by_key(|entry| entry[0].as_u64());
        let mut actual_bag = after["inventory"].as_array().unwrap().clone();
        actual_bag.sort_by_key(|entry| entry[0].as_u64());
        assert!(actual_bag == expected_bag);
        let mut expected_avatars = before_state["avatar_inventory"].clone();
        expected_avatars
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry[0].as_u64() == Some(u64::from(slot)))
            .unwrap()[5] = json!(option);
        assert!(after["avatar_inventory"] == expected_avatars);
        assert!(after["avatar_dyes"] == before_state["avatar_dyes"]);
    }
    drop(stream);
    host.stop();
    let (host, mut stream, mut seq, _) = join(store.clone(), &account, "c00000000002", now);
    let reloaded = own_row(&store, owner);
    let state = reloaded.state().unwrap();
    assert_eq!(
        state["avatar_inventory"][0],
        json!([1, COSTUME, 3, 0, 1, 2])
    );
    assert_eq!(
        state["avatar_inventory"][1],
        original["avatar_inventory"][1]
    );
    assert_eq!(state["avatar_dyes"], original["avatar_dyes"]);
    assert_eq!(state["avatar_inventory"][2], json!([3, 39032, 3, 0, 1, 2]));
    assert_eq!(state["avatar_inventory"][3], json!([4, 39085, 3, 0, 1, 4]));
    assert_eq!(
        state["avatar_inventory"][4],
        json!([5, 401500166, 3, 0, 1, 3])
    );
    assert_eq!(state["avatar_inventory"][5], json!([6, 39020, 3, 0, 1, 2]));
    assert_eq!(state["avatar_inventory"][6], json!([7, 39028, 3, 0, 1, 3]));
    assert_eq!(state["avatar_inventory"][7], json!([8, 39404, 3, 0, 1, 1]));
    assert_eq!(
        state["avatar_inventory"][8],
        original["avatar_inventory"][8]
    );
    assert!(state["inventory"].as_array().unwrap().iter().all(|entry| {
        !entry[0]
            .as_u64()
            .is_some_and(|slot| (66..=76).contains(&slot))
    }));
    request(&mut stream, &mut seq, 451, &change(2));
    let denied = drain_to_idle(&mut stream);
    assert!(denied.iter().any(|f| body_is(f, 1, 451, &[0, 17, 0])));
    assert!(own_row(&store, owner) == reloaded);
    drop(stream);
    host.stop();
    println!(
        "NATIVE_AVATAR_OPTION_LOCAL_PASS commits=12 denied=5 relogins=1 retained_other_copy=true"
    );
}

#[path = "absolute_avatar_four_tcp.rs"]
mod absolute_avatar_four_tcp;
