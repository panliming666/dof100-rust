use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
#[path = "selection_packets.rs"]
mod packet_support;
const OWNER: &str = "cargo_legacy_test";
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn send(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut h = [0; 16];
    stream.read_exact(&mut h)?;
    let len = u32::from_le_bytes(h[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&len));
    let mut out = vec![0; len];
    out[..16].copy_from_slice(&h);
    stream.read_exact(&mut out[16..])?;
    Ok(out)
}
fn drain(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    drain_wait(stream, 1200)
}
fn drain_wait(stream: &mut TcpStream, idle_ms: u64) -> Vec<Vec<u8>> {
    let mut packets = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_millis(idle_ms)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(p) => packets.push(p),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return packets;
            }
            Err(e) => panic!("Unexpected TCP closure {e}"),
        }
    }
}
fn world(sql: &mut Conn) -> Value {
    let (rev, g): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    json!({"Revision":rev,"Globals":serde_json::from_str::<Value>(&g).unwrap(),"Role":serde_json::from_str::<Value>(&rows[0]).unwrap(),"Sibling":serde_json::from_str::<Value>(&rows[1]).unwrap()})
}
fn seed(sql: &mut Conn, initial: &Value, account: &Value) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    for (ordinal, row) in [&initial["Role"], &initial["Sibling"]]
        .into_iter()
        .enumerate()
    {
        let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"row"=>row.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn normalized(mut row: CharacterRecord) -> CharacterRecord {
    row.state_json = row.state().unwrap().to_string();
    row
}
fn assert_legacy(before: &Value, after: &Value, alias: i64) {
    assert_eq!(
        before["Globals"]["AccountFixedMaterialBlocks"],
        after["Globals"]["AccountFixedMaterialBlocks"]
    );
    assert!(
        after["Globals"]["AccountFixedMaterials"]
            .get(OWNER)
            .is_none()
    );
    for (name, canonical, legacy) in [("Role", 10, 7), ("Sibling", 2, 0)] {
        let inventory = row(&after[name]).state().unwrap()["inventory"]
            .as_array()
            .unwrap()
            .clone();
        let amount = |slot, item| {
            inventory
                .iter()
                .filter(|v| v[0].as_i64() == Some(slot) && v[1].as_i64() == Some(item))
                .map(|v| v[2].as_i64().unwrap())
                .sum::<i64>()
        };
        assert_eq!(amount(367, 3037), canonical);
        assert_eq!(amount(alias, 3262), legacy);
    }
}
fn connect(
    address: std::net::SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    now: u64,
) -> (TcpStream, Vec<Vec<u8>>) {
    assert_eq!(auth.login(br#"{"account":"cargo_legacy_test","password":"cargo-legacy-password","mac":"aabbccddee10"}"#,now).unwrap().status,200);
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream).unwrap();
    send(
        &mut stream,
        585,
        &[vec![0; 8], b"aabbccddee10".to_vec()].concat(),
    );
    send(&mut stream, 8, &[]);
    let roster = drain(&mut stream);
    (stream, roster)
}
fn compare_frame(mut got: Vec<u8>, expected: &[u8], label: &str) {
    // The source compressed wire uses its own header sentinel rather than
    // the ordinary uncompressed CRC. Compare that full header and the full
    // decompressed body through the established C4 source comparator.
    if got[15] == 1 {
        assert_eq!(expected[15], 1);
        assert_eq!(&got[7..11], &[1, 0, 0, 0]);
        packet_support::compare(got, expected, label);
        return;
    }
    // Only the sequence cursor differs because the source MemoryStream
    // starts after the authenticated handshake; retain both ordinary CRCs.
    assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
    if got[15] == 0 {
        got[11..13].copy_from_slice(&expected[11..13]);
        let checksum = dof100_wire::checksum(&got[11..]);
        got[7..11].copy_from_slice(&checksum.to_le_bytes());
    }
    packet_support::compare(got, expected, label);
}
fn compare_arad_random(
    op: u16,
    got: &[u8],
    expected: &[u8],
    snapshot: &dof100_native_host::store::NativeAccountSnapshot,
    source: &Value,
    now: i64,
) {
    use dof100_native_host::{
        arad_catalog::AradCatalog,
        arad_packets::AradOverview,
        arad_progress::{ObservedAradCampaignEntropy, advance_campaign_observed},
        arad_state::AradAccountState,
    };
    let actual = AradAccountState::read_native(
        snapshot.globals["AdventureAccounts"][OWNER]["AradState"].as_str(),
    )
    .unwrap();
    let original = AradAccountState::read_native(
        source["Globals"]["AdventureAccounts"][OWNER]["AradState"].as_str(),
    )
    .unwrap();
    let catalog = AradCatalog::pinned().unwrap();
    for state in [&actual, &original] {
        let entropy = ObservedAradCampaignEntropy {
            limit_region: Some(state.campaign.limit_region),
            daily_attributes: state.campaign.daily_attributes.clone(),
            formation: state.campaign.formation.clone(),
        };
        assert_eq!(
            state.campaign,
            advance_campaign_observed(&Default::default(), catalog, now, true, &entropy).unwrap()
        );
    }
    let canonical = |mut state: AradAccountState| {
        state.campaign.limit_region = 0;
        state.campaign.daily_attributes.clear();
        state.campaign.formation.clear();
        state
    };
    assert_eq!(canonical(actual.clone()), canonical(original.clone()));
    let render = |state: &AradAccountState| {
        let view = AradOverview {
            state,
            characters: &snapshot.characters,
            team_level: 0,
            team_coins: 0,
            today: i32::try_from(
                dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719162,
            )
            .unwrap(),
            region: 0,
        };
        if op == 1881 {
            view.progress(catalog)
        } else {
            view.conquest(catalog)
        }
        .unwrap()
    };
    assert_eq!(
        &expected[16..],
        render(&original),
        "Source random-dependent C4 packet from its durable state"
    );
    assert_eq!(
        &got[16..],
        render(&actual),
        "native random-dependent C4 packet from independently validated durable state"
    );
    assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
}
#[test]
#[ignore = "Actual source legacy alias C4 and physical MySQL guard; GitHub Actions only"]
fn actual_legacy_alias_c4_through_native_tcp() {
    let source_path = std::env::var("CSHARP_ACCOUNT_CARGO_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    let native_path = std::path::Path::new(&source_path).with_file_name("native-observed.json");
    let mut observations = Vec::new();
    let db = std::env::var("RUST_ACCOUNT_CARGO_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_cargo_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&db))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let mut compared = 0;
    let mut fixed_rejects = 0;
    for case in source["Cases"].as_array().unwrap() {
        let alias = case["AliasSlot"].as_i64().unwrap();
        let initial = &case["Initial"];
        seed(&mut sql, initial, &source["Account"]);
        let stable = world(&mut sql);
        let snapshot = store.account_snapshot(OWNER).unwrap();
        let selected = snapshot.characters.iter().find(|r| r.slot == 0).unwrap();
        for attempt in 0..8 {
            let mut changed = selected.clone();
            let mut globals = snapshot.globals.clone();
            let mut st = changed.state().unwrap();
            match attempt {
                0 => {
                    let row = st["inventory"]
                        .as_array_mut()
                        .unwrap()
                        .iter_mut()
                        .find(|v| v[0].as_i64() == Some(alias))
                        .unwrap();
                    row[2] = json!(6);
                }
                1 => {
                    st["equipment_lock"] = json!({(alias.to_string()):true});
                }
                2 => {
                    globals["AccountFixedMaterials"] = json!({(OWNER):{"Version":1,"Revision":0,"Counts":[0,0,0,0,12,7,0,0,0,0,0,0]}});
                }
                3 => {
                    globals["AccountFixedMaterialBlocks"]
                        .as_object_mut()
                        .unwrap()
                        .remove(OWNER);
                }
                4 => {
                    st["personal_cargo_items"] = json!([[0, 3262, 1]]);
                }
                5 => {
                    globals["AccountCargoItems"] = json!({(OWNER):json!({"Items":[[0,3262,1]],"Gold":0,"Capacity":1}).to_string()});
                }
                6 => {
                    globals["AccountCargoItems"] = json!({(OWNER):json!({"Items":[],"Attributes":"unverified","Gold":0,"Capacity":1}).to_string()});
                }
                7 => {
                    globals["AccountCargoItems"] = json!({(OWNER):json!({"Items":[[0,"3262",1]],"Attributes":{},"Gold":0,"Capacity":1}).to_string()});
                }
                _ => unreachable!(),
            }
            changed.state_json = st.to_string();
            assert!(
                matches!(
                    store.save_native_world_stage(&snapshot, &changed, &globals, true),
                    Err(StoreError::InvalidRecord)
                ),
                "actual guarded SQL attempt {attempt}"
            );
            assert_eq!(
                world(&mut sql),
                stable,
                "no partial blocked asset/world update"
            );
            fixed_rejects += 1;
        }
        let selections = case["Selections"].as_array().unwrap();
        let now = case["RosterNow"].as_u64().unwrap() * 1000;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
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
            clock.clone(),
        )
        .unwrap();
        let (mut peer, roster) = connect(address, &auth, now);
        let expect_roster = case["RosterFrames"].as_array().unwrap();
        let after_roster = world(&mut sql);
        observations.push(json!({"AliasSlot":alias,"NativeRosterFrames":roster.iter().map(|p|STANDARD.encode(p)).collect::<Vec<_>>(),"AfterRoster":after_roster}));
        std::fs::write(
            &native_path,
            serde_json::to_vec_pretty(&observations).unwrap(),
        )
        .unwrap();
        assert_eq!(
            roster.len(),
            expect_roster.len(),
            "complete actual source C8 roster frames"
        );
        let options = |p: &[u8]| p[0] == 0 && u16::from_le_bytes([p[1], p[2]]) == 173;
        assert_eq!(roster.iter().filter(|p| options(p)).count(), 1);
        for (index, (got, expected)) in roster.into_iter().zip(expect_roster).enumerate() {
            compare_frame(
                got,
                &STANDARD.decode(expected.as_str().unwrap()).unwrap(),
                &format!("legacy alias={alias} C8 frame={index}"),
            );
            compared += 1;
        }
        assert_legacy(initial, &after_roster, alias);
        for select in selections {
            let slot = select["Slot"].as_u64().unwrap() as u8;
            clock
                .0
                .store(select["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
            if slot == 1 {
                send(&mut peer, 7, &[]);
                let _ = drain(&mut peer);
            }
            let before = world(&mut sql);
            send(&mut peer, 4, &[slot, 0]);
            let got = drain_wait(&mut peer, 3500);
            assert!(
                got.iter()
                    .any(|f| f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 4 && f[16] == 1),
                "actual C4 successful for isolated alias {alias}:{slot}"
            );
            let stored = world(&mut sql);
            let exp = select["Frames"].as_array().unwrap();
            observations.push(json!({"AliasSlot":alias,"SelectedSlot":slot,
                "NativeBefore":before,"NativeAfter":stored,"NativeFrames":got.iter().map(|p|STANDARD.encode(p)).collect::<Vec<_>>()}));
            std::fs::write(
                &native_path,
                serde_json::to_vec_pretty(&observations).unwrap(),
            )
            .unwrap();
            if got.len() != exp.len() {
                let key = |frame: &[u8]| (frame[0], u16::from_le_bytes([frame[1], frame[2]]));
                let native_keys = got.iter().map(|frame| key(frame)).collect::<Vec<_>>();
                let source_keys = exp
                    .iter()
                    .map(|frame| key(&STANDARD.decode(frame.as_str().unwrap()).unwrap()))
                    .collect::<Vec<_>>();
                eprintln!("Native C4 frame keys alias={alias} slot={slot}: {native_keys:?}");
                eprintln!("Source C4 frame keys alias={alias} slot={slot}: {source_keys:?}");
            }
            assert_eq!(
                got.len(),
                exp.len(),
                "complete source C4 frame count {alias}:{slot}"
            );
            for (index, (got, exp)) in got.into_iter().zip(exp).enumerate() {
                let expected = STANDARD.decode(exp.as_str().unwrap()).unwrap();
                let op = u16::from_le_bytes([got[1], got[2]]);
                if got[0] == 0 && matches!(op, 1881 | 1969) {
                    assert_eq!(&got[..3], &expected[..3]);
                    compare_arad_random(
                        op,
                        &got,
                        &expected,
                        &store.account_snapshot(OWNER).unwrap(),
                        &select["After"],
                        select["Now"].as_i64().unwrap(),
                    );
                } else {
                    compare_frame(
                        got,
                        &expected,
                        &format!("alias={alias} slot={slot} frame={index}"),
                    );
                }
                compared += 1;
            }
            for key in ["Role", "Sibling"] {
                assert_eq!(
                    normalized(row(&stored[key])),
                    normalized(row(&select["After"][key])),
                    "physical Source role {alias}:{slot}:{key}"
                );
            }
            assert_eq!(
                stored["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                select["After"]["Revision"].as_i64().unwrap()
                    - select["Before"]["Revision"].as_i64().unwrap(),
                "real C4 source save boundaries"
            );
            assert_legacy(initial, &stored, alias);
        }
        drop(peer);
        game.stop();
    }
    assert_eq!(source["Cases"].as_array().unwrap().len(), 2);
    assert_eq!(fixed_rejects, 16);
    // Existing conflicting pool and misplaced non-alias item remain refused.
    for variant in 0..3 {
        let mut initial = source["Cases"][0]["Initial"].clone();
        if variant == 0 {
            initial["Globals"]["AccountFixedMaterials"] =
                json!({(OWNER):{"Version":1,"Revision":1,"Counts":[0,0,0,0,12,7,0,0,0,0,0,0]}});
        } else {
            let mut role = row(&initial["Role"]);
            let mut state = role.state().unwrap();
            let alias = state["inventory"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|v| v[1] == 3262)
                .unwrap();
            alias[0] = json!(if variant == 1 { 120 } else { 176 });
            role.state_json = state.to_string();
            initial["Role"] = serde_json::to_value(role).unwrap();
        }
        seed(&mut sql, &initial, &source["Account"]);
        let before = world(&mut sql);
        let now = source["Cases"][0]["Selections"][0]["Now"].as_u64().unwrap() * 1000;
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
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
            Arc::new(Clock(AtomicU64::new(now))),
        )
        .unwrap();
        let (mut peer, _) = connect(address, &auth, now);
        send(&mut peer, 4, &[0, 0]);
        let got = drain(&mut peer);
        assert!(
            got.iter().any(|f| f[0] == 1
                && u16::from_le_bytes([f[1], f[2]]) == 4
                && f[16..] == [0, 20, 0]),
            "unverified blocked shape never admitted"
        );
        assert_eq!(
            world(&mut sql),
            before,
            "no blocked migration or consumption on rejected C4"
        );
        drop(peer);
        game.stop();
    }
    let mut orphan = source["Cases"][0]["Initial"].clone();
    let orphan_id = "cargo_legacy_orphan";
    orphan["Globals"]["AccountFixedMaterialBlocks"][orphan_id] =
        json!("legacy or misplaced fixed material");
    seed(&mut sql, &orphan, &source["Account"]);
    let before = world(&mut sql);
    let hash = source["Account"]["PasswordHash"].as_str().unwrap();
    assert!(matches!(
        dof100_native_host::store::AccountRepository::create_account(
            store.as_ref(),
            orphan_id,
            hash,
            source["Cases"][0]["Selections"][0]["Now"].as_i64().unwrap()
        ),
        Err(StoreError::InvalidRecord)
    ));
    assert_eq!(
        world(&mut sql),
        before,
        "an orphan blocked marker cannot receive a new pool"
    );
    let created: Option<u8> = sql
        .exec_first(
            "SELECT 1 FROM cn100_accounts WHERE account_id=:id",
            params! {"id"=>orphan_id},
        )
        .unwrap();
    assert!(
        created.is_none(),
        "no new owner row or pool from a rejected account creation"
    );
    println!(
        "NATIVE_LEGACY_ALIAS_SELECTION_CSHARP_PASS frames={compared} selections=4 fixed_guard_rejects={fixed_rejects} unsafe_shape_rejects=3 orphan_block_reject=1"
    );
}
