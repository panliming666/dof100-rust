use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    character_options::{project_story_packet, story_level},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_STORY_DISPLAY_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 16_777_216);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["ReaderCases"].as_array().unwrap().len(), 40);
    assert_eq!(source["SelectionCases"].as_array().unwrap().len(), 7);
    source
}

fn compare_body(packet: &EntryPacket, frame: &Value) {
    let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
    assert_eq!(packet.class, frame[0]);
    assert_eq!(packet.opcode, u16::from_le_bytes([frame[1], frame[2]]));
    assert_eq!(packet.compressed, frame[15] != 0);
    assert_eq!(packet.body, frame[16..]);
}

#[test]
#[ignore = "actual C# StoryLevel, SendAsync and C4 output; GitHub Actions only"]
fn actual_csharp_story_display_reader_and_selection_packets() {
    let source = source();
    for case in source["ReaderCases"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let hide = case["HideStory"].as_bool().unwrap();
        assert_eq!(
            u64::from(story_level(&case["Globals"], &row, hide).unwrap()),
            case["Expected"].as_u64().unwrap(),
            "{}",
            case["Name"]
        );
        let original = STANDARD.decode(case["Original"].as_str().unwrap()).unwrap();
        let mut packet = EntryPacket {
            class: 0,
            opcode: 1370,
            body: original.clone(),
            compressed: false,
        };
        project_story_packet(&case["Globals"], Some(&row), hide, &mut packet).unwrap();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), 1);
        compare_body(&packet, &frames[0]);
        for (class, opcode, selected) in [
            (1, 1370, Some(&row)),
            (0, 1371, Some(&row)),
            (0, 1370, None),
        ] {
            let mut packet = EntryPacket {
                class,
                opcode,
                body: original.clone(),
                compressed: false,
            };
            project_story_packet(&case["Globals"], selected, hide, &mut packet).unwrap();
            assert_eq!(packet.body, original);
        }
    }
    for case in source["SelectionCases"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), usize::from(case["Opcode"] != 1438));
        for frame in frames {
            let mut packet = EntryPacket {
                class: 0,
                opcode: 1370,
                body: u32::from(row.level).to_le_bytes().to_vec(),
                compressed: false,
            };
            project_story_packet(
                &case["Globals"],
                Some(&row),
                case["HideStory"].as_bool().unwrap(),
                &mut packet,
            )
            .unwrap();
            compare_body(&packet, frame);
        }
    }
    println!(
        "NATIVE_STORY_DISPLAY_SOURCE_PASS selection=7 readers=40 hidden=true visible=true old-receipt=true level-clamp=true"
    );
}

struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 0 {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                &frame[7..11],
                &dof100_wire::checksum(&frame[11..]).to_le_bytes()
            );
        } else {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let size = 13 + body.len();
        let mut packet = vec![0; size];
        packet[0] = 1;
        packet[1..3].copy_from_slice(&opcode.to_le_bytes());
        packet[3..7].copy_from_slice(&(size as u32).to_le_bytes());
        packet[11..13].copy_from_slice(&self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet[13..].copy_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[..3] == [1, 125, 2] {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native story display barrier missing");
    }
}

fn check(client: &mut Client, case: &Value) {
    let opcode = case["Opcode"].as_u64().unwrap() as u16;
    let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
    let frames = client.exchange(opcode, &body);
    let actual: Vec<_> = frames
        .iter()
        .filter(|frame| frame[..3] == [0, 90, 5])
        .collect();
    let expected = case["Frames"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "{}", case["Name"]);
    if opcode == 4 {
        assert!(
            frames
                .iter()
                .any(|frame| frame[..3] == [1, 4, 0] && frame[16] == 1)
        );
    }
    if opcode == 1438 {
        assert!(frames.iter().all(|frame| frame[..3] != [0, 232, 1]));
    }
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(&actual[16..], &expected[16..], "{}", case["Name"]);
    }
}

#[test]
#[ignore = "native C4 and subsequent story digest TCP with isolated MySQL; GitHub Actions only"]
fn actual_native_story_display_selection_and_reselection_tcp() {
    let source = source();
    let cases = source["SelectionCases"].as_array().unwrap();
    let database = std::env::var("RUST_STORY_DISPLAY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_story_display_rust_")
            .is_some_and(
                |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
            )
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
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let owner = "story_selection";
    assert_eq!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":"fixture-only"})).unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status,
        200
    );
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "剧情选角",
    )
    .unwrap();
    let row = store
        .create_character(owner, &name, 0, 0, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":owner,"password":"fixture-only","mac":"aabbccddee70"})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    client.frame();
    client.exchange(585, &[&[0u8; 8][..], b"aabbccddee70"].concat());
    client.exchange(8, &[]);
    check(&mut client, &cases[0]);
    check(&mut client, &cases[1]);
    client.exchange(7, &[]);
    sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('client-view-settings',1,:payload)", params! {"payload"=>r#"{"Revision":1,"HideStory":false}"#}).unwrap();
    check(&mut client, &cases[2]);
    check(&mut client, &cases[3]);
    check(&mut client, &cases[4]);
    assert_eq!(
        store.world_globals().unwrap()["NativeOptions"][owner]["Characters"][row.id.to_string()]["StoryLevel"],
        row.level
    );
    client.exchange(7, &[]);
    check(&mut client, &cases[5]);
    check(&mut client, &cases[6]);
    drop(client);
    game.stop();
    println!(
        "NATIVE_STORY_DISPLAY_TCP_PASS selection=7 hidden=true visible=true post-entry=true receipt=true reselection=true"
    );
}
