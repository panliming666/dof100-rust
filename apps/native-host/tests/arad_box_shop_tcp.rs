use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

struct Clock(AtomicU64, AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.1.load(Ordering::SeqCst) as i64)
    }
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn try_frame(&mut self) -> io::Result<Vec<u8>> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head)?;
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..])?;
        if frame[15] == 1 {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                dof100_wire::checksum(&frame[11..])
            );
        }
        Ok(frame)
    }
    fn frame(&mut self) -> Vec<u8> {
        self.try_frame().unwrap()
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        // Real native dispatcher barrier. The previous request and its
        // common post-dispatch have run before C637 can be accepted.
        self.send(637, &[]);
        self.until_barrier()
    }
    fn until_barrier(&mut self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[0] == 1 && op(&frame) == 637 {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native C637 barrier missing");
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn http_login(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(
        stream,
        "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    reply
}

fn snapshot(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({
        "Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,
        "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()
    })
}
fn seed(sql: &mut Conn, source: &Value) {
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let account: AccountRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{
            "id"=>&account.id,"ordinal"=>ordinal as i32,"row"=>raw
        }).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let row: CharacterRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{
            "id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>raw
        }).unwrap();
    }
    for document in initial["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:raw)",params!{
            "key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"raw"=>document["Raw"].as_str().unwrap()
        }).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{
        "revision"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()
    }).unwrap();
    assert!(snapshot(sql) == *initial, "exact original physical seed");
}
fn compare_frame(actual: &[u8], source: &Value) {
    let mut expected = decode(source);
    // Every actual connection frame's sequence and checksum were checked
    // independently in Client::frame. The original session has its own
    // sequence; substitute that difference only, preserving all other bytes.
    if actual[15] == 1 {
        use flate2::read::ZlibDecoder;
        assert_eq!(expected[15], 1);
        let decompress = |f: &[u8]| {
            let mut output = Vec::new();
            ZlibDecoder::new(&f[16..]).read_to_end(&mut output).unwrap();
            output
        };
        assert_eq!(
            decompress(actual),
            decompress(&expected),
            "actual N108 inflated body"
        );
        assert_eq!(&actual[..3], &expected[..3]);
        return;
    }
    assert_eq!(actual[15], 0);
    assert_eq!(expected[15], 0);
    expected[11..13].copy_from_slice(&actual[11..13]);
    let checksum = dof100_wire::checksum(&expected[11..]);
    expected[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert!(actual == expected, "actual sealed purchase frame mismatch");
}

fn connect(auth_address: SocketAddr, game_address: SocketAddr, source: &Value) -> Client {
    assert_eq!(source["Index"], 0);
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    assert!(
        source["Account"] == account,
        "expected generated fixture identity"
    );
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    let reply = http_login(auth_address, &body);
    assert!(
        reply == decode(&source["Response"]),
        "actual synthetic HTTP login"
    );
    let stream = TcpStream::connect(game_address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(client.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    client.send(585, &report);
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        client
            .exchange(1, &mid)
            .iter()
            .any(|frame| frame[0] == 1 && op(frame) == 1 && frame[16] == 1)
    );
    let roster = client.exchange(8, &[]);
    assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
    client
}

fn scope(frame: &[u8], opcode: u16) -> bool {
    (frame[0] == 1 && op(frame) == opcode)
        || (frame[0] == 0
            && matches!(
                op(frame),
                13 | 14
                    | 1331
                    | 1337
                    | 1763
                    | 1765
                    | 488
                    | 1878
                    | 1879
                    | 1880
                    | 1881
                    | 1882
                    | 1883
                    | 1884
                    | 1970
                    | 1969
            ))
}

fn world(snap: &Value) -> Value {
    serde_json::from_str(snap["Globals"].as_str().unwrap()).unwrap()
}

fn role_state(snap: &Value) -> Value {
    let role: CharacterRecord =
        serde_json::from_str(snap["Characters"][0].as_str().unwrap()).unwrap();
    assert_eq!(role.level, 1, "natural level-one role");
    role.state().unwrap()
}

fn count_box(state: &Value) -> i64 {
    state["inventory"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row[1] == 10_316_425)
        .map(|row| row[2].as_i64().unwrap())
        .sum()
}

fn check_heroes(frame: &[u8], region: u8) {
    assert_eq!((frame[0], op(frame)), (0, 1880));
    let count = u32::from_le_bytes(frame[20..24].try_into().unwrap()) as usize;
    assert!(count > 0);
    assert_eq!(frame.len(), 24 + 69 * count);
    for row in frame[24..].chunks_exact(69) {
        assert_eq!(row[0], region);
    }
}

fn gear_role(snapshot: &Value) -> CharacterRecord {
    let rows = snapshot["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    serde_json::from_str(rows[0].as_str().unwrap()).unwrap()
}

fn existing_gear_hero(snapshot: &Value, owner: &str, id: u16) -> (Value, i64) {
    let data = world(snapshot);
    let account = &data["AdventureAccounts"][owner];
    let arad: Value = serde_json::from_str(account["AradState"].as_str().unwrap()).unwrap();
    let heroes = arad["Roster"]["Heroes"].as_array().unwrap();
    let own: Vec<_> = heroes
        .iter()
        .filter(|hero| hero["Id"].as_u64() == Some(u64::from(id)))
        .collect();
    assert_eq!(own.len(), 1, "actual existing owner hero");
    let power = own[0]["BasePower"].as_i64().unwrap();
    assert!(account["Coins"] == 0 && arad["TutorialGift"] == false);
    assert!(
        arad["Campaign"]["Day"].as_i64().unwrap() >= 0 && arad["Campaign"]["Runs"] == json!([])
    );
    (arad, power)
}

fn compare_gear_case(
    client: &mut Client,
    sql: &mut Conn,
    source: &Value,
    step: &Value,
    owner: &str,
) {
    let name = step["Name"].as_str().unwrap();
    let weapon_only = source["OrdinaryWeaponHeroPower"] == true;
    let equip = name == "ordinary-reequip";
    let rejected = matches!(name, "ordinary-repeat" | "ordinary-reequip-repeat");
    assert!(
        matches!(name, "ordinary-unequip" | "ordinary-repeat")
            || weapon_only && matches!(name, "ordinary-reequip" | "ordinary-reequip-repeat")
    );
    println!("ARAD_GEAR_HERO_CASE {name}");
    let before = snapshot(sql);
    let own = gear_role(&before);
    assert!(own.account_id == owner && own.level == 1 && own.job == 2);
    let source_role = gear_role(&step["Before"]);
    assert!(
        source_role.id == own.id && source_role.account_id == owner && source_role.job == own.job
    );
    println!("ARAD_GEAR_HERO_CHECK {name} existing");
    let (mut old_arad, old_power) = existing_gear_hero(&before, owner, own.id);
    let (source_arad, source_power) = existing_gear_hero(&step["Before"], owner, own.id);
    assert_eq!(source_power, step["PowerBefore"].as_i64().unwrap());
    assert!(old_arad["Campaign"]["Day"] == source_arad["Campaign"]["Day"]);
    let part = source["Part"].as_i64().unwrap();
    let item = u32::try_from(source["Item"].as_u64().unwrap()).unwrap();
    let destination = source["Destination"].as_i64().unwrap();
    assert!(
        destination >= 3
            && if weapon_only {
                part == 11
            } else {
                (12..=16).contains(&part)
            }
    );
    let catalog = dof100_native_host::arad_catalog::AradCatalog::pinned().unwrap();
    let item_power = i64::from(catalog.item_power(item));
    assert!(item_power > 0 && source["CatalogPower"] == item_power);
    if weapon_only {
        assert!(source["ControlledPreheld"] == true && item_power == 6);
    }
    let before_state = role_state(&before);
    assert!(before_state["grow_type"] == 1 && role_state(&step["Before"])["grow_type"] == 1);
    if name == "ordinary-unequip" {
        assert!(old_power >= item_power);
        assert!(
            before_state["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row[0] != destination)
        );
        assert_eq!(
            before_state["equipment"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| { row[0] == part && row[1].as_u64() == Some(u64::from(item)) })
                .count(),
            1
        );
    } else if equip {
        let held: Vec<_> = before_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row[0] == destination)
            .collect();
        assert_eq!(held.len(), 1);
        assert!(held[0][1].as_u64() == Some(u64::from(item)) && held[0][2] == 1);
        assert!(
            before_state["equipment"]
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row[0] != part)
        );
    }
    assert_eq!(step["Opcode"], 19);
    let actual = client.exchange(19, &decode(&step["Body"]));
    let expected = step["Frames"].as_array().unwrap();
    println!("ARAD_GEAR_HERO_CHECK {name} signals");
    if weapon_only {
        assert!(!actual.iter().any(|f| f[0] == 0 && op(f) == 1331));
    }
    assert_eq!(actual.len(), expected.len());
    for (frame, want) in actual.iter().zip(expected) {
        compare_frame(frame, want);
    }
    let ack = actual
        .iter()
        .position(|f| f[0] == 1 && op(f) == 19 && f.get(16) == Some(&1));
    let members = actual.iter().position(|f| f[0] == 0 && op(f) == 1880);
    let presets = actual.iter().position(|f| f[0] == 0 && op(f) == 1879);
    let after = snapshot(sql);
    let role = gear_role(&after);
    assert!(role.id == own.id && role.account_id == owner);
    println!("ARAD_GEAR_HERO_CHECK {name} physical");
    let (new_arad, new_power) = existing_gear_hero(&after, owner, own.id);
    let (source_after, source_next_power) = existing_gear_hero(&step["After"], owner, own.id);
    assert_eq!(source_next_power, step["PowerAfter"].as_i64().unwrap());
    assert!(new_arad["Campaign"]["Day"] == source_after["Campaign"]["Day"]);
    if rejected {
        assert!(ack.is_none() && members.is_none() && presets.is_none());
        assert!(
            actual
                .iter()
                .any(|f| f[0] == 1 && op(f) == 19 && f.get(16) == Some(&0))
        );
        assert!(old_power == new_power && source_power == source_next_power);
        assert!(before == after && step["Before"] == step["After"]);
        return;
    }
    let (ack, members, presets) = (ack.unwrap(), members.unwrap(), presets.unwrap());
    assert!(ack < members && members + 1 == presets && presets + 1 == actual.len());
    assert_eq!(
        actual.iter().filter(|f| f[0] == 0 && op(f) == 1880).count(),
        1
    );
    assert_eq!(
        actual.iter().filter(|f| f[0] == 0 && op(f) == 1879).count(),
        1
    );
    check_heroes(&actual[members], 0);
    assert_eq!(old_power - new_power, source_power - source_next_power);
    assert_eq!(
        old_power - new_power,
        if equip { -item_power } else { item_power }
    );
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        2
    );
    assert_eq!(
        step["After"]["Revision"].as_i64().unwrap() - step["Before"]["Revision"].as_i64().unwrap(),
        2
    );
    for field in ["Accounts", "Documents"] {
        assert!(before[field] == after[field] && step["Before"][field] == step["After"][field]);
    }
    let mut unchanged_role = own.clone();
    unchanged_role.state_json.clone_from(&role.state_json);
    assert!(unchanged_role == role);
    let mut prior_state = before_state;
    let current_state = role_state(&after);
    let source_prior = role_state(&step["Before"]);
    let source_current = role_state(&step["After"]);
    println!("ARAD_GEAR_HERO_CHECK {name} conservation");
    let old_bag = prior_state["inventory"].as_array().unwrap();
    let new_bag = current_state["inventory"].as_array().unwrap();
    if equip {
        assert_eq!(old_bag.len(), new_bag.len() + 1);
        let removed: Vec<_> = old_bag.iter().filter(|row| row[0] == destination).collect();
        assert_eq!(removed.len(), 1);
        assert!(removed[0][1].as_u64() == Some(u64::from(item)) && removed[0][2] == 1);
        assert!(new_bag.iter().all(|row| old_bag.contains(row)));
        assert!(new_bag.iter().all(|row| row[0] != destination));
        let old_worn = prior_state["equipment"].as_array().unwrap();
        let new_worn = current_state["equipment"].as_array().unwrap();
        assert_eq!(new_worn.len(), old_worn.len() + 1);
        assert_eq!(
            new_worn
                .iter()
                .filter(|row| row[0] == part && row[1].as_u64() == Some(u64::from(item)))
                .count(),
            1
        );
        assert!(old_worn.iter().all(|row| new_worn.contains(row)));
    } else {
        assert_eq!(new_bag.len(), old_bag.len() + 1);
        let added: Vec<_> = new_bag.iter().filter(|row| row[0] == destination).collect();
        assert_eq!(added.len(), 1);
        assert!(added[0][1].as_u64() == Some(u64::from(item)) && added[0][2] == 1);
        assert!(old_bag.iter().all(|row| new_bag.contains(row)));
        if weapon_only {
            let old_worn = prior_state["equipment"].as_array().unwrap();
            let new_worn = current_state["equipment"].as_array().unwrap();
            assert_eq!(old_worn.len(), new_worn.len() + 1);
            assert!(
                new_worn
                    .iter()
                    .all(|row| old_worn.contains(row) && row[0] != part)
            );
        }
    }
    if weapon_only {
        // The original controlled existing weapon has its source-proved
        // durability; only the actual worn/bag metadata key moves.
        let worn_key = (65536 + part).to_string();
        let bag_key = destination.to_string();
        let (old_key, new_key) = if equip {
            (&bag_key, &worn_key)
        } else {
            (&worn_key, &bag_key)
        };
        let mut durability = prior_state["durability"].as_object().unwrap().clone();
        let value = durability
            .remove(old_key)
            .expect("existing original weapon durability");
        assert!(value == 45 && !durability.contains_key(new_key));
        durability.insert(new_key.clone(), value);
        assert!(current_state["durability"] == Value::Object(durability));
    }
    for key in [
        "inventory",
        "equipment",
        "durability",
        "unsealed",
        "equipment_craft",
        "change_ability",
        "skill_switch_cn",
    ] {
        assert!(prior_state[key] == source_prior[key] && current_state[key] == source_current[key]);
        if let Some(value) = current_state.get(key) {
            prior_state[key] = value.clone();
        } else {
            prior_state.as_object_mut().unwrap().remove(key);
        }
    }
    assert!(prior_state == current_state);
    let hero = old_arad["Roster"]["Heroes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|h| h["Id"].as_u64() == Some(u64::from(own.id)))
        .unwrap();
    hero["BasePower"] = json!(new_power);
    assert!(
        old_arad == new_arad,
        "only actual existing own hero changed"
    );
    let mut before_world = world(&before);
    let after_world = world(&after);
    before_world["AdventureAccounts"][owner]["AradState"] =
        after_world["AdventureAccounts"][owner]["AradState"].clone();
    assert!(before_world == after_world, "no unrelated derived state");
}

#[test]
#[ignore = "actual original natural income and sealed purchase; Actions only"]
fn source_arad_box_shop() {
    run_source_arad_box_shop(false);
}

fn run_source_arad_box_shop(gear_only: bool) {
    run_source_arad_fixture(gear_only, false);
}

fn run_source_arad_fixture(gear_only: bool, weapon_only: bool) {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_BOX_SHOP_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let closed_only = source["ClosedOnly"] == true;
    let assault_closed = closed_only && source["AssaultClosed"] == true;
    assert_eq!(
        source["OrdinaryGearHeroPower"] == true,
        gear_only && !weapon_only
    );
    assert_eq!(source["OrdinaryWeaponHeroPower"] == true, weapon_only);
    if gear_only {
        assert_eq!(source["Cases"], if weapon_only { 4 } else { 2 });
        assert_eq!(source["Settings"]["MasterEnabled"], false);
        assert_eq!(source["Entries"].as_array().unwrap().len(), 1);
        let steps = source["Steps"].as_array().unwrap();
        assert_eq!(steps.len(), if weapon_only { 6 } else { 4 });
        assert!(
            steps[0]["Setup"] == true
                && steps[0]["Opcode"] == 4
                && steps[1]["Setup"] == true
                && steps[1]["Opcode"] == 1715
        );
        assert!(
            steps[2]["Name"] == "ordinary-unequip"
                && steps[3]["Name"] == "ordinary-repeat"
                && steps[2]["Body"] == steps[3]["Body"]
                && steps[2]["Label"] == "gear"
                && steps[3]["Label"] == "gear"
        );
        if weapon_only {
            assert!(source["ControlledPreheld"] == true);
            assert!(
                steps[4]["Name"] == "ordinary-reequip"
                    && steps[5]["Name"] == "ordinary-reequip-repeat"
                    && steps[4]["Body"] == steps[5]["Body"]
                    && steps[4]["Label"] == "gear"
                    && steps[5]["Label"] == "gear"
            );
        }
    } else if closed_only {
        assert_eq!(source["Cases"], if assault_closed { 6 } else { 7 });
        assert_eq!(source["Settings"]["MasterEnabled"], false);
    } else {
        assert_eq!(source["GiftObtained"], true);
        assert_eq!(source["Cases"], 10);
        assert_eq!(source["NaturalIncome"], true);
    }
    let database = std::env::var("RUST_ARAD_BOX_SHOP_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_box_shop_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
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
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let initial_world: Value =
        serde_json::from_str(source["Initial"]["Globals"].as_str().unwrap()).unwrap();
    if !closed_only && !gear_only {
        let data = initial_world["AdventureAccounts"].get(&owner).unwrap();
        let arad: Value = serde_json::from_str(data["AradState"].as_str().unwrap()).unwrap();
        assert_eq!(arad["TutorialGift"], true);
        assert_eq!(data["Materials"]["Ticket"], 10);
        assert_eq!(data["Coins"], 0);
        assert_eq!(count_box(&role_state(&source["Initial"])), 0);
    }
    let entries = source["Entries"].as_array().unwrap();
    let first_time = entries[0]["Now"].as_u64().unwrap();
    let path = std::path::PathBuf::from(std::env::var("RUST_ARAD_BOX_SHOP_EVIDENCE").unwrap())
        .with_file_name("box-shop-activity-source.json");
    std::fs::write(&path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Some(path),
    )
    .unwrap();
    let mut clients: BTreeMap<String, Client> = BTreeMap::new();
    let mut proof = Vec::new();
    let mut compared = 0;
    let mut weapon_baseline = None;
    for step in source["Steps"].as_array().unwrap() {
        let label = step["Label"].as_str().unwrap();
        if step["Disconnect"] == true {
            let mut client = clients.remove(label).unwrap();
            client.send(3, &[0]);
            assert_eq!(client.frame()[..3], [1, 3, 0]);
            drop(client);
            std::thread::sleep(Duration::from_millis(1200));
            continue;
        }
        if !clients.contains_key(label) {
            let entry = entries.iter().find(|e| e["Label"] == label).unwrap();
            let now = entry["Now"].as_u64().unwrap();
            clock.0.store(now, Ordering::SeqCst);
            clock
                .1
                .store(1_000_000 + now - first_time, Ordering::SeqCst);
            clients.insert(label.to_owned(), connect(auth_address, address, entry));
        }
        let now = step["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        if step["Setup"] == true {
            let frames = clients.get_mut(label).unwrap().exchange(opcode, &body);
            let selected: Vec<_> = frames
                .iter()
                .filter(|f| f[0] == 0 && op(f) == 1880)
                .collect();
            let expected = step["Frames"].as_array().unwrap();
            assert_eq!(
                selected.len(),
                expected.len(),
                "actual default hero display"
            );
            for (f, want) in selected.iter().zip(expected) {
                compare_frame(f, want);
                if opcode == 4 {
                    check_heroes(f, 0);
                }
            }
            continue;
        }
        if gear_only {
            if weapon_only && compared == 0 {
                weapon_baseline = Some(snapshot(&mut sql));
            }
            compare_gear_case(
                clients.get_mut(label).unwrap(),
                &mut sql,
                &source,
                step,
                &owner,
            );
            compared += 1;
            continue;
        }
        let name = step["Name"].as_str().unwrap();
        let before = snapshot(&mut sql);
        if closed_only {
            let before_world = world(&before);
            let data = &before_world["AdventureAccounts"][&owner];
            let arad: Value = serde_json::from_str(data["AradState"].as_str().unwrap()).unwrap();
            assert_eq!(data["Coins"], 0, "no unrelated currency");
            assert_eq!(arad["TutorialGift"], false, "no unrelated gift");
            assert!(role_state(&before)["blade_song"].is_null());
            assert!(
                step["Before"] == step["After"],
                "source closed request wrote"
            );
            let actual = clients.get_mut(label).unwrap().exchange(opcode, &body);
            let expected = step["Frames"].as_array().unwrap();
            let count = if assault_closed { 3 } else { 1 };
            assert_eq!(actual.len(), count, "closed request had extra output");
            assert_eq!(expected.len(), count);
            if assault_closed {
                let rejection = if opcode == 1405 {
                    vec![0, 20, 0]
                } else {
                    let mut body = vec![0, 19, 0];
                    body.extend(320u32.to_le_bytes());
                    body
                };
                assert_eq!(&actual[0][16..], &rejection, "closed rejection body");
                assert!(actual[1][0] == 0 && op(&actual[1]) == 488);
                assert!(actual[2][0] == 0 && op(&actual[2]) == 488);
                assert_eq!(actual[1][16], 2);
                assert_eq!(actual[2][16], 3);
            } else {
                assert_eq!(&actual[0][16..], &[0, 1, 0], "closed rejection body");
            }
            for (frame, want) in actual.iter().zip(expected) {
                compare_frame(frame, want);
            }
            assert!(snapshot(&mut sql) == before, "native closed request wrote");
            compared += 1;
            continue;
        }
        if step["Fault"] == true {
            sql.query_drop("CREATE TRIGGER ordinary_box_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated sealed purchase fault'").unwrap();
        }
        let frames = clients.get_mut(label).unwrap().exchange(opcode, &body);
        if step["Fault"] == true {
            sql.query_drop("DROP TRIGGER ordinary_box_shop_fault")
                .unwrap();
        }
        let actual: Vec<_> = frames.into_iter().filter(|f| scope(f, opcode)).collect();
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "original sealed case {name}");
        for (frame, want) in actual.iter().zip(expected) {
            compare_frame(frame, want);
        }
        let after = snapshot(&mut sql);
        let mut old_world = world(&before);
        let next_world = world(&after);
        let source_old = world(&step["Before"]);
        let source_new = world(&step["After"]);
        for field in ["Coins", "Purchases", "Materials"] {
            assert!(
                old_world["AdventureAccounts"][&owner][field]
                    == source_old["AdventureAccounts"][&owner][field]
                    && next_world["AdventureAccounts"][&owner][field]
                        == source_new["AdventureAccounts"][&owner][field],
                "exact source sealed account {name}"
            );
        }
        assert!(
            before["Accounts"] == after["Accounts"] && before["Documents"] == after["Documents"],
            "unrelated account or document {name}"
        );
        if name == "purchase-sealed" {
            let mut old_state = role_state(&before);
            let new_state = role_state(&after);
            assert_eq!(count_box(&new_state) - count_box(&old_state), 1);
            assert_eq!(
                count_box(&new_state),
                count_box(&role_state(&step["After"]))
            );
            old_state["inventory"] = new_state["inventory"].clone();
            assert!(old_state == new_state, "unrelated physical role {name}");
            assert!(
                new_state["inventory"] == role_state(&step["After"])["inventory"],
                "exact source sealed inventory {name}"
            );
            for field in ["Coins", "Purchases"] {
                old_world["AdventureAccounts"][&owner][field] =
                    next_world["AdventureAccounts"][&owner][field].clone();
            }
        } else if name == "earned-naturally" {
            assert!(
                before["Characters"] == after["Characters"],
                "income changed role"
            );
            assert_eq!(
                next_world["AdventureAccounts"][&owner]["Coins"]
                    .as_i64()
                    .unwrap()
                    - old_world["AdventureAccounts"][&owner]["Coins"]
                        .as_i64()
                        .unwrap(),
                100
            );
            for field in ["Coins", "AradState", "ChallengeState"] {
                old_world["AdventureAccounts"][&owner][field] =
                    next_world["AdventureAccounts"][&owner][field].clone();
            }
        } else {
            assert!(before == after, "denial or repeated income wrote {name}");
        }
        assert!(old_world == next_world, "unrelated sealed world {name}");
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            step["After"]["Revision"].as_i64().unwrap()
                - step["Before"]["Revision"].as_i64().unwrap(),
            "source transaction revision {name}"
        );
        compared += 1;
        proof.push(json!({"Name":name,"FramesCompared":true,"FrameCount":actual.len(),"Before":before,"After":after,"Success":step["Success"]}));
    }
    if gear_only {
        assert_eq!(compared, if weapon_only { 4 } else { 2 });
        if weapon_only {
            let before = weapon_baseline.expect("actual warm owned weapon baseline");
            let after = snapshot(&mut sql);
            let own = gear_role(&before);
            let (_, power_before) = existing_gear_hero(&before, &owner, own.id);
            let (_, power_after) = existing_gear_hero(&after, &owner, own.id);
            assert_eq!(power_before, power_after);
            assert!(world(&before) == world(&after));
            let a = role_state(&before);
            let b = role_state(&after);
            assert!(a["durability"] == b["durability"]);
            for field in ["inventory", "equipment"] {
                let old = a[field].as_array().unwrap();
                let new = b[field].as_array().unwrap();
                assert_eq!(old.len(), new.len());
                assert!(old.iter().all(|row| new.contains(row)));
            }
            drop(clients);
            drop(game);
            println!(
                "NATIVE_ARAD_WEAPON_HERO_POWER_PASS cases=4 own-hero=1 controlled-preheld=1 moves=2 derived=2 reject=2"
            );
        } else {
            drop(clients);
            drop(game);
            println!(
                "NATIVE_ARAD_GEAR_HERO_POWER_PASS cases=2 own-hero=1 unequip=1 derived=1 reject=1"
            );
        }
        return;
    }
    if closed_only {
        assert_eq!(compared, if assault_closed { 6 } else { 7 });
        drop(clients);
        drop(game);
        drop(auth);
        if assault_closed {
            println!("NATIVE_ASSAULT_GIFT_CLOSED_PASS cases=6 natural-owner=true no-write=true");
        } else {
            println!("NATIVE_ACCELERATION_CLOSED_PASS cases=7 natural-owner=true no-write=true");
        }
        return;
    }
    assert_eq!(compared, 10);
    let final_state = snapshot(&mut sql);
    assert_eq!(count_box(&role_state(&final_state)), 1);
    assert_eq!(
        world(&final_state)["AdventureAccounts"][&owner]["Coins"],
        40
    );
    drop(clients);
    drop(game);
    drop(auth);
    std::fs::write(
        std::env::var("RUST_ARAD_BOX_SHOP_EVIDENCE").unwrap(),
        serde_json::to_vec(&json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Compared":compared,"Cases":proof})).unwrap(),
    )
    .unwrap();
    println!("NATIVE_ARAD_BOX_SHOP_PASS cases=10 natural-income=true sealed-only=true");
}
