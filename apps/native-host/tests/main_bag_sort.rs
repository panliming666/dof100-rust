use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn client(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0u8; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = [0u8; 16];
    stream.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    if !(16..=1_048_576).contains(&size) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid frame size",
        ));
    }
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..])?;
    Ok(out)
}
// An idle timeout is only a boundary before any frame bytes have been
// consumed. Never discard a partially-read setup packet on a busy runner.
fn drain(stream: &mut TcpStream) {
    loop {
        stream
            .set_read_timeout(Some(Duration::from_millis(1000)))
            .unwrap();
        match stream.peek(&mut [0]) {
            Ok(0) => panic!("setup transport closed"),
            Ok(_) => {
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                frame(stream).expect("complete setup frame");
            }
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(_) => panic!("setup transport failed"),
        }
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}
// C4 emits multiple setup publications. An existing source-verified,
// nonmutating bad-order sort ACK bounds that setup independently of runner
// scheduling. Once its ACK arrives, every tested business frame is compared
// strictly without skipping anything.
fn select_with_barrier(stream: &mut TcpStream, barrier: &Value) {
    let frames = barrier["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), 1);
    let expected = decode(&frames[0]);
    client(stream, 4, &[0, 0]);
    client(stream, 20, &decode(&barrier["Body"]));
    for _ in 0..512 {
        let got = frame(stream).expect("selection barrier transport");
        assert!(dof100_wire::checksum(&got[11..]).to_le_bytes() == got[7..11]);
        if got[0] == 1 && u16::from_le_bytes([got[1], got[2]]) == 20 {
            assert!(
                got[..7] == expected[..7] && got[13..] == expected[13..],
                "source bad-order selection barrier"
            );
            return;
        }
    }
    panic!("selection barrier did not complete");
}

#[test]
#[ignore = "actual C# main sort and Rust native TCP with independent MySQL; GitHub Actions only"]
fn actual_csharp_main_sort_through_tcp() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MAIN_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["Cases"].as_array().unwrap().len(), 27);
    let barrier = fixture["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Name"] == "bad-order")
        .expect("source nonmutating barrier");
    let name = std::env::var("RUST_MAIN_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_sort_rust_")
            .is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let sql_user = std::env::var("RUST_MAIN_SORT_SQL_USER").unwrap();
    let test_account = std::env::var("RUST_MAIN_SORT_TEST_ACCOUNT").unwrap();
    let login_password = std::env::var("RUST_MAIN_SORT_LOGIN_PASSWORD").unwrap();
    fn random_suffix(value: &str, prefix: &str, n: usize) -> bool {
        value.strip_prefix(prefix).is_some_and(|v| {
            v.len() == n
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    }
    assert!(random_suffix(&sql_user, "cn100_audit_", 12));
    assert!(random_suffix(&test_account, "sort_", 8));
    assert!(random_suffix(&password, "", 48) && random_suffix(&login_password, "", 48));
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &name,
        &sql_user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some(sql_user.clone()))
            .pass(Some(password)),
    )
    .unwrap();
    let mut compared = 0;
    for variant in std::iter::once(15).chain(0..15) {
        let cases = fixture["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Variant"] == variant)
            .collect::<Vec<_>>();
        assert!(!cases.is_empty());
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let initial = &cases[0]["Initial"];
        let account = &fixture["InitialAccount"];
        assert!(account["Id"].as_str() == Some(test_account.as_str()));
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",params!{"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()}).unwrap();
        for (ordinal, row) in [&initial["Role"], &initial["Sibling"]]
            .into_iter()
            .enumerate()
        {
            let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
        let now = cases[0]["Now"].as_u64().unwrap() * 1000;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(
            auth.login(
                &serde_json::to_vec(&serde_json::json!({"account":test_account,"password":login_password,"mac":"aabbccddee10"})).unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = NativeGameServer::start_with_clock(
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
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        frame(&mut stream).unwrap();
        client(
            &mut stream,
            585,
            &[vec![0; 8], b"aabbccddee10".to_vec()].concat(),
        );
        client(&mut stream, 8, &[]);
        drain(&mut stream);
        select_with_barrier(&mut stream, barrier);
        for case in cases {
            println!("MAIN_SORT_CASE {}", case["Name"].as_str().unwrap());
            clock
                .0
                .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
            if case["Reselect"].as_bool().unwrap() {
                client(&mut stream, 7, &[]);
                drain(&mut stream);
                select_with_barrier(&mut stream, barrier);
            }
            if case["StaleFixed"].as_bool().unwrap() {
                let mut world = store.world_globals().unwrap();
                let old = world["AccountFixedMaterials"][test_account.as_str()]["Revision"]
                    .as_i64()
                    .unwrap();
                let actual = case["Before"]["Globals"]["AccountFixedMaterials"]
                    [test_account.as_str()]["Revision"]
                    .as_i64()
                    .unwrap();
                assert_eq!(actual, old + 2);
                world["AccountFixedMaterials"][test_account.as_str()]["Revision"] =
                    serde_json::json!(actual);
                sql.exec_drop("UPDATE cn100_world SET revision=revision+2,globals_json=:world WHERE singleton=1",params!{"world"=>world.to_string()}).unwrap();
            }
            let world_before = store.world_revision().unwrap();
            if case["Fault"].as_bool().unwrap() {
                sql.query_drop("CREATE TRIGGER main_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='sort rollback fixture'").unwrap();
            }
            println!("MAIN_SORT_PHASE command");
            client(&mut stream, 20, &decode(&case["Body"]));
            let frames = case["Frames"].as_array().unwrap();
            assert!(!frames.is_empty());
            // The merged X004 admission now accepts this source-known opaque metadata.
            // Compare every real TCP frame and durable row for all source cases.
            for exp in frames {
                let exp = decode(exp);
                println!("MAIN_SORT_PHASE frame-read");
                let got = match frame(&mut stream) {
                    Ok(got) => got,
                    Err(err) => {
                        println!("MAIN_SORT_READ_FAILURE {:?}", err.kind());
                        panic!("response read failed");
                    }
                };
                println!("MAIN_SORT_PHASE frame-key");
                if got[..7] != exp[..7] {
                    let category = |b: &[u8]| match (b[0], u16::from_le_bytes([b[1], b[2]])) {
                        (0, 13) => "bag-refresh",
                        (1, 20) => "sort-ack",
                        (0, 561) => "quest-refresh",
                        _ => "other",
                    };
                    println!(
                        "MAIN_SORT_FRAME_CATEGORY expected={} observed={}",
                        category(&exp),
                        category(&got)
                    );
                    println!("MAIN_SORT_FRAME_LENGTH_EQUAL {}", got.len() == exp.len());
                }
                assert!(got[..7] == exp[..7], "frame key/length");
                println!("MAIN_SORT_PHASE frame-body");
                assert!(got[13..] == exp[13..], "frame body");
                println!("MAIN_SORT_PHASE checksum");
                assert!(dof100_wire::checksum(&got[11..]).to_le_bytes() == got[7..11]);
                compared += 1;
            }
            if case["Fault"].as_bool().unwrap() {
                sql.query_drop("DROP TRIGGER main_sort_fault").unwrap();
            }
            println!("MAIN_SORT_PHASE world");
            assert_eq!(
                store.world_revision().unwrap() - world_before,
                case["After"]["Revision"].as_i64().unwrap()
                    - case["Before"]["Revision"].as_i64().unwrap(),
                "world delta {}",
                case["Name"]
            );
            println!("MAIN_SORT_PHASE rows");
            let rows = store.characters(&test_account).unwrap();
            for (slot, key) in [(0, "Role"), (1, "Sibling")] {
                let expected: CharacterRecord =
                    serde_json::from_value(case["After"][key].clone()).unwrap();
                let actual = rows.iter().find(|r| r.slot == slot).unwrap();
                let actual_state = actual.state().unwrap();
                let expected_state = expected.state().unwrap();
                println!("MAIN_SORT_PHASE persisted-state");
                if actual_state != expected_state {
                    for field in [
                        "inventory",
                        "equipment",
                        "unsealed",
                        "durability",
                        "equipment_craft",
                        "change_ability",
                        "adventure_item_expiry",
                        "skill_switch_cn",
                        "skills",
                        "gold",
                        "cera",
                        "inventory_locks",
                        "mail_receipts",
                        "accepted_quests",
                        "completed_quests",
                        "personal_cargo_items",
                        "pet_inventory",
                        "avatar_inventory",
                        "talisman_inventory",
                        "skill_slots",
                        "quick_slots",
                        "quickbar",
                        "level",
                        "grow_type",
                        "sp",
                        "tp",
                        "qp",
                        "experience",
                        "fatigue",
                    ] {
                        if actual_state[field] != expected_state[field] {
                            println!("MAIN_SORT_FIELD {field}");
                        }
                    }
                }
                assert!(
                    actual_state == expected_state,
                    "complete persisted sort state"
                );
                for field in [
                    "inventory",
                    "unsealed",
                    "durability",
                    "equipment_craft",
                    "change_ability",
                    "adventure_item_expiry",
                ] {
                    assert_eq!(
                        actual.state().unwrap()[field].to_string(),
                        expected.state().unwrap()[field].to_string(),
                        "physical property order {field} {}",
                        case["Name"]
                    );
                }
            }
        }
        drop(stream);
        server.stop();
    }
    assert!(compared >= 15);
    println!("NATIVE_MAIN_SORT_TCP_CSHARP_PASS frames={compared}");
}
