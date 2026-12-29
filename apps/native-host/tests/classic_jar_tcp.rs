include!("classic_jar_transaction.rs");
use dof100_native_host::classic_jar;

fn queued_frame(sequence: &mut u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 13];
    bytes[0] = 1;
    bytes[1..3].copy_from_slice(&1956u16.to_le_bytes());
    bytes[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    bytes[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    bytes.extend(body);
    let sum = dof100_wire::checksum(&bytes[11..]);
    bytes[7..11].copy_from_slice(&sum.to_le_bytes());
    bytes
}
fn verify_paid(sql: &mut Conn, before: &Value, packets: &[Vec<u8>], count: i64) -> Value {
    let result = packets
        .iter()
        .find(|f| f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 1956 && f[16] == 1)
        .unwrap();
    assert_eq!(result.len(), 192);
    assert_eq!(result[17], u8::from(count == 10));
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let actors = roles
        .iter()
        .map(|r| serde_json::from_str::<Value>(r).unwrap())
        .collect::<Vec<_>>();
    let main = actors.iter().find(|r| r["Id"] == 1).unwrap();
    let before_main = before["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["Id"] == 1)
        .unwrap();
    let old = row(before_main);
    let next = row(main);
    let mut expected = old.state().unwrap();
    let bag = expected["inventory"].as_array_mut().unwrap();
    let at = bag
        .iter()
        .position(|r| r[0] == 65 && r[1] == classic_jar::JAR)
        .unwrap();
    let old_count = bag[at][2].as_i64().unwrap();
    bag[at][2] = json!(old_count - count);
    bag.sort_by_key(|r| r[0].as_i64().unwrap());
    assert_eq!(
        next.state().unwrap(),
        expected,
        "full bag receives no partial reward and only spends its actual price"
    );
    let mut header = next.clone();
    header.state_json = old.state_json.clone();
    assert_eq!(header, old);
    for actual in &actors {
        if actual["Id"] != 1 {
            let expected = before["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == actual["Id"])
                .unwrap();
            assert_eq!(actual, expected, "foreign and sibling roles unchanged");
        }
    }
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, before["Revision"].as_i64().unwrap() + 1);
    let globals: Value = serde_json::from_str(&globals).unwrap();
    let mut expected_globals = before["Globals"].clone();
    expected_globals["LatestAuctionChange"] = globals["LatestAuctionChange"].clone();
    assert_eq!(globals, expected_globals);
    assert_ne!(
        globals["LatestAuctionChange"],
        before["Globals"]["LatestAuctionChange"]
    );
    let (doc_revision, payload): (i64, String) = sql
        .query_first(
            "SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",
        )
        .unwrap()
        .unwrap();
    let document: Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(
        doc_revision,
        mailbox(before)["Revision"].as_i64().unwrap() + 2
    );
    assert!(document.get("Pending").is_none_or(Value::is_null));
    let batch = &document["Festivals"]["classic_owner"]["LastClassic"];
    let draws: Vec<classic_jar::Draw> = serde_json::from_value(batch["Draws"].clone()).unwrap();
    classic_jar::validate_draws(&draws).unwrap();
    assert_eq!(draws.len(), count as usize);
    assert_eq!(
        classic_jar::reply(u8::from(count == 10), &draws).unwrap(),
        result[16..]
    );
    assert_eq!(batch["BagRewards"], 0);
    let ids = batch["MailIds"].as_array().unwrap();
    assert_eq!(ids.len(), count as usize * 2);
    let mails = document["Mails"].as_array().unwrap();
    assert_eq!(
        mails.len(),
        mailbox(before)["Payload"]["Mails"]
            .as_array()
            .unwrap()
            .len()
            + ids.len()
    );
    for (id, gift) in ids
        .iter()
        .zip(draws.iter().flat_map(|d| [&d.goods, &d.item]))
    {
        let mail = mails.iter().find(|m| m["Id"] == *id).unwrap();
        assert_eq!(mail["ToCharId"], 1);
        assert_eq!(mail["ToAccount"], "classic_owner");
        assert_eq!(mail["Claimed"], false);
        assert_eq!(mail["Items"][0]["ItemId"], gift.item);
        assert_eq!(mail["Items"][0]["Count"], gift.count);
    }
    let mut after = before.clone();
    after["Characters"] = json!(actors);
    after["Revision"] = json!(revision);
    after["Globals"] = globals;
    let index = after["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .position(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    after["Documents"][index]["Revision"] = json!(doc_revision);
    after["Documents"][index]["Payload"] = document;
    compare(
        sql,
        &after,
        "entire native conservation image, accounts and all unrelated documents",
    );
    after
}

#[test]
#[ignore = "authenticated production C1956 uses system RNG; real socket queue boundary and C4 pending recovery"]
fn actual_fd72_classic_jar_production_random_fifo_repeat_and_c4_recovery_tcp() {
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let database = std::env::var("RUST_CLASSIC_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_classic_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CLASSIC_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_classic_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let configuration = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(match NativeMysqlStore::initialize_empty(configuration()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(configuration()).unwrap(),
        Err(e) => panic!("isolated initialize {e:?}"),
    });
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(&password)),
    )
    .unwrap();
    let activity = std::path::Path::new(&path)
        .parent()
        .unwrap()
        .join("native-classic-activities.json");
    std::fs::write(&activity, source["Classic"]["Settings"].to_string()).unwrap();
    let start = |store: Arc<NativeMysqlStore>, now| {
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock_and_activity_file(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
            Some(activity.clone()),
        )
        .unwrap();
        let (socket, sequence) = join(
            address,
            store,
            pending,
            "classic_owner",
            "aabbccddee96",
            now,
            0,
        );
        (game, socket, sequence)
    };
    let fixture = &source["Classic"]["Cases"][4];
    let mut image = fixture["Before"].clone();
    seed(&mut sql, &image);
    let now = fixture["Now"].as_u64().unwrap() * 1000;
    eprintln!("FIXTURE_CHECKPOINT classic_login index=0");
    let (game, mut socket, mut sequence) = start(store.clone(), now);
    eprintln!("FIXTURE_CHECKPOINT classic_selected index=1");
    compare(&mut sql, &image, "actual C4 before production draws");
    let mut body = decode(&fixture["Body"]);
    body[13] = 0;
    let mut burst = queued_frame(&mut sequence, &body);
    burst.extend(queued_frame(&mut sequence, &body));
    socket.write_all(&burst).unwrap();
    eprintln!("FIXTURE_CHECKPOINT classic_burst index=2");
    let packets = barrier(&mut socket, &mut sequence);
    image = verify_paid(&mut sql, &image, &packets, 1);
    let results = packets
        .iter()
        .filter(|f| f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 1956)
        .collect::<Vec<_>>();
    assert_eq!(results.len(), 2);
    assert_eq!(&results[1][16..], &[0, 20, 0]);
    let queued_text = classic_jar::publication::text(
        "土罐 · 上一批结果发出前已收到这次请求，本次未再扣罐或寄信。",
        false,
    )
    .unwrap();
    assert!(packets.iter().any(|f| f[0] == 0
        && u16::from_le_bytes([f[1], f[2]]) == 488
        && f[16..] == queued_text.body));
    for count in [1, 10, 10] {
        eprintln!("FIXTURE_CHECKPOINT classic_repeat index={count}");
        body[13] = u8::from(count == 10);
        request(&mut socket, &mut sequence, 1956, &body);
        let packets = barrier(&mut socket, &mut sequence);
        image = verify_paid(&mut sql, &image, &packets, count);
    }
    request(&mut socket, &mut sequence, 1956, &body);
    let denied = barrier(&mut socket, &mut sequence);
    assert_eq!(&denied[0][16..], &[0, 20, 0]);
    compare(&mut sql, &image, "insufficient repeat never pays again");
    drop(socket);
    game.stop();
    for key in ["Recovery", "UnpaidRecovery"] {
        eprintln!("FIXTURE_CHECKPOINT classic_recover index=3");
        let recovery = &source["Classic"][key];
        seed(&mut sql, &recovery["Before"]);
        let (game, mut socket, mut sequence) = start(store.clone(), now);
        compare(
            &mut sql,
            &recovery["After"],
            "real staged C4 performs paid/unpaid document recovery before shared reader",
        );
        let mut ready = [0; 16];
        ready[13..].copy_from_slice(&[1, 2, 3]);
        request(&mut socket, &mut sequence, 1715, &ready);
        let packets = barrier(&mut socket, &mut sequence);
        let expected_reminder = decode(&source["Classic"]["Reminder"]["Frames"][0]);
        assert!(
            packets.iter().any(|f| f[0] == 0
                && u16::from_le_bytes([f[1], f[2]]) == 488
                && f[16..] == expected_reminder[16..]),
            "entire original reminder follows real C4 recovery at ready"
        );
        compare(&mut sql, &recovery["After"], "ready reminder is read-only");
        request(&mut socket, &mut sequence, 1715, &ready);
        let repeated = barrier(&mut socket, &mut sequence);
        let original = decode(&source["Classic"]["Reminder"]["Frames"][0]);
        assert!(!repeated.iter().any(|f| f[0] == 0
            && u16::from_le_bytes([f[1], f[2]]) == 488
            && f[16..] == original[16..]));
        compare(
            &mut sql,
            &recovery["After"],
            "repeat-ready never repeats recovery or mail",
        );
        drop(socket);
        game.stop();
    }
    println!(
        "\nNATIVE_FD72_CLASSIC_JAR_TCP_PASS paid=4 queued-reject=1 repeat-reject=1 c4-recoveries=2 real-system-rng=true"
    );
}
