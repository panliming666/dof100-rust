//! Actual original #548 normal tutorial prerequisite only, not C1449 or lesson guidance.
include!("arad_box_shop_tcp.rs");
const LABELS: [&str; 2] = ["ADULT", "LOW"];
fn owner(label: &str) -> String {
    std::env::var(format!("CN100_AISHA_{label}_OWNER")).unwrap()
}
fn aisha_role(snapshot: &Value, who: &str) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| serde_json::from_str::<CharacterRecord>(r.as_str().unwrap()).unwrap())
        .find(|r| r.account_id == who)
        .unwrap()
}
fn connect_aisha(auth: SocketAddr, game: SocketAddr, label: &str) -> Client {
    let account = owner(label);
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var(format!("CN100_AISHA_{label}_MAC")).unwrap();
    assert!(
        account
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(mac.len() == 12 && mac.bytes().all(|b| b.is_ascii_hexdigit()));
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert!(http_login(auth, &body).starts_with(b"HTTP/1.1 200"));
    let stream = TcpStream::connect(game).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(c.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    c.send(585, &report);
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        c.exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(c.exchange(8, &[]).iter().any(|f| f[0] == 0 && op(f) == 2));
    assert!(
        c.exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    c.exchange(1715, &[0; 16]);
    c
}

fn unchanged_others(before: &Value, after: &Value, who: &str) {
    assert_eq!(before["Accounts"], after["Accounts"]);
    assert_eq!(before["Globals"], after["Globals"]);
    assert_eq!(before["Documents"], after["Documents"]);
    assert_eq!(before["Characters"].as_array().unwrap().len(), 2);
    assert_eq!(after["Characters"].as_array().unwrap().len(), 2);
    let other = LABELS.iter().map(|s| owner(s)).find(|s| s != who).unwrap();
    assert_eq!(aisha_role(before, &other), aisha_role(after, &other));
}
fn exact_stage(actual: &[Vec<u8>], source: &Value, scope: &[(u8, u16)]) {
    let wanted = |f: &[u8]| scope.contains(&(f[0], op(f)));
    let a = actual.iter().filter(|f| wanted(f)).collect::<Vec<_>>();
    let b = source
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| wanted(&decode(f)))
        .collect::<Vec<_>>();
    if a.len() != b.len() {
        eprintln!("AISHA_TUTORIAL_COUNT:actual={} source={}", a.len(), b.len());
    }
    assert_eq!(a.len(), b.len());
    assert!(!a.is_empty());
    for (x, y) in a.into_iter().zip(b) {
        let expected = decode(y);
        if x[15] == 0 && expected[15] == 0 {
            let offset = x
                .iter()
                .zip(&expected)
                .enumerate()
                .find_map(|(i, (a, b))| (!(7..=12).contains(&i) && a != b).then_some(i));
            if x.len() != expected.len() || offset.is_some() {
                eprintln!(
                    "AISHA_TUTORIAL_FRAME:opcode={} actual-len={} source-len={} first-offset={}",
                    op(x),
                    x.len(),
                    expected.len(),
                    offset.unwrap_or(x.len().min(expected.len()))
                );
            }
        }
        compare_frame(x, y);
    }
    assert!(
        !actual
            .iter()
            .any(|f| (f[0] == 0 && matches!(op(f), 31 | 34 | 35 | 38 | 39))
                || (f[0] == 1 && matches!(op(f), 43 | 46)))
    );
}
fn leave_aisha(mut c: Client) {
    c.send(3, &[0]);
    let mut ack = false;
    for _ in 0..512 {
        let f = c.frame();
        if f[0] == 1 && op(&f) == 3 {
            ack = true;
            break;
        }
    }
    assert!(ack);
    let mut buf = [0u8; 8192];
    let mut total = 0;
    loop {
        let read = c.stream.read(&mut buf).unwrap();
        if read == 0 {
            break;
        }
        total += read;
        assert!(total <= 1_048_576);
    }
}
fn stage_state(
    actual_before: &Value,
    actual_after: &Value,
    source_before: &Value,
    source_after: &Value,
    who: &str,
) {
    unchanged_others(actual_before, actual_after, who);
    unchanged_others(source_before, source_after, who);
    for (actual, source) in [(actual_before, source_before), (actual_after, source_after)] {
        let mut a = aisha_role(actual, who);
        let mut b = aisha_role(source, who);
        assert_eq!(a.state().unwrap(), b.state().unwrap());
        // All physical row fields must agree; JSON ordering is not a field.
        a.state_json.clear();
        b.state_json.clear();
        assert_eq!(a, b);
    }
    assert_eq!(
        actual_after["Revision"].as_i64().unwrap() - actual_before["Revision"].as_i64().unwrap(),
        source_after["Revision"].as_i64().unwrap() - source_before["Revision"].as_i64().unwrap()
    );
}
#[test]
#[ignore = "actual fixed original tutorial incomplete return prerequisite only"]
fn source_ordinary_aisha_tutorial_native() {
    run_aisha_prerequisite(false, false);
}
#[test]
#[ignore = "actual source tutorial then exact dynamic manual past prerequisite only"]
fn source_ordinary_aisha_past_native() {
    run_aisha_prerequisite(true, false);
}
#[test]
#[ignore = "actual source tutorial and past plan then ordinary legal town and own Aisha guidance"]
fn source_ordinary_aisha_guide_native() {
    run_aisha_prerequisite(true, true);
}
fn travel_visit(c: &mut Client, sql: &mut Conn, source: &Value, label: &str, visit: &str) {
    let who = owner(label);
    let route = source["Travel"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["Label"] == label && s["Visit"] == visit)
        .collect::<Vec<_>>();
    assert!(!route.is_empty());
    for step in &route {
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        assert!(matches!(
            (opcode, body.len()),
            (35, 7) | (36, 20) | (745, 17)
        ));
        let target = &step["To"];
        assert!(target["Area"] == 0 && (target["Town"] == 38 || target["Town"] == 39));
        let before = snapshot(sql);
        eprintln!("AISHA_GUIDE_STAGE:travel");
        let got = c.exchange(opcode, &body);
        let scope = [(1, 745), (1, 36), (0, 23), (0, 24)];
        if step["Frames"].as_array().unwrap().iter().any(|f| {
            let f = decode(f);
            scope.contains(&(f[0], op(&f)))
        }) {
            exact_stage(&got, &step["Frames"], &scope);
        } else {
            assert!(!got.iter().any(|f| scope.contains(&(f[0], op(f)))));
        }
        // The original optional on-approach hint is not this C17 scope.
        // Physical movement itself must match the source actual transition.
        let after = snapshot(sql);
        stage_state(&before, &after, &step["Before"], &step["After"], &who);
    }
    let target = &route.last().unwrap()["To"];
    assert_eq!(target["Town"], 39);
    assert_eq!(target["Area"], 0);
    if visit.ends_with("-near") {
        assert_eq!(target["X"], 1934);
        assert_eq!(target["Y"], 190);
    } else {
        assert_eq!(target["X"], 582);
        assert_eq!(target["Y"], 188);
    }
}
fn observe_guide(
    c: &mut Client,
    sql: &mut Conn,
    source: &Value,
    label: &str,
    case: &str,
    guide: bool,
) {
    let who = owner(label);
    let reference = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["Label"] == case)
        .unwrap();
    assert_eq!(reference["Owner"], label);
    assert_eq!(reference["Guide"], guide);
    assert_eq!(reference["PhysicalZero"], true);
    let pos = &reference["Position"];
    assert_eq!(pos["Town"], 39);
    assert_eq!(pos["Area"], 0);
    let code = reference["Opcode"].as_u64().unwrap() as u16;
    assert_eq!(code, 17);
    let body = decode(&reference["Body"]);
    assert_eq!(body.len(), 19);
    // Original fixture uses the normal public mode and same isolated own
    // connection only. No actual other recipient is ever logged in.
    std::thread::sleep(Duration::from_millis(300));
    let before = snapshot(sql);
    eprintln!("AISHA_GUIDE_STAGE:chat");
    let got = c.exchange(code, &body);
    exact_stage(&got, &reference["Frames"], &[(0, 12), (0, 488)]);
    if guide {
        assert_eq!(got.iter().filter(|f| f[0] == 0 && op(f) == 488).count(), 2);
        assert!(!got.iter().any(|f| f[0] == 0 && op(f) == 12));
    } else {
        assert!(got.iter().any(|f| f[0] == 0 && op(f) == 12));
    }
    assert!(
        !got.iter()
            .any(|f| (f[0] == 0 && matches!(op(f), 14 | 561 | 342 | 118))
                || (f[0] == 1 && matches!(op(f), 31 | 34 | 16)))
    );
    let after = snapshot(sql);
    assert_eq!(after, before);
    stage_state(
        &before,
        &after,
        &reference["Before"],
        &reference["After"],
        &who,
    );
}
fn run_aisha_prerequisite(past: bool, guide: bool) {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ORDINARY_AISHA_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    for flag in [
        "Complete",
        "ControlledLevelsOnly",
        "ActualTutorialIncompleteReturn",
        "ActualPast3156",
        "ActualNormalTown",
        "NoTeachingOrRewards",
        "NoOtherRecipients",
    ] {
        assert_eq!(source[flag], true);
    }
    for (label, level) in [("ADULT", 35), ("LOW", 34)] {
        let who = owner(label);
        assert_eq!(source["Owners"][label], who);
        let initial = aisha_role(&source["Initial"], &who);
        assert_eq!((initial.job, initial.level), (0, level));
        let raw = initial.state().unwrap();
        assert_ne!(raw["tutorial_finished"], true);
        assert!(
            !raw["completed_quests"]
                .as_array()
                .is_some_and(|v| v.contains(&json!(3156)))
        );
        assert!(raw.get("last_public_town").is_none_or(Value::is_null));
    }
    let db = std::env::var("RUST_ORDINARY_AISHA_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_ordinary_aisha_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let cfg = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &db,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(cfg).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
    )
    .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    for label in LABELS {
        eprintln!("AISHA_TUTORIAL_STAGE:selection");
        let who = owner(label);
        let mut c = connect_aisha(auth_address, address, label);
        let original = cases
            .iter()
            .find(|v| v["Label"] == format!("{label}-tutorial"))
            .unwrap();
        assert_eq!(original["ActualOriginalEntry"], true);
        assert_eq!(original["ActualIncompleteReturn"], true);
        assert_eq!(original["NoKillOrReward"], true);
        let before = snapshot(&mut sql);
        let preheld = aisha_role(&before, &who).state().unwrap();
        assert_ne!(preheld["tutorial_finished"], true);
        eprintln!("AISHA_TUTORIAL_STAGE:bootstrap");
        let entered = c.exchange(120, &[]);
        exact_stage(
            &entered,
            &original["Entered"],
            &[(1, 120), (1, 15), (1, 16), (0, 29)],
        );
        let entered_state = snapshot(&mut sql);
        stage_state(
            &before,
            &entered_state,
            &original["Before"],
            &original["EnteredState"],
            &who,
        );
        eprintln!("AISHA_TUTORIAL_STAGE:load");
        let loaded = c.exchange(37, &[]);
        exact_stage(&loaded, &original["Loaded"], &[(1, 37)]);
        let loaded_state = snapshot(&mut sql);
        stage_state(
            &entered_state,
            &loaded_state,
            &original["EnteredState"],
            &original["LoadedState"],
            &who,
        );
        assert_ne!(
            aisha_role(&loaded_state, &who).state().unwrap()["tutorial_finished"],
            true
        );
        eprintln!("AISHA_TUTORIAL_STAGE:incomplete-return");
        let returned = c.exchange(42, &[]);
        exact_stage(&returned, &original["Returned"], &[(1, 42), (0, 23)]);
        let after = snapshot(&mut sql);
        stage_state(
            &loaded_state,
            &after,
            &original["LoadedState"],
            &original["After"],
            &who,
        );
        let final_actor = aisha_role(&after, &who).state().unwrap();
        assert_eq!(final_actor["tutorial_finished"], true);
        for key in [
            "inventory",
            "gold",
            "cera",
            "level",
            "exp",
            "completed_quests",
        ] {
            assert_eq!(final_actor.get(key), preheld.get(key));
        }
        assert!(
            !final_actor["completed_quests"]
                .as_array()
                .is_some_and(|v| v.contains(&json!(3156)))
        );
        let expected_completed = if past {
            assert_eq!(source["ActualPastRollbackRepeat"], true);
            let source_past = cases
                .iter()
                .find(|v| v["Label"] == format!("{label}-past"))
                .unwrap();
            assert_eq!(source_past["Plan3156"], true);
            assert!(
                source_past["Plan"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(3156))
            );
            assert_eq!(source_past["RepeatPlan"], json!([]));
            assert_eq!(source_past["ActualFreshReselect"], true);
            // Preserve the original native no-dungeon-authority gate. A
            // genuine normal roster reselect resets the retained tutorial
            // runtime; never modify it or seed a quest or tutorial flag.
            eprintln!("AISHA_PAST_STAGE:ready-reselect");
            let roster = c.exchange(7, &[]);
            exact_stage(&roster, &source_past["FreshRoster"], &[(1, 7)]);
            let selected = c.exchange(4, &[0, 0]);
            exact_stage(&selected, &source_past["FreshSelection"], &[(1, 4)]);
            let ready = c.exchange(1715, &[0; 16]);
            exact_stage(&ready, &source_past["FreshReady"], &[(1, 1715)]);
            let before = snapshot(&mut sql);
            let actual = aisha_role(&before, &who).state().unwrap();
            assert_eq!(actual["tutorial_finished"], true);
            assert!(
                !actual["completed_quests"]
                    .as_array()
                    .is_some_and(|v| v.contains(&json!(3156)))
            );
            stage_state(
                &before,
                &before,
                &source_past["Before"],
                &source_past["Before"],
                &who,
            );
            eprintln!("AISHA_PAST_STAGE:preview");
            let preview = c.exchange(1422, &[0; 4]);
            exact_stage(&preview, &source_past["Preview"], &[(1, 1422)]);
            assert_eq!(snapshot(&mut sql), before);
            eprintln!("AISHA_PAST_STAGE:invalid");
            let invalid = c.exchange(1422, &[1, 0, 0, 0]);
            exact_stage(&invalid, &source_past["InvalidPreview"], &[(1, 1422)]);
            let refused = c.exchange(1449, &[1]);
            assert!(
                !refused
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 14 | 561 | 342 | 21))
            );
            assert_eq!(snapshot(&mut sql), before);
            eprintln!("AISHA_PAST_STAGE:rollback");
            sql.query_drop("CREATE TRIGGER aisha_past_native_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Aisha past save failure'").unwrap();
            let rollback = c.exchange(1449, &[]);
            sql.query_drop("DROP TRIGGER aisha_past_native_fault")
                .unwrap();
            exact_stage(
                &rollback,
                &source_past["Rollback"],
                &[(0, 14), (0, 561), (0, 342), (0, 21)],
            );
            assert_eq!(snapshot(&mut sql), before);
            eprintln!("AISHA_PAST_STAGE:success");
            let clear = c.exchange(1449, &[]);
            exact_stage(
                &clear,
                &source_past["Clear"],
                &[(0, 14), (0, 561), (0, 342), (0, 21)],
            );
            let after_past = snapshot(&mut sql);
            stage_state(
                &before,
                &after_past,
                &source_past["Before"],
                &source_past["After"],
                &who,
            );
            assert_eq!(
                after_past["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                1
            );
            let persisted = aisha_role(&after_past, &who).state().unwrap();
            assert!(
                persisted["completed_quests"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(3156))
            );
            assert_eq!(persisted["tutorial_finished"], true);
            eprintln!("AISHA_PAST_STAGE:repeat");
            let repeat = c.exchange(1449, &[]);
            exact_stage(
                &repeat,
                &source_past["Repeat"],
                &[(0, 14), (0, 561), (0, 342), (0, 21)],
            );
            assert_eq!(snapshot(&mut sql), after_past);
            Some(persisted)
        } else {
            None
        };
        if guide {
            let expected = expected_completed
                .as_ref()
                .expect("actual manual past prerequisite");
            travel_visit(&mut c, &mut sql, &source, label, "first-far");
            if label == "ADULT" {
                observe_guide(&mut c, &mut sql, &source, label, "wrong-location", false);
                travel_visit(&mut c, &mut sql, &source, label, "first-near");
                observe_guide(&mut c, &mut sql, &source, label, "guide", true);
                observe_guide(&mut c, &mut sql, &source, label, "repeat-guide", true);
                observe_guide(&mut c, &mut sql, &source, label, "unmatched", false);
                eprintln!("AISHA_GUIDE_STAGE:reselect");
                assert!(
                    c.exchange(7, &[])
                        .iter()
                        .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
                );
                assert!(
                    c.exchange(4, &[0, 0])
                        .iter()
                        .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
                );
                c.exchange(1715, &[0; 16]);
                travel_visit(&mut c, &mut sql, &source, label, "reselect-far");
                travel_visit(&mut c, &mut sql, &source, label, "reselect-near");
                observe_guide(&mut c, &mut sql, &source, label, "reselect-guide", true);
                eprintln!("AISHA_GUIDE_STAGE:relogin");
                leave_aisha(c);
                c = connect_aisha(auth_address, address, label);
                travel_visit(&mut c, &mut sql, &source, label, "relogin-far");
                travel_visit(&mut c, &mut sql, &source, label, "relogin-near");
                observe_guide(&mut c, &mut sql, &source, label, "relogin-guide", true);
            } else {
                travel_visit(&mut c, &mut sql, &source, label, "first-near");
                observe_guide(&mut c, &mut sql, &source, label, "low-level", false);
            }
            // Actual travel may preserve a new lawful last_public_town; no
            // quest, bag, currency or growth effect may appear from guidance.
            let persisted = aisha_role(&snapshot(&mut sql), &who).state().unwrap();
            for key in [
                "completed_quests",
                "accepted_quests",
                "inventory",
                "gold",
                "cera",
                "level",
                "exp",
            ] {
                assert_eq!(persisted.get(key), expected.get(key));
            }
            leave_aisha(c);
            continue;
        }
        eprintln!("AISHA_TUTORIAL_STAGE:relogin");
        leave_aisha(c);
        let refreshed = connect_aisha(auth_address, address, label);
        let again = aisha_role(&snapshot(&mut sql), &who).state().unwrap();
        assert_eq!(again["tutorial_finished"], true);
        if let Some(expected) = expected_completed {
            // Original source already proved the complete persisted role;
            // the native re-login must retain exactly those quest/bag fields.
            for key in [
                "completed_quests",
                "accepted_quests",
                "inventory",
                "gold",
                "cera",
                "level",
                "exp",
            ] {
                assert_eq!(again.get(key), expected.get(key));
            }
        } else {
            assert!(
                !again["completed_quests"]
                    .as_array()
                    .is_some_and(|v| v.contains(&json!(3156)))
            );
        }
        leave_aisha(refreshed);
    }
    drop(game);
    drop(auth);
    if guide {
        println!(
            "NATIVE_ORDINARY_AISHA_GUIDE_PASS actual-roles=2 tutorial-past=2 lawful-travel=2 own-guide=1 repeat=1 wrong-location=1 low-level=1 unmatched=1 zero-writes=1 reselect=1 relogin=1 no-other-recipient=1"
        );
    } else if past {
        println!(
            "NATIVE_ORDINARY_AISHA_PAST_PASS actual-roles=2 genuine-tutorial=2 C1422=2 C1449-3156=2 invalid=2 rollback=2 repeat-zero=2 whole-state=2 relogin=2 no-seed=1"
        );
    } else {
        println!(
            "NATIVE_ORDINARY_AISHA_TUTORIAL_PASS controlled-levels=35/34 real-C120-C37-C42=2 incomplete-return=2 no-clear-reward=1 source-physical=1 relogin=2 no-3156-seed=1"
        );
    }
}
