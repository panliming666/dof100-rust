include!("skill_training.rs");
use dof100_native_host::{
    forest_title_bead::{self, Context},
    store::StoreError,
};
use std::collections::BTreeMap;

fn title_user() -> String {
    let user = std::env::var("RUST_FOREST_TITLE_SQL_USER").unwrap_or_else(|_| "cn100_audit".into());
    assert!(
        user == "cn100_audit"
            || user.strip_prefix("cn100_forest_").is_some_and(|suffix| {
                suffix.len() == 12
                    && suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            })
    );
    user
}
fn title_connect(database: &str, password: &str) -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(title_user()))
            .pass(Some(password)),
    )
    .unwrap()
}

fn actor(
    saved: &dof100_native_host::store::PreparedSessionCommand,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let row = &saved.character;
    let profile =
        dof100_native_host::adventure::NativeAdventureProfile::from_snapshot(&saved.snapshot, now)?;
    let premium = PremiumView::read(&saved.snapshot.globals, &row.account_id)?;
    let context = dof100_native_host::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: dof100_native_host::social_state::standing(
            &saved.snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: 0,
        guild_group: 0,
    };
    dof100_native_host::entry_actor::detailed_actor(row, &context, true, now)
}

#[test]
#[ignore = "fresh original C1 fixed title metadata; explicit isolated runner"]
fn actual_csharp_forest_title_metadata_catalog() {
    let path = std::env::var("CSHARP_FOREST_TITLE_METADATA_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let fresh: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let pinned: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/forest-title-catalog.json"
    ))
    .unwrap();
    assert_eq!(fresh["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    for field in [
        "Schema",
        "SourceCommit",
        "Items",
        "Beads",
        "Targets",
        "Projections",
        "InternalTitleSlot",
        "ActorTitleSlot",
    ] {
        assert_eq!(
            fresh[field], pinned[field],
            "complete original catalog field {field}"
        );
    }
    assert_eq!(fresh["Beads"].as_array().unwrap().len(), 65);
    assert_eq!(fresh["Projections"].as_array().unwrap().len(), 130);
    println!("NATIVE_FOREST_TITLE_METADATA_PASS beads=65 projections=130 source=c1a8d2");
}

#[test]
#[ignore = "actual c1 fixed title Source181/SQL/TCP and original pet fallback; isolated explicit runner"]
fn actual_csharp_forest_title_sql_and_publication() {
    let path = std::env::var("CSHARP_FOREST_TITLE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 181);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_FOREST_TITLE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_forest_rust_")
            .is_some_and(|value| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &title_user(),
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = title_connect(&database, &password);
    let mut saves = 0;
    let mut fallback = 0;
    for (index, case) in cases.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT title_bead_case index={index}");
        let before = seed(&mut sql, &account, case);
        let mut selected =
            (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let mut roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterBefore"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let tick = case["Tick"].as_i64().unwrap();
        let item = case["Item"].as_i64().unwrap();
        let timer = -i32::try_from(item).unwrap();
        let mut ready: BTreeMap<i32, i64> =
            serde_json::from_value(case["ReadyBefore"].clone()).unwrap();
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            now,
            tick,
            ready_at: ready.get(&timer).copied(),
            supply_available: case["SupplyAvailable"].as_bool().unwrap(),
        };
        let body = decode(&case["Body"]);
        let mut frames = Vec::new();
        let mut send =
            |packet: dof100_native_host::town_entry::EntryPacket| -> Result<(), StoreError> {
                expected_frame(
                    &packet.body,
                    &case["Frames"][frames.len()],
                    packet.class,
                    packet.opcode,
                );
                frames.push((packet.class, packet.opcode));
                Ok(())
            };
        if case["Opcode"] == 44 {
            let outcome = forest_title_bead::open_dialog(selected.as_ref(), &body, &context)
                .unwrap()
                .unwrap();
            if outcome.apply_selected {
                let current = selected.as_ref().unwrap();
                if let Some(cached) = roster.iter_mut().find(|row| row.id == current.id) {
                    *cached = current.clone();
                }
            }
            forest_title_bead::publish_open(outcome, &mut send).unwrap();
        } else {
            let changed = case["Changed"].as_bool().unwrap();
            if case["Fault"] == true {
                sql.query_drop("CREATE TRIGGER title_bead_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust title failure'").unwrap();
            }
            let outcome = forest_title_bead::execute(
                &store,
                selected.as_ref(),
                &body,
                &context,
                case["FixedRevision"].as_i64(),
            )
            .unwrap();
            if case["Fault"] == true {
                sql.query_drop("DROP TRIGGER title_bead_fault").unwrap();
            }
            if let Some(outcome) = outcome {
                assert_eq!(outcome.prepared.is_some(), changed);
                if let Some((key, value)) = outcome.ready_at {
                    ready.insert(key, value);
                }
                if let Some(saved) = outcome.prepared.as_ref() {
                    saves += 1;
                    let logical = dof100_native_host::selection_switch::source_selected_runtime(
                        &saved.snapshot,
                        &saved.character,
                    )
                    .unwrap();
                    *roster.iter_mut().find(|row| row.id == logical.id).unwrap() = logical.clone();
                    selected = Some(logical);
                }
                forest_title_bead::publish(outcome, now, |saved| actor(saved, now), &mut send)
                    .unwrap();
            } else {
                fallback += 1;
                let context = dof100_native_host::pet_bead::Context {
                    current_owner: context.current_owner,
                    phase: context.phase,
                    now_ms: now * 1000,
                    guild: (0, 0),
                };
                let outcome = dof100_native_host::pet_bead::execute(
                    &store,
                    selected.as_ref(),
                    &body,
                    &context,
                )
                .unwrap();
                assert_eq!(outcome.prepared.is_some(), changed);
                if let Some(saved) = outcome.prepared.as_ref() {
                    saves += 1;
                    let logical = dof100_native_host::selection_switch::source_selected_runtime(
                        &saved.snapshot,
                        &saved.character,
                    )
                    .unwrap();
                    *roster.iter_mut().find(|row| row.id == logical.id).unwrap() = logical.clone();
                    selected = Some(logical);
                }
                dof100_native_host::pet_bead::publish(outcome, &context, &mut send).unwrap();
            }
        }
        assert_eq!(frames.len(), case["Frames"].as_array().unwrap().len());
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
        let actual = store.characters(&account.id).unwrap();
        let after: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        assert_eq!(actual.len(), after.len());
        for (actual, expected) in actual.iter().zip(after) {
            same(actual.clone(), expected);
        }
        if case["Changed"] == false {
            assert_eq!(actual, before, "rejected/opener raw physical state");
        }
        if let Some(selected) = selected {
            same(selected, row(&case["SelectedAfter"]));
        } else {
            assert!(case["SelectedAfter"].is_null());
        }
        let expected_roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterAfter"].clone()).unwrap();
        assert_eq!(roster.len(), expected_roster.len());
        for (actual, expected) in roster.into_iter().zip(expected_roster) {
            same(actual, expected);
        }
        let mut source_ready: BTreeMap<i32, i64> =
            serde_json::from_value(case["ReadyAfter"].clone()).unwrap();
        if case["Changed"] == true && forest_title_bead::card(item).unwrap().is_some() {
            let observed = source_ready.remove(&timer).unwrap();
            assert!((tick..=case["AfterTick"].as_i64().unwrap()).contains(&observed));
            assert_eq!(
                ready.remove(&timer),
                Some(tick),
                "zero cooldown records the input trusted tick"
            );
        }
        assert_eq!(
            ready, source_ready,
            "every unrelated cooldown entry is preserved"
        );
    }
    assert_eq!(saves, 146);
    assert!(fallback >= 4);
    println!(
        "NATIVE_FOREST_TITLE_SQL_PASS cases=181 source=c1a8d2 opcodes=44,272 fixed-card-no-random=true"
    );
    title_publications(&store, &mut sql, &account, &source["PublicationCases"]);
    native_title_tcp(&store, &mut sql, &account, cases);
}

fn title_publications(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    account: &AccountRecord,
    cases: &Value,
) {
    let cases = cases.as_array().unwrap();
    assert_eq!(cases.len(), 18);
    for (index, case) in cases.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT title_bead_publication index={index}");
        let before = seed(sql, account, case);
        let mut selected = row(&case["SelectedBefore"]);
        let mut roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterBefore"].clone()).unwrap();
        let body = decode(&case["Body"]);
        let now = case["Now"].as_i64().unwrap();
        let tick = case["Tick"].as_i64().unwrap();
        let item = case["Item"].as_i64().unwrap();
        let timer = -i32::try_from(item).unwrap();
        let mut ready: BTreeMap<i32, i64> =
            serde_json::from_value(case["ReadyBefore"].clone()).unwrap();
        let context = Context {
            current_owner: true,
            phase: "Town",
            now,
            tick,
            ready_at: ready.get(&timer).copied(),
            supply_available: true,
        };
        let opcode = case["Opcode"].as_u64().unwrap();
        let title = if opcode == 272 {
            let outcome = forest_title_bead::execute(
                store,
                Some(&selected),
                &body,
                &context,
                case["FixedRevision"].as_i64(),
            )
            .unwrap()
            .unwrap();
            let saved = outcome.prepared.as_ref().unwrap();
            selected = dof100_native_host::selection_switch::source_selected_runtime(
                &saved.snapshot,
                &saved.character,
            )
            .unwrap();
            *roster.iter_mut().find(|row| row.id == selected.id).unwrap() = selected.clone();
            let (key, value) = outcome.ready_at.unwrap();
            ready.insert(key, value);
            Some(outcome)
        } else {
            None
        };
        let open = if opcode == 44 {
            let open = forest_title_bead::open_dialog(Some(&selected), &body, &context)
                .unwrap()
                .unwrap();
            assert!(open.apply_selected);
            *roster.iter_mut().find(|row| row.id == selected.id).unwrap() = selected.clone();
            Some(open)
        } else {
            None
        };
        let attempts = case["Attempts"].as_array().unwrap();
        let fail_at = case["SendAt"].as_u64().unwrap() as usize;
        assert_eq!(attempts.len(), fail_at);
        let mut sent = 0;
        let mut observed = 0;
        let mut send =
            |packet: dof100_native_host::town_entry::EntryPacket| -> Result<(), StoreError> {
                let attempt = &attempts[observed];
                observed += 1;
                expected_frame(&packet.body, &attempt["Frame"], packet.class, packet.opcode);
                assert_eq!(
                    store.world_revision().unwrap(),
                    attempt["Revision"].as_i64().unwrap()
                );
                assert_eq!(store.world_globals().unwrap(), attempt["Globals"]);
                let actual = store.characters(&account.id).unwrap();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(attempt["Rows"].clone()).unwrap();
                assert_eq!(actual.len(), expected.len());
                for (actual, expected) in actual.into_iter().zip(expected) {
                    same(actual, expected);
                }
                same(selected.clone(), row(&attempt["Selected"]));
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(attempt["Roster"].clone()).unwrap();
                assert_eq!(roster.len(), expected.len());
                for (actual, expected) in roster.iter().cloned().zip(expected) {
                    same(actual, expected);
                }
                assert!(attempt["Accepted"].as_array().unwrap().is_empty());
                let mut source_ready: BTreeMap<i32, i64> =
                    serde_json::from_value(attempt["Ready"].clone()).unwrap();
                let mut native_ready = ready.clone();
                if opcode == 272 {
                    let source_tick = source_ready.remove(&timer).unwrap();
                    assert!((tick..=case["AfterTick"].as_i64().unwrap()).contains(&source_tick));
                    assert_eq!(native_ready.remove(&timer), Some(tick));
                }
                assert_eq!(native_ready, source_ready);
                if observed == fail_at {
                    return Err(StoreError::Unavailable);
                }
                expected_frame(
                    &packet.body,
                    &case["Frames"][sent],
                    packet.class,
                    packet.opcode,
                );
                sent += 1;
                Ok(())
            };
        let mut actor_calls = 0;
        let result = if let Some(title) = title {
            forest_title_bead::publish(
                title,
                now,
                |saved| {
                    actor_calls += 1;
                    actor(saved, now)
                },
                &mut send,
            )
        } else {
            forest_title_bead::publish_open(open.unwrap(), &mut send)
        };
        assert_eq!(result, Err(StoreError::Unavailable));
        assert_eq!(observed, fail_at);
        assert_eq!(sent, fail_at - 1);
        assert_eq!(sent, case["Frames"].as_array().unwrap().len());
        assert_eq!(
            actor_calls,
            usize::from(opcode == 272 && body[3] == 3 && fail_at == 4)
        );
        assert_eq!(case["TransportFailed"], true);
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
        let actual = store.characters(&account.id).unwrap();
        let expected: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().cloned().zip(expected) {
            same(actual, expected);
        }
        if opcode == 44 {
            assert_eq!(actual, before);
        }
        same(selected, row(&case["SelectedAfter"]));
    }
    println!(
        "NATIVE_FOREST_TITLE_PUBLICATION_PASS cases=18 original-prefix-and-commit-boundaries=true"
    );
}

fn title_frames(actual: &[Vec<u8>], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = decode(expected);
        let expected = encode_native_server_packet(
            MessageKey {
                class: expected[0],
                opcode: opcode(&expected),
            },
            u16::from_le_bytes(actual[11..13].try_into().unwrap()),
            &expected[16..],
            false,
        )
        .unwrap();
        assert_eq!(actual, &expected, "complete original title response frame");
    }
}
fn drain_title(stream: &mut TcpStream, sequence: &mut u16, selected: bool) -> Vec<Vec<u8>> {
    request(stream, sequence, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..1000 {
        let packet = frame(stream).unwrap();
        if packet[0] == 1 && opcode(&packet) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            return frames;
        }
        frames.push(packet);
    }
    panic!("missing real C637 completion barrier");
}
fn native_title_tcp(
    store: &Arc<NativeMysqlStore>,
    sql: &mut Conn,
    account: &AccountRecord,
    cases: &[Value],
) {
    for (index, name) in ["last-copy-0", "worn-last-copy-0"].iter().enumerate() {
        println!("FIXTURE_CHECKPOINT title_bead_tcp index={index}");
        let source = cases.iter().find(|case| case["Name"] == *name).unwrap();
        seed(sql, account, source);
        let now = source["Now"].as_u64().unwrap() * 1000;
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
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
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let _welcome = frame(&mut stream).unwrap();
        let mut sequence = 0;
        request(
            &mut stream,
            &mut sequence,
            585,
            &[&[0u8; 8][..], b"aabbccddee77"].concat(),
        );
        request(&mut stream, &mut sequence, 8, &[]);
        assert!(
            drain_title(&mut stream, &mut sequence, false)
                .iter()
                .any(|packet| packet[0] == 0 && opcode(packet) == 2)
        );
        request(&mut stream, &mut sequence, 4, &[0, 0]);
        assert!(
            drain_title(&mut stream, &mut sequence, true)
                .iter()
                .any(|packet| packet[0] == 1 && opcode(packet) == 4 && packet[16] == 1)
        );
        let before = store.characters(&account.id).unwrap();
        let revision = store.world_revision().unwrap();
        let open = cases
            .iter()
            .find(|case| case["Name"] == "open-last-copy-0")
            .unwrap();
        request(&mut stream, &mut sequence, 44, &decode(&open["Body"]));
        let frames = drain_title(&mut stream, &mut sequence, true);
        title_frames(&frames, &open["Frames"]);
        assert_eq!(store.world_revision().unwrap(), revision);
        assert_eq!(store.characters(&account.id).unwrap(), before);
        sql.query_drop("CREATE TRIGGER title_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic native title failure'").unwrap();
        request(&mut stream, &mut sequence, 272, &decode(&source["Body"]));
        let frames = drain_title(&mut stream, &mut sequence, true);
        sql.query_drop("DROP TRIGGER title_tcp_fault").unwrap();
        let failure = cases
            .iter()
            .find(|case| case["Name"] == "save-failure-0")
            .unwrap();
        title_frames(&frames, &failure["Frames"]);
        assert_eq!(store.world_revision().unwrap(), revision);
        assert_eq!(store.characters(&account.id).unwrap(), before);
        request(&mut stream, &mut sequence, 272, &decode(&source["Body"]));
        let frames = drain_title(&mut stream, &mut sequence, true);
        let saved = store.characters(&account.id).unwrap();
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        let key = if index == 0 { "9" } else { "65553" };
        assert_eq!(
            saved[0].state().unwrap()["equipment_craft"][key]["EnchantCard"],
            490706080
        );
        assert_eq!(
            saved[0].state().unwrap()["equipment_craft"][key]["TitleTable"],
            0
        );
        assert_eq!(
            saved[0].state().unwrap()["equipment_craft"][key]["TitleOption"],
            0
        );
        title_frames(&frames, &source["Frames"]);
        request(&mut stream, &mut sequence, 272, &decode(&source["Body"]));
        let frames = drain_title(&mut stream, &mut sequence, true);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            (frames[0][0], opcode(&frames[0]), &frames[0][16..]),
            (1, 272, &[0, 20, 0][..])
        );
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        assert_eq!(store.characters(&account.id).unwrap(), saved);
        request(&mut stream, &mut sequence, 7, &[]);
        assert!(
            drain_title(&mut stream, &mut sequence, false)
                .iter()
                .any(|packet| packet[0] == 1 && opcode(packet) == 7)
        );
        request(&mut stream, &mut sequence, 4, &[0, 0]);
        let entry = drain_title(&mut stream, &mut sequence, true);
        assert!(
            entry
                .iter()
                .any(|packet| packet[0] == 1 && opcode(packet) == 4 && packet[16] == 1)
        );
        let persisted = store.characters(&account.id).unwrap();
        assert_eq!(
            persisted[0].state().unwrap()["equipment_craft"],
            saved[0].state().unwrap()["equipment_craft"]
        );
        let list = if index == 0 { 0 } else { 3 };
        let offset = if index == 0 { 5 } else { 3 };
        let slot = if index == 0 { 9 } else { 13 };
        let inventory = entry
            .iter()
            .find(|packet| packet[0] == 0 && opcode(packet) == 13 && packet[16] == list)
            .unwrap();
        let target = inventory[16 + offset..]
            .chunks_exact(153)
            .find(|row| u16::from_le_bytes(row[..2].try_into().unwrap()) == slot)
            .unwrap();
        assert_eq!(u16::from_le_bytes(target[97..99].try_into().unwrap()), 0);
        assert_eq!(u16::from_le_bytes(target[99..101].try_into().unwrap()), 0);
        drop(stream);
        game.stop();
    }
    println!(
        "NATIVE_FOREST_TITLE_SOURCE_PASS cases=181 tcp=window,bag,worn,sql-failure,repeat-empty,c7-reselect source=c1a8d2"
    );
}
