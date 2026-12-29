include!("skill_training.rs");
use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootRandom},
    store::StoreError,
    title_bead::{self, Context},
};
use std::collections::BTreeMap;

fn title_user() -> String {
    let user = std::env::var("RUST_TITLE_BEAD_SQL_USER").unwrap_or_else(|_| "cn100_audit".into());
    assert!(
        user == "cn100_audit"
            || user.strip_prefix("cn100_title_").is_some_and(|suffix| {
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

fn metadata() -> Value {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/title-bead-catalog.json"
    ))
    .unwrap()
}
fn representative(item: i64, option: u16) -> i64 {
    let catalog = metadata();
    let table = title_bead::table(item).unwrap().unwrap();
    let mut first = 1;
    let mut roll = 0;
    for row in catalog["Options"][table.to_string()].as_array().unwrap() {
        let count = row[0].as_i64().unwrap();
        let weight = row[1].as_i64().unwrap();
        if (first..first + count).contains(&i64::from(option)) {
            assert!(
                weight > 0,
                "original random output cannot enter a zero-weight ordinal"
            );
            return roll + (i64::from(option) - first) * weight;
        }
        first += count;
        roll += count * weight;
    }
    panic!("source option outside the original title table");
}
struct ObservedRoll {
    item: i64,
    value: i64,
    allowed: bool,
    calls: usize,
}
impl LootRandom for ObservedRoll {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert!(self.allowed, "validation precedes the original title draw");
        self.calls += 1;
        assert_eq!(self.calls, 1);
        assert_eq!(
            (kind, min, max),
            (
                DrawKind::NextMax,
                0,
                i64::from(title_bead::total_weight(self.item)?)
            )
        );
        Ok(self.value)
    }
}

#[test]
fn all_original_weighted_ordinals_and_zero_weight_gaps_are_preserved() {
    let source = metadata();
    assert_eq!(source["Beads"].as_array().unwrap().len(), 32);
    let mut all_draws = 0;
    for bead in source["Beads"].as_array().unwrap() {
        let item = bead["Item"].as_i64().unwrap();
        let table = bead["Table"].as_u64().unwrap().to_string();
        let mut expected = Vec::new();
        let mut ordinal = 1;
        for row in source["Options"][&table].as_array().unwrap() {
            let count = row[0].as_i64().unwrap();
            let weight = row[1].as_i64().unwrap();
            for _ in 0..count {
                expected.extend(std::iter::repeat_n(
                    ordinal,
                    usize::try_from(weight).unwrap(),
                ));
                ordinal += 1;
            }
        }
        assert_eq!(
            title_bead::total_weight(item).unwrap() as usize,
            expected.len()
        );
        for (roll, option) in expected.iter().enumerate() {
            assert_eq!(
                title_bead::option_for_roll(item, roll as i32).unwrap(),
                *option
            );
        }
        assert!(title_bead::option_for_roll(item, -1).is_err());
        assert!(title_bead::option_for_roll(item, expected.len() as i32).is_err());
        all_draws += expected.len();
    }
    assert!(all_draws > 100_000);
    assert!(title_bead::table(490710807).unwrap().is_none());
    assert!(title_bead::table(490710840).unwrap().is_none());
    println!("NATIVE_TITLE_BEAD_WEIGHTS_PASS tables=32 exact-original-domains=true");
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
#[ignore = "actual c1 direct title bead Source79/SQL and original pet fallback; GitHub Actions only"]
fn actual_csharp_title_bead_sql_and_publication() {
    let path = std::env::var("CSHARP_TITLE_BEAD_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 79);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_TITLE_BEAD_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_title_bead_rust_")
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
            let outcome = title_bead::open_dialog(selected.as_ref(), &body, &context)
                .unwrap()
                .unwrap();
            if outcome.apply_selected {
                let current = selected.as_ref().unwrap();
                if let Some(cached) = roster.iter_mut().find(|row| row.id == current.id) {
                    *cached = current.clone();
                }
            }
            title_bead::publish_open(outcome, &mut send).unwrap();
        } else {
            let changed = case["Changed"].as_bool().unwrap();
            let known = title_bead::table(item).unwrap();
            let allowed_draw = known.is_some()
                && (changed
                    || case["Name"] == "save-failure-0"
                    || case["Name"] == "stale-raw-0"
                    || case["Name"] == "stale-fixed-same-count-0");
            let mut random = ObservedRoll {
                item,
                value: if known.is_some() && changed {
                    let target = if body[3] == 3 {
                        65553
                    } else {
                        i32::from(u16::from_le_bytes([body[4], body[5]]))
                    };
                    let after: Vec<CharacterRecord> =
                        serde_json::from_value(case["AfterRows"].clone()).unwrap();
                    let option = after[0].state().unwrap()["equipment_craft"][target.to_string()]["TitleOption"].as_u64().unwrap();
                    representative(item, u16::try_from(option).unwrap())
                } else {
                    0
                },
                allowed: allowed_draw,
                calls: 0,
            };
            if case["Fault"] == true {
                sql.query_drop("CREATE TRIGGER title_bead_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust title failure'").unwrap();
            }
            let outcome = title_bead::execute_with_random(
                &store,
                selected.as_ref(),
                &body,
                &context,
                case["FixedRevision"].as_i64(),
                &mut random,
            )
            .unwrap();
            if case["Fault"] == true {
                sql.query_drop("DROP TRIGGER title_bead_fault").unwrap();
            }
            assert_eq!(random.calls, usize::from(allowed_draw));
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
                title_bead::publish(outcome, now, |saved| actor(saved, now), &mut send).unwrap();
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
        if case["Changed"] == true && title_bead::table(item).unwrap().is_some() {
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
    assert_eq!(saves, 46);
    assert!(fallback >= 4);
    println!(
        "NATIVE_TITLE_BEAD_SQL_PASS cases=79 source=c1a8d2 opcodes=44,272 representative-original-roll=true"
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
            let target = if body[3] == 3 { "65553" } else { "9" };
            let after = row(&case["SelectedAfter"]);
            let option = u16::try_from(
                after.state().unwrap()["equipment_craft"][target]["TitleOption"]
                    .as_u64()
                    .unwrap(),
            )
            .unwrap();
            let mut random = ObservedRoll {
                item,
                value: representative(item, option),
                allowed: true,
                calls: 0,
            };
            let outcome = title_bead::execute_with_random(
                store,
                Some(&selected),
                &body,
                &context,
                case["FixedRevision"].as_i64(),
                &mut random,
            )
            .unwrap()
            .unwrap();
            assert_eq!(random.calls, 1);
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
            let open = title_bead::open_dialog(Some(&selected), &body, &context)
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
            title_bead::publish(
                title,
                now,
                |saved| {
                    actor_calls += 1;
                    actor(saved, now)
                },
                &mut send,
            )
        } else {
            title_bead::publish_open(open.unwrap(), &mut send)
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
        "NATIVE_TITLE_BEAD_PUBLICATION_PASS cases=18 original-prefix-and-commit-boundaries=true"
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
        let option = u16::try_from(
            saved[0].state().unwrap()["equipment_craft"][key]["TitleOption"]
                .as_u64()
                .unwrap(),
        )
        .unwrap();
        let roll = representative(490710808, option);
        assert_eq!(
            title_bead::option_for_roll(490710808, roll as i32).unwrap(),
            option
        );
        let mut expected = Vec::new();
        for original in source["Frames"].as_array().unwrap() {
            let mut original = decode(original);
            if original[0] == 0 && opcode(&original) == 14 && original.len() == 172 {
                let slot = u16::from_le_bytes(original[19..21].try_into().unwrap());
                if slot == 9 || original[16] == 3 && slot == 13 {
                    // Independent host RNG selects a valid original ordinal;
                    // only this original u16 TitleOption field differs.
                    original[118..120].copy_from_slice(&option.to_le_bytes());
                }
            }
            expected.push(STANDARD.encode(original));
        }
        title_frames(&frames, &json!(expected));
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
        assert_eq!(
            u16::from_le_bytes(target[97..99].try_into().unwrap()),
            10001
        );
        assert_eq!(
            u16::from_le_bytes(target[99..101].try_into().unwrap()),
            option
        );
        drop(stream);
        game.stop();
    }
    println!(
        "NATIVE_TITLE_BEAD_SOURCE_PASS cases=79 tcp=window,bag,worn,sql-failure,repeat-empty,c7-reselect source=c1a8d2"
    );
}
