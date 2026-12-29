include!("classic_jar_transaction.rs");
#[path = "support/entry_frame.rs"]
mod entry_frame;

#[test]
#[ignore = "original level100 Grave read and authenticated complete C4 after an actual classic batch"]
fn actual_fd72_classic_jar_existing_batch_level100_grave_and_c4_tcp() {
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let case = &source["Classic"];
    let input = row(&case["Row"]);
    assert_eq!(input.level, 100);
    let saved = case["Cache"]["Festivals"][&input.account_id].clone();
    assert!(!saved["LastClassic"].is_null());
    let mut view = input.clone();
    let mut state = view.state().unwrap();
    state["level100_highest_mail_sent"] = json!(true);
    view.state_json = state.to_string();
    let now = case["Now"].as_i64().unwrap();
    let plan = dof100_native_host::mailbox::prepare_mail(Some(&case["Cache"]), &view, now).unwrap();
    assert_eq!(plan.document.as_ref(), Some(&case["GraveCacheAfter"]));
    assert!(!plan.notifications.created);
    assert!(plan.notifications.grave.is_none());
    let festival = plan.notifications.festival.unwrap();
    assert_eq!(
        festival["LastClassic"], saved["LastClassic"],
        "independent Grave read preserves the exact prior batch"
    );
    let body = dof100_native_host::festival::grave_body(&festival, &input, now)
        .unwrap()
        .unwrap();
    assert_eq!(body, decode(&case["GraveFrames"][0])[16..]);
    let database = std::env::var("RUST_CLASSIC_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_classic_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CLASSIC_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_classic_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let configuration = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(configuration).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &case["Input"]);
    let activity = std::path::Path::new(&path)
        .parent()
        .unwrap()
        .join("native-classic-legacy-activities.json");
    std::fs::write(&activity, case["Settings"].to_string()).unwrap();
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
        Arc::new(Clock(now as u64 * 1000)),
        Some(activity),
    )
    .unwrap();
    let auth = AuthService::new(store, pending);
    assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":"classic_owner","password":"economy-test-only","mac":"aabbccddee96"})).unwrap(), now as u64 * 1000).unwrap().status, 200);
    let mut socket = TcpStream::connect(address).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut socket);
    let mut sequence = 0;
    request(
        &mut socket,
        &mut sequence,
        585,
        &[&[0u8; 8][..], b"aabbccddee96"].concat(),
    );
    request(&mut socket, &mut sequence, 8, &[]);
    assert!(
        barrier(&mut socket, &mut sequence)
            .iter()
            .any(|f| f[..3] == [0, 2, 0])
    );
    request(&mut socket, &mut sequence, 4, &[0, 0]);
    let frames = barrier(&mut socket, &mut sequence);
    let expected = case["SelectFrames"].as_array().unwrap();
    if frames.len() != expected.len() {
        let kinds = frames
            .iter()
            .map(|f| (f[0], u16::from_le_bytes([f[1], f[2]])))
            .collect::<Vec<_>>();
        eprintln!("CLASSIC_LEGACY_ACTUAL_KINDS {kinds:?}");
    }
    assert_eq!(
        frames.len(),
        expected.len(),
        "entire fresh-session high-level C4 batch length"
    );
    for (index, (actual, expected)) in frames.into_iter().zip(expected).enumerate() {
        let expected = decode(expected);
        if actual[0] == 0 && u16::from_le_bytes([actual[1], actual[2]]) == 108 {
            assert_eq!(&actual[..3], &expected[..3]);
            assert_eq!(&actual[7..16], &expected[7..16]);
            let inflate = |frame: &[u8]| {
                let mut input = flate2::read::ZlibDecoder::new(&frame[16..]);
                let mut raw = Vec::new();
                input.read_to_end(&mut raw).unwrap();
                assert_eq!(input.total_in(), (frame.len() - 16) as u64);
                raw
            };
            assert_eq!(
                inflate(&actual),
                inflate(&expected),
                "complete original N108 content and order"
            );
            continue;
        }
        entry_frame::compare_entry_frame(actual, expected, &format!("classic legacy C4 {index}"));
    }
    compare(
        &mut sql,
        &case["SelectAfter"],
        "entire original high-level C4 SQL image",
    );
    drop(socket);
    game.stop();
    println!("\nNATIVE_FD72_CLASSIC_JAR_LEGACY_PASS grave=1 c4=1 full-frames=true");
}
