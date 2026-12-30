// Actual native initial owner through both source-proven skips and the genuine
// intermediate faction hand-in; only then exercise retained communicator use.
include!("mia_faction_native_tcp.rs");

#[test]
#[ignore = "actual original initial owner native genuine faction then second manual skip local isolated MySQL"]
fn source_mia_boarding_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MIA_FACTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let carried: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MANUAL_PAST_CARRY_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["ControlledLevelOnly"], true);
    assert_eq!(carried["Complete"], true);
    assert_eq!(carried["SourceCommit"], source["SourceCommit"]);
    assert_eq!(carried["RustCommit"], source["RustCommit"]);
    assert_eq!(carried["Owner"], source["Owner"]);
    assert_eq!(
        carried["FactionReward"],
        json!({"Quest":3870,"Exp":2841668,"Gold":7344,"Items":0,"ActualRole":true,"ActualMeet":true})
    );
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert_eq!(source["Owner"], owner);
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let initial = role(&source["Initial"]);
    assert_eq!(initial.account_id, owner);
    assert_eq!(initial.level, 96);
    assert_eq!(initial.job, 0);
    let initial_state = initial.state().unwrap();
    assert!(
        initial_state["completed_quests"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert!(
        !initial_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 10312154)
    );
    let database = std::env::var("RUST_MIA_BOARDING_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_mia_boarding_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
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
    let partial = faction_case(&source, "partial-skip");
    let first_time = partial["Now"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let clock_at = |case: &Value| {
        let time = case["Now"].as_u64().unwrap();
        clock.0.store(time, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + time - first_time, Ordering::SeqCst);
    };
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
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
        clock.clone(),
    )
    .unwrap();
    eprintln!("MIA_STAGE:partial");
    let mut client = skip_connect(auth_address, address);
    let selected = snapshot(&mut sql);
    source_role_matches(&selected, partial, "Before");
    let frames = client.exchange(1449, &[]);
    assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 1449));
    let partial_saved = snapshot(&mut sql);
    source_role_matches(&partial_saved, partial, "After");
    assert_eq!(
        partial_saved["Revision"].as_i64().unwrap(),
        selected["Revision"].as_i64().unwrap() + 1
    );
    no_communicator(&partial_saved);
    let state = faction_state(&partial_saved);
    assert!(
        state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == 3868)
    );
    assert!(
        state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == 3779)
    );
    assert!(state["faction_choice"].is_null());
    let accept = faction_case(&source, "faction-accept");
    let meet = faction_case(&source, "faction-meet");
    let hand = faction_case(&source, "faction-hand-in");
    let meet_body = decode(&meet["Body"]);
    let hand_body = decode(&hand["Body"]);
    // No second plan/reward before selecting and actually completing 3870.
    let early = client.exchange(1449, &[]);
    assert!(!early.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(snapshot(&mut sql) == partial_saved);
    eprintln!("MIA_STAGE:accept");
    clock_at(accept);
    source_role_matches(&partial_saved, accept, "Before");
    let accepted = client.exchange(31, &decode(&accept["Body"]));
    ack(&accepted, 31, true);
    let accepted_saved = snapshot(&mut sql);
    source_role_matches(&accepted_saved, accept, "After");
    assert_eq!(
        accepted_saved["Revision"].as_i64().unwrap(),
        partial_saved["Revision"].as_i64().unwrap() + 1
    );
    let state = faction_state(&accepted_saved);
    assert_eq!(state["faction_choice"], 3870);
    assert!(
        state["accepted_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q == 3870)
    );
    assert!(
        !state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q.as_u64().is_some_and(|q| (3870..=3874).contains(&q)))
    );
    no_communicator(&accepted_saved);
    let pending = client.exchange(1449, &[]);
    assert!(quest_packets(&pending).is_empty());
    assert!(!pending.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(snapshot(&mut sql) == accepted_saved);
    eprintln!("MIA_STAGE:movement");
    for label in ["login-exit", "faction-move"] {
        let c = faction_case(&source, label);
        let frames = client.exchange(36, &decode(&c["Body"]));
        assert!(frames.iter().any(|f| f[0] == 0 && op(f) == 23));
        assert!(frames.iter().any(|f| f[0] == 0 && op(f) == 24));
        let moved = snapshot(&mut sql);
        source_role_matches(&moved, c, "After");
    }
    let moved = snapshot(&mut sql);
    source_role_matches(&moved, meet, "Before");
    clock_at(meet);
    eprintln!("MIA_STAGE:meet");
    let met = client.exchange(33, &meet_body);
    ack(&met, 33, true);
    let met_saved = snapshot(&mut sql);
    source_role_matches(&met_saved, meet, "After");
    assert_eq!(
        met_saved["Revision"].as_i64().unwrap(),
        moved["Revision"].as_i64().unwrap() + 1
    );
    compare_scoped_frames(&met, meet, &[(1, 33), (0, 561)]);
    assert_eq!(faction_state(&met_saved)["npc_quest_ready"]["3870"], true);
    no_communicator(&met_saved);
    clock_at(hand);
    source_role_matches(&met_saved, hand, "Before");
    eprintln!("MIA_STAGE:hand");
    let handed = client.exchange(34, &hand_body);
    ack(&handed, 34, true);
    let hand_saved = snapshot(&mut sql);
    source_role_matches(&hand_saved, hand, "After");
    assert_eq!(
        hand_saved["Revision"].as_i64().unwrap(),
        met_saved["Revision"].as_i64().unwrap() + 1
    );
    let done = faction_state(&hand_saved);
    assert_eq!(
        done["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q.as_u64().is_some_and(|q| (3870..=3874).contains(&q)))
            .count(),
        1
    );
    assert!(
        done["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q == 3870)
    );
    assert!(done["npc_quest_ready"]["3870"].is_null());
    no_communicator(&hand_saved);
    for field in ["Accounts", "Globals", "Documents"] {
        assert!(
            hand_saved[field] == met_saved[field],
            "unrelated physical world changed"
        );
    }
    compare_scoped_frames(
        &handed,
        hand,
        &[(0, 14), (0, 37), (1, 34), (0, 561), (0, 342), (0, 21)],
    );
    // Real source actor now completed only the actual selected faction.
    // Do not import source Case.After; native source current save above is
    // the sole authority for the original second dynamic plan.
    let preview = faction_case(&source, "past-preview");
    let second = faction_case(&source, "past-skip");
    let observed = carried["Observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Label"] == "past-skip")
        .unwrap();
    assert_eq!(observed["ExactRole"], true);
    assert_eq!(observed["ExactBag"], true);
    assert!(observed["RepeatIds"].as_array().unwrap().is_empty());
    assert!(
        observed["Added"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == 12121)
    );
    assert!(
        observed["Added"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == 12122)
    );
    assert_eq!(
        observed["Carry"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["Item"] == 10312154 && r["Count"] == 1)
            .count(),
        1
    );
    eprintln!("MIA_SECOND_STAGE:preview");
    clock_at(preview);
    source_role_matches(&hand_saved, preview, "Before");
    let frames = client.exchange(1422, &decode(&preview["Body"]));
    ack(&frames, 1422, true);
    compare_scoped_frames(&frames, preview, &[(1, 1422)]);
    assert!(snapshot(&mut sql) == hand_saved);
    no_communicator(&hand_saved);

    eprintln!("MIA_SECOND_STAGE:invalid");
    let invalid = client.exchange(1449, &[0]);
    assert!(quest_packets(&invalid).is_empty());
    assert!(!invalid.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(snapshot(&mut sql) == hand_saved);

    // Same synthetic source actor only. Concurrent non-reward roster
    // metadata demonstrates stale denial before any actual second grant.
    eprintln!("MIA_SECOND_STAGE:stale");
    let old = hand_saved["Characters"][0].as_str().unwrap();
    let mut changed = role(&hand_saved);
    changed.favorite_slot = if changed.favorite_slot == 0 { 1 } else { 0 };
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>serde_json::to_string(&changed).unwrap(),"id"=>changed.id,"owner"=>&owner}).unwrap();
    let stale = snapshot(&mut sql);
    let denied = client.exchange(1449, &[]);
    assert!(quest_packets(&denied).is_empty());
    assert!(!denied.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(snapshot(&mut sql) == stale);
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>old,"id"=>changed.id,"owner"=>&owner}).unwrap();
    assert!(snapshot(&mut sql) == hand_saved);

    eprintln!("MIA_SECOND_STAGE:rollback");
    clock_at(second);
    source_role_matches(&hand_saved, second, "Before");
    sql.query_drop("CREATE TRIGGER mia_second_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mia second rollback'").unwrap();
    let failed = client.exchange(1449, &[]);
    sql.query_drop("DROP TRIGGER mia_second_fault").unwrap();
    assert!(!failed.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(
        quest_packets(&failed)
            .iter()
            .map(|f| op(f))
            .eq([561, 342, 21])
    );
    assert!(snapshot(&mut sql) == hand_saved);
    no_communicator(&hand_saved);

    eprintln!("MIA_SECOND_STAGE:actual");
    let frames = client.exchange(1449, &decode(&second["Body"]));
    assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 1449));
    let second_saved = snapshot(&mut sql);
    source_role_matches(&second_saved, second, "After");
    assert_eq!(
        second_saved["Revision"].as_i64().unwrap(),
        hand_saved["Revision"].as_i64().unwrap() + 1
    );
    for field in ["Accounts", "Globals", "Documents"] {
        assert!(
            second_saved[field] == hand_saved[field],
            "unrelated world changed"
        );
    }
    let state = faction_state(&second_saved);
    let completed = state["completed_quests"].as_array().unwrap();
    assert!(completed.iter().any(|id| id == 12121));
    assert!(completed.iter().any(|id| id == 12122));
    assert!(
        !state["accepted_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| matches!(id.as_u64(), Some(12121 | 12122)))
    );
    assert!(state["quest_airship_used"].is_null());
    assert!(state["airship_used_at_ms"].is_null());
    let held = state["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == 10312154)
        .collect::<Vec<_>>();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0][2], 1);
    compare_scoped_frames(&frames, second, &[(0, 14), (0, 561), (0, 342), (0, 21)]);

    eprintln!("MIA_SECOND_STAGE:repeat");
    let repeated = client.exchange(1449, &[]);
    assert!(!repeated.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(
        quest_packets(&repeated)
            .iter()
            .map(|f| op(f))
            .eq([561, 342, 21])
    );
    assert!(snapshot(&mut sql) == second_saved);
    // The two earlier actual native transactions created the only held
    // communicator. No source post-state, item, or timestamp is installed.
    let board44 = faction_case(&source, "board44");
    let repeat = faction_case(&source, "repeat507");
    let board507 = faction_case(&source, "board507");
    source_role_matches(&second_saved, board44, "Before");
    let first_stamp = role(&board44["After"]).state().unwrap()["airship_used_at_ms"]
        .as_u64()
        .unwrap();
    let second_stamp = role(&board507["After"]).state().unwrap()["airship_used_at_ms"]
        .as_u64()
        .unwrap();
    assert!(second_stamp >= first_stamp + 3000);
    let body44 = decode(&board44["Body"]);
    let body507 = decode(&board507["Body"]);
    assert_eq!(body44[..2], body507[..2]);
    assert_eq!(
        body44[..2],
        (held[0][0].as_u64().unwrap() as u16).to_le_bytes()
    );
    let board_keys = [(1, 44), (1, 507), (0, 14), (0, 23), (0, 24), (0, 488)];
    let assert_no_scene = |frames: &[Vec<u8>]| {
        assert!(
            !frames
                .iter()
                .any(|f| matches!((f[0], op(f)), (0, 14 | 23 | 24)))
        );
    };
    eprintln!("MIA_BOARD_STAGE:invalid");
    clock.0.store(first_stamp, Ordering::SeqCst);
    let mut wrong = body44.clone();
    wrong[..2].copy_from_slice(&u16::MAX.to_le_bytes());
    let rejected = client.exchange(44, &wrong);
    ack(&rejected, 44, false);
    assert_no_scene(&rejected);
    assert!(snapshot(&mut sql) == second_saved);
    let mut wrong = body44.clone();
    wrong[6..10].copy_from_slice(&1u32.to_le_bytes());
    let rejected = client.exchange(44, &wrong);
    ack(&rejected, 44, false);
    assert_no_scene(&rejected);
    assert!(snapshot(&mut sql) == second_saved);

    eprintln!("MIA_BOARD_STAGE:stale");
    let old = second_saved["Characters"][0].as_str().unwrap();
    let mut changed = role(&second_saved);
    changed.favorite_slot = if changed.favorite_slot == 0 { 1 } else { 0 };
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>serde_json::to_string(&changed).unwrap(),"id"=>changed.id,"owner"=>&owner}).unwrap();
    let stale = snapshot(&mut sql);
    let rejected = client.exchange(44, &body44);
    ack(&rejected, 44, false);
    assert_no_scene(&rejected);
    assert!(snapshot(&mut sql) == stale);
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>old,"id"=>changed.id,"owner"=>&owner}).unwrap();
    assert!(snapshot(&mut sql) == second_saved);
    eprintln!("MIA_BOARD_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER mia_board_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mia board rollback'").unwrap();
    let denied = client.exchange(44, &body44);
    sql.query_drop("DROP TRIGGER mia_board_fault").unwrap();
    ack(&denied, 44, false);
    assert_no_scene(&denied);
    assert!(snapshot(&mut sql) == second_saved);

    eprintln!("MIA_BOARD_STAGE:board44");
    let frames = client.exchange(44, &body44);
    ack(&frames, 44, true);
    compare_scoped_frames(&frames, board44, &board_keys);
    let first_saved = snapshot(&mut sql);
    source_role_matches(&first_saved, board44, "After");
    assert_eq!(
        first_saved["Revision"].as_i64().unwrap(),
        second_saved["Revision"].as_i64().unwrap() + 1
    );
    for field in ["Accounts", "Globals", "Documents"] {
        assert!(first_saved[field] == second_saved[field]);
    }

    eprintln!("MIA_BOARD_STAGE:immediate");
    let denied = client.exchange(507, &body507);
    ack(&denied, 507, false);
    compare_scoped_frames(&denied, repeat, &board_keys);
    assert_no_scene(&denied);
    assert!(snapshot(&mut sql) == first_saved);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    eprintln!("MIA_BOARD_STAGE:normal-exit-ack");
    // Source Exit waits for the real ordinary C3 close before fresh auth.
    let mut eof = [0u8; 1];
    assert_eq!(client.stream.read(&mut eof).unwrap(), 0);
    drop(client);

    eprintln!("MIA_BOARD_STAGE:fresh-boundary");
    clock.0.store(first_stamp + 2999, Ordering::SeqCst);
    let mut client = skip_connect(auth_address, address);
    eprintln!("MIA_BOARD_STAGE:fresh-ready");
    let fresh = snapshot(&mut sql);
    let actual = faction_state(&fresh);
    let expected = role(&board507["Before"]).state().unwrap();
    if actual != expected {
        // Public source key names only, never values, row content or identity.
        let permitted = [
            "last_public_town",
            "airship_used_at_ms",
            "quest_airship_used",
            "inventory",
            "completed_quests",
            "accepted_quests",
            "quest_progress",
            "quest_flags",
            "gold",
            "exp",
            "exp_total",
            "faction_choice",
            "grow_type",
            "hp",
            "mp",
            "fatigue",
            "fatigue_day",
            "rest",
            "fatigue_rest",
            "title_progress",
            "title_tasks",
            "quest_instant_clear",
            "skill_switch",
            "bag_exp",
            "bag_expansion",
            "quickbar",
            "last_login",
            "premium",
            "cera",
            "npc_quest_ready",
            "quest_completed_steps",
            "quest_counts",
        ];
        for key in permitted {
            if actual.get(key) != expected.get(key) {
                eprintln!("MIA_BOARD_FRESH_DIFF:{key}");
            }
        }
        if actual
            .as_object()
            .unwrap()
            .keys()
            .chain(expected.as_object().unwrap().keys())
            .any(|key| !permitted.contains(&key.as_str()) && actual.get(key) != expected.get(key))
        {
            eprintln!("MIA_BOARD_FRESH_DIFF:other-fixed-category");
        }
    }
    source_role_matches(&fresh, board507, "Before");
    eprintln!("MIA_BOARD_STAGE:fresh-role-match");
    let denied = client.exchange(507, &body507);
    ack(&denied, 507, false);
    eprintln!("MIA_BOARD_STAGE:fresh-denial-ack");
    compare_scoped_frames(&denied, repeat, &board_keys);
    eprintln!("MIA_BOARD_STAGE:fresh-denial-frame");
    assert_no_scene(&denied);
    assert!(snapshot(&mut sql) == fresh);
    eprintln!("MIA_BOARD_STAGE:board507");
    clock.0.store(second_stamp, Ordering::SeqCst);
    let frames = client.exchange(507, &body507);
    ack(&frames, 507, true);
    compare_scoped_frames(&frames, board507, &board_keys);
    let last = snapshot(&mut sql);
    source_role_matches(&last, board507, "After");
    assert_eq!(
        last["Revision"].as_i64().unwrap(),
        fresh["Revision"].as_i64().unwrap() + 1
    );
    for field in ["Accounts", "Globals", "Documents"] {
        assert!(last[field] == fresh[field]);
    }
    let mut expected = role(&fresh).state().unwrap();
    expected["airship_used_at_ms"] = Value::from(second_stamp);
    assert!(faction_state(&last) == expected);
    assert!(expected["quest_airship_used"].is_null());
    assert!(expected["inventory"] == state["inventory"]);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_MIA_BOARDING_PASS partial=1 faction=3870 second=1 held=1 board44=1 immediate-deny507=1 fresh-deny2999=1 fresh-board507=1 exact-scene=2 rollback=1 stale=1 invalid=2 active-fact=0"
    );
}
