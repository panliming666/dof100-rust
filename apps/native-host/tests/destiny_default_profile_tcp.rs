// Detached F219 actual proof consumer, to be wired only when the dedicated
// current-owner C4 display-only publisher is independently admitted.
include!("ordinary_owned_reconnect_tcp.rs");

use dof100_native_host::{
    activity_control::ActivityControl,
    journey_schedule::JourneySchedule,
    store::{AccountRecord, CharacterRecord},
};
use mysql::params;
use std::path::PathBuf;

fn destiny_payload(frame: &[u8]) -> Vec<u8> {
    assert!(frame.len() >= 16);
    match frame[15] {
        0 => frame[16..].to_vec(),
        1 => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .take(2_097_153)
                .read_to_end(&mut out)
                .unwrap();
            assert!(out.len() <= 2_097_152);
            out
        }
        _ => panic!("unexpected source frame encoding"),
    }
}

fn configure_destiny(control: &ActivityControl, enabled: bool) {
    let old = control.read().unwrap();
    let changes = old
        .events
        .iter()
        .cloned()
        .map(|mut entry| {
            entry.enabled = enabled && entry.id == 4171;
            entry
        })
        .collect::<Vec<_>>();
    let next = control
        .update_validated(old.revision, enabled, &changes, |candidate| {
            let raw = serde_json::to_string(candidate).map_err(std::io::Error::other)?;
            JourneySchedule::from_shared_json(&raw).map(|_| ())
        })
        .unwrap();
    assert!(next.revision == old.revision + 1 && next.enabled(4171) == enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 4171));
}

fn source_observations(receipt: &Value) -> &[Value] {
    let cases = receipt["Observations"].as_array().unwrap();
    let expected = [
        "closed-high",
        "closed-low",
        "visible-high",
        "visible-low",
        "visible-high-reselect",
        "closed-again",
    ];
    assert!(cases.len() == expected.len());
    for (case, label) in cases.iter().zip(expected) {
        assert!(case["Label"] == label);
        let positive = matches!(label, "visible-high" | "visible-high-reselect");
        assert!(case["SelectionProfileCount"] == u32::from(positive));
        assert!(case["ReadinessProfileCount"] == 0);
        assert!(case["Profile"].is_string() == positive);
        let order = case["SelectionOrder"].as_array().unwrap();
        let idx = case["SelectionAckIndex"].as_u64().unwrap() as usize;
        assert!(order[idx] == json!({"Class":1,"Opcode":4}));
        let positions = order
            .iter()
            .enumerate()
            .filter(|(_, x)| **x == json!({"Class":0,"Opcode":2055}))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert!(case["SelectionProfileIndices"] == json!(positions));
        assert!(positions.len() == usize::from(positive) && (!positive || positions[0] > idx));
        assert!(
            case["ReadinessOrder"]
                .as_array()
                .unwrap()
                .iter()
                .all(|x| *x != json!({"Class":0,"Opcode":2055}))
        );
    }
    cases
}

fn no_own_destiny(image: &Value, owner: &str) {
    let docs = image["Documents"].as_array().unwrap();
    if let Some(doc) = docs.iter().find(|d| d["Key"] == "auction-mailbox") {
        let raw = doc["Raw"].as_str().unwrap();
        let value: Value = serde_json::from_str(raw).unwrap();
        assert!(value["Festivals"][owner].get("Destiny").is_none());
    }
    let globals: Value = serde_json::from_str(image["Globals"].as_str().unwrap()).unwrap();
    if let Some(festival) = globals["AdventureAccounts"][owner]["Materials"].get("Festival") {
        assert!(
            festival
                .as_object()
                .unwrap()
                .values()
                .all(|v| v.as_i64() == Some(0))
        );
    }
}

fn own_assets(image: &Value, owner: &str) -> Vec<Value> {
    let mut result = Vec::new();
    for raw in image["Characters"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        assert!(row.account_id == owner);
        let state = row.state().unwrap();
        result.push(
            json!({"Id":row.id,"Gold":state["gold"],"Cera":state["cera"],"Bag":state["inventory"]}),
        );
    }
    result
}

struct VisibleSelection {
    visibility: Vec<Vec<u8>>,
}

fn verify_selection(
    selection: &[Vec<u8>],
    readiness: &[Vec<u8>],
    source: &Value,
) -> VisibleSelection {
    let ack = selection
        .iter()
        .position(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
        .expect("actual native C4 ACK");
    let indices = selection
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 0 && op(f) == 2055)
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    let ready = readiness
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2055)
        .count();
    assert!(indices.len() == source["SelectionProfileCount"].as_u64().unwrap() as usize);
    assert!(ready == 0 && source["ReadinessProfileCount"] == 0);
    if let Some(&i) = indices.first() {
        assert!(i > ack);
        let body = destiny_payload(&selection[i]);
        let expected = STANDARD
            .decode(source["Profile"].as_str().unwrap())
            .unwrap();
        assert!(
            body.len() == 178 && body == expected,
            "current native/source original N2055 entire body"
        );
    }
    // Native generic visibility must not change when only the dedicated
    // display-only 4171 scope is toggled; compare same original selected role.
    VisibleSelection {
        visibility: selection
            .iter()
            .filter(|f| f[0] == 0 && op(f) == 108)
            .map(|f| destiny_payload(f))
            .collect(),
    }
}

#[test]
#[ignore = "actual original generated own fixture and isolated native current C4; pending runtime integration"]
fn actual_native_own_destiny_default_c4_profile() {
    let required =
        |name: &str| std::env::var(name).expect("isolated source/native environment only");
    let source: Value =
        serde_json::from_slice(&std::fs::read(required("F219_SOURCE_RECEIPT")).unwrap()).unwrap();
    assert!(source["SourceCommit"] == "fd72e69992bcdf9cf46257469944832420df8a28");
    assert!(source["RustCommit"] == required("RUST_COMMIT") && source["Complete"] == true);
    assert!(
        source["Scope"] == "original-private-destiny-default-profile-read"
            && source["ControlledLevelOnly"] == true
            && source["ExplicitDisposableVisibility"] == true
            && source["NoGrant"] == true
            && source["NoRun"] == true
    );
    let cases = source_observations(&source);
    let owner = required("F219_OWNER");
    let password = required("F219_PASSWORD");
    let mac = required("F219_MAC");
    let database = required("F219_NATIVE_DATABASE");
    let user = required("F219_SQL_USER");
    let sql_password = required("F219_SQL_PASSWORD");
    assert!(temporary(&owner, "f219_", 12) && source["Owner"] == owner);
    assert!(temporary(&password, "", 48) && temporary(&mac, "", 12));
    assert!(temporary(&user, "cn100_f219_", 12) && temporary(&sql_password, "", 48));
    assert!(
        database
            .strip_prefix("dnf100_f219_destiny_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let private = PathBuf::from(required("F219_NATIVE_PRIVATE"));
    assert!(private.is_absolute() && private.is_dir());
    let file = private.join("native-activities.json");
    assert!(!file.exists());
    let control = ActivityControl::new(&file);
    configure_destiny(&control, false);

    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                sql_password.clone(),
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
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(sql_password)),
    )
    .unwrap();
    assert!(
        snapshot(&mut sql)["Accounts"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let initial = &source["Initial"];
    let accounts = initial["Accounts"].as_array().unwrap();
    let characters = initial["Characters"].as_array().unwrap();
    assert!(accounts.len() == 1 && characters.len() == 2);
    let account: AccountRecord = serde_json::from_value(accounts[0].clone()).unwrap();
    assert!(account.id == owner);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account.id,"json"=>accounts[0].to_string()},
    )
    .unwrap();
    let mut original_rows = Vec::new();
    for (ordinal, value) in characters.iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(value.clone()).unwrap();
        assert!(row.account_id == owner);
        assert!(matches!(
            (row.slot, row.level, row.job),
            (0, 100, 0) | (1, 1, 2)
        ));
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal,"json"=>value.to_string()}).unwrap();
        original_rows.push(row);
    }
    assert!(
        original_rows[0].id != original_rows[1].id
            && original_rows.iter().any(|r| r.slot == 0)
            && original_rows.iter().any(|r| r.slot == 1)
    );
    // Only exact original generated private initial documents; the source
    // fixture never contains an owned Destiny book, rewards or active run.
    for doc in initial["Documents"].as_array().unwrap() {
        let raw = doc["Raw"].as_str().unwrap();
        if doc["Key"] == "auction-mailbox" {
            let v: Value = serde_json::from_str(raw).unwrap();
            assert!(v["Festivals"][&owner].get("Destiny").is_none());
        }
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:raw)",
            params!{"key"=>doc["Key"].as_str().unwrap(),"rev"=>doc["Revision"].as_i64().unwrap(),"raw"=>raw}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
    let initial_native = snapshot(&mut sql);
    let assets = own_assets(&initial_native, &owner);
    no_own_destiny(&initial_native, &owner);

    let clock = Arc::new(SystemHostClock);
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth_host = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock,
        Some(file),
    )
    .unwrap();
    let mut baseline = [None, None];
    for (index, case) in cases.iter().enumerate() {
        if index == 2 {
            configure_destiny(&control, true);
        }
        if index == 5 {
            configure_destiny(&control, false);
        }
        let slot = if matches!(index, 1 | 3) { 1 } else { 0 };
        println!(
            "NATIVE_F219_DEFAULT_STAGE:{}",
            match index {
                0 => "closed-high",
                1 => "closed-low",
                2 => "visible-high",
                3 => "visible-low",
                4 => "visible-high-reselect",
                5 => "closed-again",
                _ => "unexpected",
            }
        );
        let row = original_rows.iter().find(|r| r.slot == slot).unwrap();
        assert!(case["Role"] == row.id && case["Level"] == row.level);
        let before = snapshot(&mut sql);
        let mut peer = authenticated(auth_address, address, &owner, &password, &mac);
        let selected = peer.exchange(4, &slot.to_le_bytes());
        let ready = peer.exchange(1715, &[0; 16]);
        assert!(game.is_online(row.id).unwrap());
        let visibility = verify_selection(&selected, &ready, case).visibility;
        if let Some(expected) = &baseline[usize::from(slot)] {
            assert!(
                *expected == visibility,
                "dedicated own default read did not alter N108"
            );
        } else {
            baseline[usize::from(slot)] = Some(visibility);
        }
        retire(peer, &game, row.id, 0);
        let after = snapshot(&mut sql);
        assert!(
            own_assets(&after, &owner) == assets,
            "actual generated own assets unchanged"
        );
        no_own_destiny(&after, &owner);
        // Initial closed roles may legitimately record their normal login.
        // Subsequent same-day warm selection has no new activity mutation.
        if index >= 2 {
            assert!(
                case["Before"] == case["After"],
                "original warm current-role default read no physical write"
            );
            assert!(
                before == after,
                "warm current-role default read no physical write"
            );
        }
    }
    game.stop();
    auth_host.stop();
    println!(
        "NATIVE_F219_DEFAULT_C4_PASS original_stage=1 default178=2 readiness=0 closed=3 low=1 reselect=1 no_book_grant_write=true"
    );
}
