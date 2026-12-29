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

#[path = "support/observed_arad.rs"]
mod observed_arad;

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn client(stream: &mut TcpStream, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = [0; 16];
    stream.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut packet = vec![0; size];
    packet[..16].copy_from_slice(&head);
    stream.read_exact(&mut packet[16..])?;
    Ok(packet)
}
fn silence(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_millis(350)))
        .unwrap();
    let error = frame(stream).unwrap_err();
    assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}
fn barrier(stream: &mut TcpStream, selected: bool, discard_setup_frames: bool) {
    client(stream, 637, &[]);
    loop {
        let packet = frame(stream).expect("actual read-only C637 completion barrier");
        if packet[0] == 1 && u16::from_le_bytes(packet[1..3].try_into().unwrap()) == 637 {
            let expected: &[u8] = if selected { &[0, 1, 0] } else { &[1, 0] };
            assert_eq!(&packet[16..], expected, "source C637 selected/roster ACK");
            break;
        }
        assert!(
            discard_setup_frames,
            "extra packet before the command completion barrier"
        );
    }
    silence(stream);
}
fn install(sql: &mut Conn, checkpoint: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in checkpoint["Accounts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)", params! {"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    for (ordinal, raw) in checkpoint["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    for document in checkpoint["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)", params! {"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}
fn checkpoint(sql: &mut Conn, expected: &Value) {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&globals).unwrap(),
        expected["Globals"]
    );
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(rows.len(), expected["Rows"].as_array().unwrap().len());
    for (actual, expected) in rows.into_iter().zip(expected["Rows"].as_array().unwrap()) {
        let mut actual: CharacterRecord = serde_json::from_str(&actual).unwrap();
        let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "complete physical state"
        );
        actual.state_json = expected.state_json.clone();
        assert_eq!(actual, expected, "complete role metadata");
    }
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(
        accounts
            .into_iter()
            .map(|raw| serde_json::from_str::<Value>(&raw).unwrap())
            .collect::<Vec<_>>(),
        *expected["Accounts"].as_array().unwrap()
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        expected["Documents"].as_array().unwrap().len()
    );
    for ((key, revision, payload), expected) in documents
        .into_iter()
        .zip(expected["Documents"].as_array().unwrap())
    {
        assert_eq!(key, expected["Key"].as_str().unwrap());
        assert_eq!(revision, expected["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            expected["Payload"]
        );
    }
}

// Private fixture values stay private. Only independent commit counts and a
// closed set of structural difference categories reach the Actions console.
fn entry_difference(sql: &mut Conn, fixture: &Value) {
    let expected = &fixture["AfterEntry"];
    let before = fixture["AfterRoster"]["Revision"].as_i64().unwrap();
    let (revision, raw): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    println!(
        "PERSONAL_CARGO_SWAP_ENTRY_COMMITS source={} rust={}",
        expected["Revision"].as_i64().unwrap() - before,
        revision - before
    );
    let mut actual: Value = serde_json::from_str(&raw).unwrap();
    let mut source = expected["Globals"].clone();
    let owner = fixture["Owner"].as_str().unwrap();
    let mut actual_account = actual["AdventureAccounts"][owner].clone();
    let mut source_account = source["AdventureAccounts"][owner].clone();
    fn kind(value: Option<&Value>) -> &'static str {
        match value {
            None => "missing",
            Some(Value::Null) => "null",
            Some(Value::Bool(_)) => "bool",
            Some(Value::Number(_)) => "number",
            Some(Value::String(_)) => "string",
            Some(Value::Array(_)) => "array",
            Some(Value::Object(_)) => "object",
        }
    }
    // Names are a closed source-declared schema, never fixture account keys.
    // Only changed-field booleans/types and parsed-JSON equality are public.
    for name in [
        "Retired",
        "Extra",
        "Capsule",
        "Display",
        "CapsuleWeek",
        "Redeemed",
        "Settled",
        "Crystals",
        "Month",
        "Purchases",
        "LoginDay",
        "LoginDays",
        "CreatedDate",
        "MasteryByCharacter",
        "Glory",
        "Coins",
        "ChallengeState",
        "AradState",
        "Materials",
        "Record",
        "WeeklyDungeons",
        "FeaturedChallenge",
        "EliteState",
        "RevelationWeek",
        "RevelationRewards",
        "SongWeek",
        "SongEarned",
        "RevelationEntries",
        "HopeAlbumWeek",
        "PalacePurchases",
        "TreeQuests",
        "SanctuaryQuests",
        "SanctuaryDay",
        "SanctuaryEntries",
        "SanctuaryKills",
        "NeoQuests",
        "Expedition",
        "Emotes",
        "FestivalRaidWins",
        "RecommendedWins",
        "JourneyDismantled",
        "EpicPieces",
        "UniqueGauge",
    ] {
        let left = actual_account.get(name);
        let right = source_account.get(name);
        if left != right {
            let parsed_left = left
                .and_then(Value::as_str)
                .and_then(|text| serde_json::from_str::<Value>(text).ok());
            let parsed_right = right
                .and_then(Value::as_str)
                .and_then(|text| serde_json::from_str::<Value>(text).ok());
            let parsed_equal = parsed_left.is_some() && parsed_left == parsed_right;
            println!(
                "PERSONAL_CARGO_SWAP_ENTRY_ADVENTURE {name} changed=1 source={} rust={} parsed={}",
                kind(right),
                kind(left),
                u8::from(parsed_equal)
            );
            if name == "ChallengeState" {
                let normalize = |mut data: Option<Value>| {
                    if let Some(finished) = data
                        .as_mut()
                        .and_then(|v| v.get_mut("Finished"))
                        .and_then(Value::as_object_mut)
                    {
                        for value in finished.values_mut() {
                            *value = serde_json::json!(0);
                        }
                    }
                    data
                };
                let only_finished_time =
                    parsed_left.is_some() && normalize(parsed_left) == normalize(parsed_right);
                println!(
                    "PERSONAL_CARGO_SWAP_ENTRY_ADVENTURE FinishedTimesOnly changed={} source=bool rust=bool parsed=0",
                    u8::from(only_finished_time)
                );
            }
        }
        if let Some(fields) = actual_account.as_object_mut() {
            fields.remove(name);
        }
        if let Some(fields) = source_account.as_object_mut() {
            fields.remove(name);
        }
    }
    if actual_account != source_account {
        println!(
            "PERSONAL_CARGO_SWAP_ENTRY_ADVENTURE OtherFields changed=1 source=object rust=object parsed=0"
        );
    }
    let mut actual_others = actual["AdventureAccounts"].clone();
    let mut source_others = source["AdventureAccounts"].clone();
    if let Some(fields) = actual_others.as_object_mut() {
        fields.remove(owner);
    }
    if let Some(fields) = source_others.as_object_mut() {
        fields.remove(owner);
    }
    if actual_others != source_others {
        println!(
            "PERSONAL_CARGO_SWAP_ENTRY_ADVENTURE OtherOwners changed=1 source=object rust=object parsed=0"
        );
    }
    for (label, names) in [
        ("adventure", &["AdventureAccounts"][..]),
        ("wallet", &["AccountCera"][..]),
        (
            "fixed",
            &["AccountFixedMaterials", "AccountFixedMaterialBlocks"][..],
        ),
        (
            "guild",
            &[
                "Guilds",
                "GuildCircles",
                "GuildApplications",
                "GuildInvitations",
            ][..],
        ),
        ("cargo", &["AccountCargoItems", "AccountCargoCapacity"][..]),
        ("options", &["NativeOptions"][..]),
    ] {
        let changed = names
            .iter()
            .any(|name| actual.get(*name) != source.get(*name));
        println!(
            "PERSONAL_CARGO_SWAP_ENTRY_WORLD {label}={}",
            u8::from(changed)
        );
        for name in names {
            actual.as_object_mut().unwrap().remove(*name);
            source.as_object_mut().unwrap().remove(*name);
        }
    }
    println!(
        "PERSONAL_CARGO_SWAP_ENTRY_WORLD other={}",
        u8::from(actual != source)
    );
    let actual: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let actual: Vec<CharacterRecord> = actual
        .into_iter()
        .map(|raw| serde_json::from_str(&raw).unwrap())
        .collect();
    let source: Vec<CharacterRecord> = expected["Rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|raw| serde_json::from_value(raw.clone()).unwrap())
        .collect();
    let mut metadata = 0;
    for (actual, source) in actual.iter().zip(&source) {
        let mut view = actual.clone();
        view.state_json = source.state_json.clone();
        metadata += usize::from(view != *source);
    }
    println!(
        "PERSONAL_CARGO_SWAP_ENTRY_ROLES count={} metadata={metadata}",
        u8::from(actual.len() != source.len())
    );
    for key in [
        "inventory",
        "equipment",
        "skills",
        "sp_spent",
        "exp",
        "fatigue",
        "fatigue_day",
        "avatar_inventory",
        "ex_equip_slot_stat",
        "personal_cargo_items",
        "durability",
        "unsealed",
        "equipment_craft",
        "change_ability",
        "collect_box",
        "gm_room_fatigue",
    ] {
        let changed = actual
            .iter()
            .zip(&source)
            .filter(|(actual, source)| {
                actual.state().unwrap().get(key) != source.state().unwrap().get(key)
            })
            .count();
        println!("PERSONAL_CARGO_SWAP_ENTRY_STATE {key}={changed}");
    }
}

#[test]
#[ignore = "full actual C# C19 dispatch versus native TCP; run after swap SQL schema setup, Actions only"]
fn actual_csharp_personal_cargo_swap_positive_pool_and_stale_token_through_tcp() {
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=0");
    let raw =
        std::fs::read(std::env::var("CSHARP_PERSONAL_CARGO_SWAP_SOURCE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    let fixture = &source["Network"];
    assert_eq!(fixture["Commands"].as_array().unwrap().len(), 6);
    let owner = std::env::var("RUST_PERSONAL_CARGO_TEST_ACCOUNT").unwrap() + "_tcp";
    assert_eq!(fixture["Owner"], owner);
    let database = std::env::var("RUST_PERSONAL_CARGO_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_personal_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_PERSONAL_CARGO_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_PERSONAL_CARGO_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PERSONAL_CARGO_TEST_MAC").unwrap();
    assert!(
        user.starts_with("cn100_audit_")
            && password.len() == 48
            && login_password.len() == 48
            && mac.len() == 12
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::open(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    install(&mut sql, &fixture["Initial"]);
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=1");
    let now = fixture["InitialNowMillis"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":owner,"password":login_password,"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=2");
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock_and_arad_entropy(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &fixture["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=3");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream).unwrap();
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=4");
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=5");
    barrier(&mut stream, false, true);
    println!("FIXTURE_CHECKPOINT cargo_swap_tcp index=6");
    checkpoint(&mut sql, &fixture["AfterRoster"]);
    println!("PERSONAL_CARGO_SWAP_TCP_CASE entry-c4");
    client(&mut stream, 4, &[0, 0]);
    barrier(&mut stream, true, true);
    entry_difference(&mut sql, fixture);
    checkpoint(&mut sql, &fixture["AfterEntry"]);
    let mut frames = 0;
    for case in fixture["Commands"].as_array().unwrap() {
        println!(
            "PERSONAL_CARGO_SWAP_TCP_CASE {}",
            case["Name"].as_str().unwrap()
        );
        clock
            .0
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        if case["Reselect"].as_bool().unwrap() {
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 4, &[0, 0]);
            barrier(&mut stream, true, true);
        }
        checkpoint(&mut sql, &case["BeforeExternal"]);
        for step in case["ExternalSteps"].as_array().unwrap() {
            let delta = step["Delta"].as_i64().unwrap();
            assert!(matches!(delta, -1 | 1));
            let before = store.account_snapshot(&owner).unwrap();
            let sibling = before
                .characters
                .iter()
                .find(|r| i64::from(r.id) == step["Character"].as_i64().unwrap())
                .unwrap();
            assert_eq!(sibling.slot, 1);
            let mut globals = before.globals.clone();
            let pool = &mut globals["AccountFixedMaterials"][&owner];
            let held = pool["Counts"][0].as_i64().unwrap();
            pool["Counts"][0] = serde_json::json!(held + delta);
            pool["Revision"] = serde_json::json!(pool["Revision"].as_i64().unwrap() + 1);
            store
                .save_native_world_stage(&before, sibling, &globals, true)
                .unwrap();
            checkpoint(&mut sql, &step["After"]);
        }
        if case["Name"] == "stale-fixed-version" {
            assert!(case["RawMatchesCurrent"].as_bool().unwrap());
            assert_ne!(case["SelectedFixedRevision"], case["CurrentFixedRevision"]);
            assert_eq!(case["ExternalSteps"].as_array().unwrap().len(), 2);
        }
        checkpoint(&mut sql, &case["Before"]);
        client(
            &mut stream,
            case["Opcode"].as_u64().unwrap() as u16,
            &bytes(&case["Body"]),
        );
        for expected in case["Frames"].as_array().unwrap() {
            let expected = bytes(expected);
            let actual = frame(&mut stream).unwrap();
            assert_eq!(&actual[..7], &expected[..7], "source frame kind/length");
            assert_eq!(&actual[13..], &expected[13..], "complete source payload");
            assert_eq!(
                dof100_wire::checksum(&actual[11..]).to_le_bytes(),
                actual[7..11]
            );
            frames += 1;
        }
        barrier(&mut stream, true, false);
        checkpoint(&mut sql, &case["After"]);
    }
    drop(stream);
    server.stop();
    assert!(frames >= 9);
    println!("RUST_PERSONAL_CARGO_SWAP_TCP_SOURCE_PASS commands=6 frames={frames}");
}
