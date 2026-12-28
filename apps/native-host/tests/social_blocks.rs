use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    social_state::{BlockEdit, blocks_speaker, plan_block_edit, private_message_allowed},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

fn fixture_row(id: u16, account: &str, name: &str) -> CharacterRecord {
    CharacterRecord {
        id,
        account_id: account.into(),
        slot: 0,
        name: name.into(),
        level: 20,
        job: 0,
        state_json: "{}".into(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    }
}
fn bytes(s: &str) -> Vec<u8> {
    let data = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .unwrap()
        .encode_text(s)
        .unwrap();
    let mut out = (data.len() as u32).to_le_bytes().to_vec();
    out.extend(data);
    out
}
fn request(case: &Value) -> Vec<u8> {
    if case["Opcode"] == 1530 {
        [
            bytes(case["Group"].as_str().unwrap()),
            bytes(case["Note"].as_str().unwrap()),
        ]
        .concat()
    } else {
        [
            bytes(case["Name"].as_str().unwrap()),
            vec![case["Region"].as_u64().unwrap() as u8],
            bytes(case["Group"].as_str().unwrap()),
        ]
        .concat()
    }
}
#[test]
fn planned_edits_keep_account_bound_and_unrelated_state_unchanged() {
    let owner = fixture_row(1, "owner", "OwnerOne");
    let blocked = fixture_row(2, "peer", "PeerOne");
    let other = fixture_row(3, "third", "PeerTwo");
    let globals = json!({"AdventureGroups":{"owner":"Owner","peer":"Peer","third":"Third"},
        "SocialAccounts":{"owner":{"Standing":{"1":3},"Opaque":"keep"},"third":{"Blocks":[]}},
        "Unknown":{"Keeps":"all"}});
    let snapshot = NativeAccountSnapshot {
        revision: 9,
        globals: globals.clone(),
        account: AccountRecord {
            id: "owner".into(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        },
        characters: vec![owner.clone()],
    };
    let all = [owner.clone(), blocked.clone(), other];
    let add = BlockEdit::Add {
        name: "peerone".into(),
        group: "".into(),
        region: 99,
    };
    let plan = plan_block_edit(&snapshot, &owner, &all, &add, 1_704_067_200)
        .unwrap()
        .unwrap();
    let changed = plan.next_globals.unwrap();
    assert!(blocks_speaker(&changed, "owner", "peer").unwrap());
    assert!(!blocks_speaker(&changed, "third", "peer").unwrap());
    assert!(!private_message_allowed(&changed, "peer", "owner").unwrap());
    assert!(private_message_allowed(&changed, "owner", "peer").unwrap());
    assert_eq!(changed["Unknown"], globals["Unknown"]);
    assert_eq!(changed["SocialAccounts"]["owner"]["Opaque"], "keep");
    assert_eq!(
        changed["SocialAccounts"]["owner"]["Standing"],
        globals["SocialAccounts"]["owner"]["Standing"]
    );
    assert_eq!(
        changed["SocialAccounts"]["third"],
        globals["SocialAccounts"]["third"]
    );
    assert!(
        plan_block_edit(&snapshot, &blocked, &all, &add, 1_704_067_200)
            .unwrap()
            .is_err()
    );
    let mut after = snapshot.clone();
    after.globals = changed.clone();
    assert!(
        plan_block_edit(&after, &owner, &all, &add, 1_704_067_200)
            .unwrap()
            .is_err()
    );
    let same = BlockEdit::Note {
        group: "Peer".into(),
        note: "".into(),
    };
    assert!(
        plan_block_edit(&after, &owner, &all, &same, 1_704_067_200)
            .unwrap()
            .unwrap()
            .next_globals
            .is_none()
    );
    // Malformed or injected remarks fail closed; no account state is returned to modify.
    let bad = [bytes("Peer"), bytes("invalid%remark")].concat();
    assert!(BlockEdit::decode(1530, &bad).unwrap().is_err());
    let remove = BlockEdit::Remove {
        name: "PeerOne".into(),
        group: "".into(),
        region: 0,
    };
    let plan = plan_block_edit(&after, &owner, &all, &remove, 1_704_067_200)
        .unwrap()
        .unwrap();
    assert!(private_message_allowed(&plan.next_globals.unwrap(), "peer", "owner").unwrap());
}

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
struct Client {
    stream: TcpStream,
    outbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut frame = vec![0; len];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 0 {
            assert_eq!(
                dof100_wire::checksum(&frame[11..]).to_le_bytes(),
                frame[7..11]
            );
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        frame.extend(body);
        let sum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&sum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut out = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[0] == 1 && op(&frame) == 637 {
                return out;
            }
            out.push(frame);
        }
        panic!("native dispatcher barrier not reached")
    }
}
fn source_bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn source_globals(value: &Value) -> Value {
    serde_json::from_str(value["Globals"].as_str().unwrap()).unwrap()
}
fn privacy_frames(frames: &[Vec<u8>]) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| matches!(op(f), 118 | 119 | 120 | 1530 | 488))
        .collect()
}
#[test]
#[ignore = "pinned C# source and isolated native TCP/MySQL; GitHub Actions only"]
fn source_social_block_edits_through_native_owner_and_mysql() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SOCIAL_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_SOCIAL_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_social_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",
            params!{"id"=>account.id,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()}).unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 15);
    let now = cases[0]["Now"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"privacy_owner","password":"social-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let _server = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
    };
    assert_eq!(&client.frame()[..3], &[1, 1, 0]);
    client.send(585, &[vec![0; 8], b"aabbccddee10".to_vec()].concat());
    let _ = client.exchange(8, &[]);
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1),
        "current player selection"
    );

    for case in cases {
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        let before = store.world_revision().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER social_block_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated social block failure'").unwrap();
        }
        let frames = client.exchange(opcode, &request(case));
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER social_block_fault").unwrap();
        }
        let relevant = privacy_frames(&frames);
        let success = case["Success"].as_bool().unwrap();
        if opcode != 1530 {
            let ack = relevant
                .iter()
                .find(|f| f[0] == 1 && op(f) == opcode)
                .unwrap();
            assert_eq!(&ack[16..], source_bytes(&case["Ack"]), "{}", case["Label"]);
        } else {
            assert!(
                !relevant.iter().any(|f| op(f) == 1530),
                "remark operation has no acknowledgement"
            );
        }
        if !success {
            assert_eq!(
                relevant.iter().filter(|f| op(f) == 488).count(),
                2,
                "{}",
                case["Label"]
            );
            let list = relevant.iter().find(|f| op(f) == 120).unwrap();
            assert_eq!(&list[16..], source_bytes(&case["List"]));
        }
        let after = source_globals(&case["After"]);
        let actual = store.world_globals().unwrap();
        assert_eq!(
            actual["SocialAccounts"]["privacy_owner"], after["SocialAccounts"]["privacy_owner"],
            "{}",
            case["Label"]
        );
        assert_eq!(
            actual["SocialAccounts"]["privacy_peer"],
            after["SocialAccounts"]["privacy_peer"]
        );
        assert_eq!(actual["AdventureGroups"], after["AdventureGroups"]);
        assert_eq!(
            store.world_revision().unwrap() - before,
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap(),
            "{}",
            case["Label"]
        );
        assert_eq!(
            blocks_speaker(&actual, "privacy_owner", "privacy_peer").unwrap(),
            case["BlocksPeer"].as_bool().unwrap()
        );
        assert_eq!(
            blocks_speaker(&actual, "privacy_peer", "privacy_owner").unwrap(),
            case["PeerBlocksOwner"].as_bool().unwrap()
        );
        let list = client.exchange(120, &[]);
        let actual_list = list.iter().find(|f| f[0] == 1 && op(f) == 120).unwrap();
        assert_eq!(
            &actual_list[16..],
            source_bytes(&case["List"]),
            "post operation list"
        );
    }
    let _ = client.exchange(7, &[]);
    let before = store.world_globals().unwrap();
    let no_owner = client.exchange(118, &[bytes("OtherOne"), vec![99], bytes("")].concat());
    assert!(
        privacy_frames(&no_owner).is_empty(),
        "unselected socket must not edit"
    );
    assert_eq!(
        store.world_globals().unwrap()["SocialAccounts"],
        before["SocialAccounts"]
    );
    // Account-scoped block state survives switching to the owner's sibling.
    let selected = client.exchange(4, &[1, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let list = client.exchange(120, &[]);
    let actual_list = list.iter().find(|f| f[0] == 1 && op(f) == 120).unwrap();
    assert_eq!(
        &actual_list[16..],
        source_bytes(&cases.last().unwrap()["List"])
    );
    println!(
        "SOCIAL_BLOCK_NATIVE_PASS cases={} account_scope=true stale_guard=true",
        cases.len()
    );
}
