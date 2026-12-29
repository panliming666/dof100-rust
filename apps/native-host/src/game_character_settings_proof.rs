//! Focused real host settings regression with synthetic local accounts only.
use super::game_weekly_roster_proof::{Clock, barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;

fn counted(data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_le_bytes().to_vec();
    out.extend(data);
    out
}
fn matching(frames: &[Vec<u8>], opcode: u16) -> Vec<&[u8]> {
    frames
        .iter()
        .filter_map(|f| (f[0] == 0 && f[1..3] == opcode.to_le_bytes()).then_some(&f[16..]))
        .collect()
}
fn exchange(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(stream, seq, op, body);
    barrier(stream, seq)
}

#[test]
#[ignore = "authenticated loopback native settings, isolated MySQL, Actions only"]
fn actual_native_settings_tcp_and_relogin() {
    let db = std::env::var("RUST_SETTINGS_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_settings_tcp_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let owner = "weekly_roster_owner"; // existing fixture's synthetic account only
    let now = 1_798_300_800_000u64;
    assert_eq!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":"economy-test-only"})).unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status,
        200
    );
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let raw = NativeEncodedRoleName::from_decoded(codec, "OptA").unwrap();
    let row = store
        .create_character(owner, &raw, 0, 0, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddee71", now);
    let main = vec![0; 394];
    let _ = exchange(&mut stream, &mut seq, 197, &counted(&main));
    assert_eq!(
        store.world_globals().unwrap()["NativeOptions"][owner]["Main"],
        json!(STANDARD.encode(&main))
    );
    let revision = store.world_revision().unwrap();
    let _ = exchange(&mut stream, &mut seq, 197, &counted(&main));
    assert_eq!(
        store.world_revision().unwrap(),
        revision,
        "duplicate account option is silent and never saved"
    );
    let _ = exchange(&mut stream, &mut seq, 1932, &[1, 1]);
    assert_eq!(
        store.world_globals().unwrap()["NativeOptions"][owner]["Flags"],
        0x20002
    );
    let _ = exchange(&mut stream, &mut seq, 198, &counted(b"preselect\t1\n"));
    assert!(store.world_globals().unwrap()["NativeOptions"][owner]["Characters"].is_null());
    let revision = store.world_revision().unwrap();
    for (opcode, body) in [(1417, vec![0, 0]), (498, vec![0])] {
        let frames = exchange(&mut stream, &mut seq, opcode, &body);
        assert!(matching(&frames, 488).is_empty());
        assert_eq!(store.world_revision().unwrap(), revision);
    }
    let selected = exchange(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        selected.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
        "normal selected character"
    );
    let enabled = b"fixture\t+03\r\n";
    let frames = exchange(&mut stream, &mut seq, 198, &counted(enabled));
    let bindings = matching(&frames, 440);
    assert_eq!(bindings.len(), 1);
    assert_eq!(&bindings[0][5..], enabled);
    let role = row.id.to_string();
    assert_eq!(
        store.world_globals().unwrap()["NativeOptions"][owner]["Characters"][role.as_str()]["Bindings"],
        json!(STANDARD.encode(enabled))
    );
    let revision = store.world_revision().unwrap();
    let frames = exchange(&mut stream, &mut seq, 198, &counted(enabled));
    assert!(matching(&frames, 440).is_empty());
    assert_eq!(store.world_revision().unwrap(), revision);
    let frames = exchange(&mut stream, &mut seq, 198, &counted(b"broken\t1"));
    assert_eq!(matching(&frames, 488).len(), 2);
    assert_eq!(store.world_revision().unwrap(), revision);
    let values = vec![2; 512];
    let _ = exchange(&mut stream, &mut seq, 439, &counted(&values));
    assert_eq!(
        store.world_globals().unwrap()["NativeOptions"][owner]["Characters"][role.as_str()]["Values"],
        json!(STANDARD.encode(&values))
    );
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
    let prior = store.world_globals().unwrap();
    let revision = store.world_revision().unwrap();
    let _ = exchange(&mut stream, &mut seq, 1438, &[99, 0, 0, 0]);
    assert_eq!(
        store.world_revision().unwrap(),
        revision,
        "story hidden by default"
    );
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('client-view-settings',1,:payload)",
        mysql::params! {"payload"=>r#"{"Revision":0,"HideStory":false}"#},
    ).unwrap();
    let c1_requests = [
        (1417, vec![0, 0]),
        (498, vec![2, 2, 0, 0, 0, 1, 0, 0, 0]),
        (1438, vec![99, 0, 0, 0]),
    ];
    for (opcode, body) in &c1_requests {
        let revision = store.world_revision().unwrap();
        let frames = exchange(&mut stream, &mut seq, *opcode, body);
        assert!(
            frames
                .iter()
                .all(|frame| frame[0] != 1 || frame[1..3] != opcode.to_le_bytes())
        );
        assert!(matching(&frames, 488).is_empty());
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        let _ = exchange(&mut stream, &mut seq, *opcode, body);
        assert_eq!(store.world_revision().unwrap(), revision + 1);
    }
    let globals = store.world_globals().unwrap();
    let profile = &globals["NativeOptions"][owner]["Characters"][role.as_str()];
    assert_eq!(profile["SkippedStories"], json!([0]));
    assert_eq!(profile["TrackedQuests"], json!([2, 1]));
    assert_eq!(profile["StoryLevel"], row.level);
    assert_eq!(
        profile["Bindings"],
        prior["NativeOptions"][owner]["Characters"][role.as_str()]["Bindings"]
    );
    let revision = store.world_revision().unwrap();
    for (opcode, body) in [
        (1417, vec![255, 255]),
        (498, vec![2, 1, 0, 0, 0, 1, 0, 0, 0]),
        (1438, vec![0; 33]),
    ] {
        let _ = exchange(&mut stream, &mut seq, opcode, &body);
        assert_eq!(store.world_revision().unwrap(), revision);
    }
    let prior = store.world_globals().unwrap();
    sql.query_drop("CREATE TRIGGER settings_tcp_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='settings test rollback'").unwrap();
    let frames = exchange(&mut stream, &mut seq, 198, &counted(b"other\t42\n"));
    assert_eq!(matching(&frames, 488).len(), 2);
    assert!(matching(&frames, 440).is_empty());
    assert_eq!(store.world_globals().unwrap(), prior);
    for (opcode, body) in [(1417, vec![1, 0]), (498, vec![1, 3, 0, 0, 0])] {
        let frames = exchange(&mut stream, &mut seq, opcode, &body);
        assert_eq!(matching(&frames, 488).len(), 2);
        assert_eq!(store.world_globals().unwrap(), prior);
        assert_eq!(store.world_revision().unwrap(), revision);
    }
    sql.query_drop("DROP TRIGGER settings_tcp_no_world_write")
        .unwrap();
    let _ = exchange(&mut stream, &mut seq, 7, &[]);
    drop(stream);
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let (mut stream, mut seq) = join(addr, reopened.clone(), pending, "aabbccddee72", now);
    let selected = exchange(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(selected.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    assert!(
        matching(&selected, 440)
            .iter()
            .any(|body| &body[5..] == enabled)
    );
    assert!(
        matching(&selected, 376)
            .iter()
            .any(|body| &body[4..] == values.as_slice())
    );
    assert_eq!(
        reopened.world_globals().unwrap()["NativeOptions"][owner]["Main"],
        json!(STANDARD.encode(main))
    );
    let saved = reopened.world_globals().unwrap();
    let profile = &saved["NativeOptions"][owner]["Characters"][role.as_str()];
    assert_eq!(profile["SkippedStories"], json!([0]));
    assert_eq!(profile["TrackedQuests"], json!([2, 1]));
    assert_eq!(profile["StoryLevel"], row.level);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SETTINGS_TCP_PASS authenticated=true roster=true selected=true duplicate=true failure=true relogin=true"
    );
    println!(
        "NATIVE_SETTINGS_C1_TCP_PASS story=true tracking=true level=true hidden=true visible=true duplicate=true failure=true relogin=true"
    );
}
