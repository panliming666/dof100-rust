use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins, hash_csharp_password},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRepository, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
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
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..])?;
    Ok(out)
}
fn drain(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(e) => panic!("mailbox login/entry {e}"),
        }
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}

// Companion for the independently authenticated source C96 fixture.
// The complete physical comparison stays runner-private; never print
// raw account snapshots, original fixture rows or credentials.
fn mail_boundary_physical(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let world: (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    serde_json::json!({
        "accounts": accounts,
        "characters": characters,
        "documents": documents,
        "world": world
    })
}

fn mailbox_boundary_frames(stream: &mut TcpStream, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    // Same original, already verified command barrier as the source fixture.
    client(stream, op, body);
    client(stream, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..512 {
        let result = frame(stream).unwrap();
        if result[0] == 1 && u16::from_le_bytes(result[1..3].try_into().unwrap()) == 637 {
            return frames;
        }
        frames.push(result);
    }
    panic!("Original mailbox command did not reach its barrier");
}

#[test]
#[ignore = "actual source C96 read-only boundary, native TCP and isolated MySQL; Actions only"]
fn actual_csharp_mail_summary_boundary_only() {
    run_mailbox_fixture(true);
}

#[test]
#[ignore = "actual C# mailbox dispatch, TCP native host and isolated MySQL; GitHub Actions only"]
fn actual_csharp_mailbox_open_state_and_failure_through_tcp() {
    run_mailbox_fixture(false);
}

fn run_mailbox_fixture(boundary: bool) {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MAILBOX_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        fixture["Cases"].as_array().unwrap().len(),
        if boundary { 2 } else { 80 }
    );
    if boundary {
        assert!(fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
        assert!(fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap());
        assert!(
            fixture["OrdinaryMailSummaryBoundary"] == true
                && fixture["ControlledExistingLetters"] == true
                && fixture["Complete"] == true
        );
    }
    let prototype: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let name = std::env::var("RUST_MAILBOX_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_mail_rust_")
            .is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let sql_user = std::env::var("RUST_MAILBOX_SQL_USER").unwrap();
    let account = std::env::var("RUST_MAILBOX_TEST_ACCOUNT").unwrap();
    let login_password = std::env::var("RUST_MAILBOX_LOGIN_PASSWORD").unwrap();
    let other_account = std::env::var("RUST_MAILBOX_OTHER_ACCOUNT").unwrap();
    let other_password = std::env::var("RUST_MAILBOX_OTHER_PASSWORD").unwrap();
    let mac = std::env::var("RUST_MAILBOX_TEST_MAC").unwrap();
    fn random_suffix(value: &str, prefix: &str, n: usize) -> bool {
        value.strip_prefix(prefix).is_some_and(|v| {
            v.len() == n
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    }
    assert!(if boundary {
        random_suffix(&sql_user, "audit_", 12)
    } else {
        random_suffix(&sql_user, "cn100_audit_", 12)
    });
    assert!(if boundary {
        random_suffix(&account, "fixture_", 12)
    } else {
        random_suffix(&account, "mailbox_", 8)
    });
    assert!(random_suffix(&login_password, "", 48) && random_suffix(&password, "", 48));
    assert!(
        (if boundary {
            random_suffix(&other_account, "fixture_", 12)
        } else {
            random_suffix(&other_account, "mailforeign_", 8)
        }) && random_suffix(&other_password, "", 48)
    );
    assert_ne!(account, other_account);
    assert!(random_suffix(&mac, "", 12));
    assert!(prototype.account_id == account);
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &name,
        &sql_user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let clock = Arc::new(Clock(AtomicU64::new(
        fixture["Cases"][0]["Now"].as_u64().unwrap() * 1000,
    )));
    let now = clock.0.load(Ordering::SeqCst);
    assert!(
        store
            .create_account(
                &prototype.account_id,
                &hash_csharp_password(&login_password).unwrap(),
                (now / 1000) as i64
            )
            .unwrap()
    );
    let name_profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let creation_branch = |row: &CharacterRecord| {
        if boundary {
            row.state().unwrap()["grow_type"].as_u64().unwrap() as u8 & 15
        } else {
            0
        }
    };
    let role_name = NativeEncodedRoleName::from_decoded(name_profile, &prototype.name).unwrap();
    let role = store
        .create_character(
            &prototype.account_id,
            &role_name,
            if boundary { prototype.job } else { 0 },
            creation_branch(&prototype),
            50,
            (now / 1000) as i64,
        )
        .unwrap()
        .unwrap();
    assert_eq!(role.id, prototype.id);
    let source_sibling: CharacterRecord =
        serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let sibling_name =
        NativeEncodedRoleName::from_decoded(name_profile, &source_sibling.name).unwrap();
    let sibling = store
        .create_character(
            &prototype.account_id,
            &sibling_name,
            if boundary { source_sibling.job } else { 0 },
            creation_branch(&source_sibling),
            50,
            (now / 1000) as i64,
        )
        .unwrap()
        .unwrap();
    assert_eq!(sibling.id, source_sibling.id);
    let source_other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    assert_eq!(source_other.account_id, other_account);
    assert!(
        store
            .create_account(
                &other_account,
                &hash_csharp_password(&other_password).unwrap(),
                (now / 1000) as i64
            )
            .unwrap()
    );
    let other_name = NativeEncodedRoleName::from_decoded(name_profile, &source_other.name).unwrap();
    let other = store
        .create_character(&other_account, &other_name, 0, 0, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert_eq!(other.id, source_other.id);
    // Source created a legal material tab with only its last slot free.
    // Seed exactly that original physical role before either host selects.
    {
        let mut fixture_sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(name.clone()))
                .user(Some(sql_user.clone()))
                .pass(Some(password.clone())),
        )
        .unwrap();
        fixture_sql
            .exec_drop(
                "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
                params! {"row"=>fixture["Role"].to_string(),"id"=>prototype.id},
            )
            .unwrap();
        fixture_sql
            .exec_drop(
                "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
                params! {"row"=>fixture["Other"].to_string(),"id"=>other.id},
            )
            .unwrap();
    }
    // Source seeds its authoritative document before constructing GameServer
    // and selecting C4. Import before our initial cache load, never rewrite
    // live SQL behind a running host to emulate a new authoritative cache.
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
    sql.exec_drop("INSERT INTO cn100_documents(document_key, revision,payload) VALUES('auction-mailbox',:revision,:payload) ON DUPLICATE KEY UPDATE revision=VALUES(revision),payload=VALUES(payload)",params!{"revision"=>fixture["InitialRevision"].as_i64().unwrap(),"payload"=>fixture["Initial"].to_string()}).unwrap();
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":account,"password":login_password,"mac":mac})
            )
            .unwrap(),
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
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    drain(&mut stream);
    if boundary {
        let selection = mailbox_boundary_frames(&mut stream, 4, &[0, 0]);
        assert!(selection.iter().any(|f| {
            f[0] == 1
                && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 4
                && f.get(16) == Some(&1)
        }));
        println!("MAILBOX_BOUNDARY_CHECK selection");
        let initial_doc = store.load_journey_document().unwrap();
        assert!(initial_doc.document.as_ref() == Some(&fixture["Initial"]));
        assert_eq!(
            initial_doc.revision,
            fixture["InitialRevision"].as_i64().unwrap()
        );
        let letters = fixture["Initial"]["Mails"].as_array().unwrap();
        assert_eq!(letters.len(), 46);
        let own = letters
            .iter()
            .filter(|m| m["ToCharId"] == prototype.id && m["ToAccount"] == account)
            .count();
        let same_account_other_role = letters
            .iter()
            .filter(|m| m["ToCharId"] == source_sibling.id && m["ToAccount"] == account)
            .count();
        let independent = letters
            .iter()
            .filter(|m| m["ToCharId"] == source_other.id && m["ToAccount"] == other_account)
            .count();
        assert_eq!((own, same_account_other_role, independent), (44, 1, 1));
        let physical = mail_boundary_physical(&mut sql);
        for (case, expected_name) in fixture["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip(["ordinary-summary-boundary", "ordinary-summary-repeat"])
        {
            assert!(
                case["Name"] == expected_name
                    && case["Opcode"] == 96
                    && case["Letters"] == 42
                    && case["Summaries"] == 252
                    && case["Outside"] == 2
                    && case["Waiting"] == 1
                    && case["Unread"] == 43
                    && case["DocumentRevision"] == fixture["InitialRevision"]
            );
            println!("MAILBOX_BOUNDARY_CASE {expected_name}");
            clock
                .0
                .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
            let request = decode(&case["Body"]);
            assert!(request.is_empty());
            let actual = mailbox_boundary_frames(&mut stream, 96, &request);
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!((actual.len(), expected.len()), (5, 5));
            for (got, want) in actual.iter().zip(expected) {
                let want = decode(want);
                // Keep complete comparison, but only the safe marker on a
                // mismatch: no raw message content or fixture bytes in logs.
                assert!(
                    got[..7] == want[..7] && got[13..] == want[13..],
                    "source ordinary read frame"
                );
                assert!(dof100_wire::checksum(&got[11..]).to_le_bytes() == got[7..11]);
            }
            assert!(actual[0][16..] == [1, 2, 0]);
            assert!(actual[1][16] == 252);
            assert!(actual[2][16..] == 43u16.to_le_bytes());
            assert!(actual[3][16] == 2 && actual[4][16] == 3);
            println!("MAILBOX_BOUNDARY_CHECK source-frames");
            assert!(
                mail_boundary_physical(&mut sql) == physical,
                "ordinary read must not modify any isolated physical records"
            );
            let current = store.load_journey_document().unwrap();
            assert!(
                current.revision == initial_doc.revision
                    && current.document == initial_doc.document,
                "ordinary read must not save mail"
            );
            println!("MAILBOX_BOUNDARY_CHECK physical-unchanged");
        }
        drop(stream);
        server.stop();
        println!(
            "NATIVE_ORDINARY_MAIL_SUMMARY_BOUNDARY_PASS cases=2 visible=42 summaries=252 outside=2 waiting=1 unread=43 unchanged=2"
        );
        return;
    }
    client(&mut stream, 4, &[0, 0]);
    drain(&mut stream);
    let mut compared = 0;
    for c in fixture["Cases"].as_array().unwrap() {
        println!("MAILBOX_CASE {}", c["Name"].as_str().unwrap());
        clock
            .0
            .store(c["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        if c["Reselect"].as_bool().unwrap() {
            client(&mut stream, 7, &[]);
            drain(&mut stream);
            client(&mut stream, 4, &[0, 0]);
            drain(&mut stream);
        }
        let opcode = c["Opcode"].as_u64().unwrap() as u16;
        if c["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER mailbox_state_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='mailbox fixture rollback'").unwrap();
        }
        let world_before = store.world_revision().unwrap();
        if c["WorldFault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER mailbox_wallet_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='wallet fixture rollback'").unwrap();
        }
        client(&mut stream, opcode, &decode(&c["Body"]));
        // The source's prior C4 and this host's C4 have separate sequence
        // spaces. Compare exact body and frame key, then validate local checksum.
        let frames = c["Frames"].as_array().unwrap();
        assert!(
            !frames.is_empty(),
            "source command has frames {}",
            c["Name"]
        );
        for expect in frames {
            let expect = decode(expect);
            let actual = frame(&mut stream).unwrap();
            assert_eq!(&actual[..7], &expect[..7], "class/op/size {}", c["Name"]);
            assert_eq!(&actual[13..], &expect[13..], "body {}", c["Name"]);
            assert_eq!(
                dof100_wire::checksum(&actual[11..]).to_le_bytes(),
                actual[7..11]
            );
            compared += 1;
        }
        if c["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER mailbox_state_fault").unwrap();
        }
        if c["WorldFault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER mailbox_wallet_fault").unwrap();
        }
        assert_eq!(
            store.world_revision().unwrap() - world_before,
            c["WorldDelta"].as_i64().unwrap(),
            "world independent save {}",
            c["Name"]
        );
        let current = store.load_journey_document().unwrap();
        assert_eq!(
            current.revision,
            c["AfterRevision"].as_i64().unwrap(),
            "document CAS {}",
            c["Name"]
        );
        assert_eq!(
            current.document.unwrap()["Mails"],
            c["Document"]["Mails"],
            "persisted mail headers {}",
            c["Name"]
        );
        let others = store.characters(&other_account).unwrap();
        let actual_other = others.iter().find(|r| r.id == other.id).unwrap();
        assert_eq!(
            actual_other.state().unwrap(),
            source_other.state().unwrap(),
            "independent original recipient state"
        );
        let rows = store.characters(&role.account_id).unwrap();
        let row = rows.iter().find(|r| r.id == role.id).unwrap();
        let sibling = rows.iter().find(|r| r.id == sibling.id).unwrap();
        let expected: CharacterRecord = serde_json::from_value(c["Selected"].clone()).unwrap();
        let expected_sibling: CharacterRecord =
            serde_json::from_value(c["Sibling"].clone()).unwrap();
        for key in [
            "gold",
            "cera",
            "mail_receipts",
            "talisman_inventory",
            "pet_inventory",
            "durability",
            "equipment_craft",
            "unsealed",
            "change_ability",
            "inventory_locks",
        ] {
            assert_eq!(
                row.state().unwrap()[key],
                expected.state().unwrap()[key],
                "selected wallet/receipt {key} {}",
                c["Name"]
            );
            assert_eq!(
                sibling.state().unwrap()[key],
                expected_sibling.state().unwrap()[key],
                "sibling wallet/receipt {key} {}",
                c["Name"]
            );
        }
        assert_eq!(
            sibling.state().unwrap()["inventory"],
            expected_sibling.state().unwrap()["inventory"],
            "other role original inventory"
        );
        assert_eq!(
            row.state().unwrap()["inventory"],
            expected.state().unwrap()["inventory"],
            "exact source bag after header/attachment command"
        );
    }
    drop(stream);
    server.stop();
    assert!(compared >= 20);
    println!("NATIVE_MAILBOX_TCP_CSHARP_PASS frames={compared}");
}
