use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{
        AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError,
        TownRestOperation,
    },
    town_entry::EntryPacket,
    town_rest::{
        TownRestCache, TownRestClock, TownRestContext, TownRestPlan, leave, plan9, update,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn database() -> String {
    let name =
        std::env::var("RUST_REST_TEST_DATABASE").expect("isolated town-rest schema in Actions");
    assert!(
        name.strip_prefix("dnf100_rest_rust_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
    );
    name
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql() -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap()
}
#[derive(Debug, PartialEq)]
struct Image {
    world: (i64, String),
    accounts: Vec<(String, i32, String)>,
    characters: Vec<(u16, String, u16, String, i32, String)>,
    documents: Vec<(String, i64, String)>,
}
fn image(sql: &mut Conn) -> Image {
    Image{world:sql.query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1").unwrap().unwrap(),accounts:sql.query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY account_id").unwrap(),characters:sql.query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY character_id").unwrap(),documents:sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap()}
}
fn import(
    sql: &mut Conn,
    account: &AccountRecord,
    row: &CharacterRecord,
    globals: &Value,
    revision: i64,
) -> CharacterRecord {
    sql.query_drop("DELETE FROM cn100_documents").unwrap();
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "town_rest_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut foreign = row.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "rest-foreign".to_owned();
    assert_ne!(row.id, foreign.id);
    // The source Guild seed leaves exactly this one owner row. A peer on the
    // same owner would change account progress; only a foreign owner is added.
    for (ordinal, character) in [row, &foreign].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:record)",params!{"id"=>character.id,"account"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(character).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision,"globals"=>globals.to_string()},
    )
    .unwrap();
    for (key, payload) in [
        (
            "auction-mailbox",
            json!({"proof":"town rest commands never open mailbox"}),
        ),
        ("rest-unrelated-document", json!({"foreign":[3,2,1]})),
    ] {
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,7,:payload)",
            params! {"key"=>key,"payload"=>payload.to_string()},
        )
        .unwrap();
    }
    foreign
}
fn packets(actual: &[EntryPacket], source: &Value) {
    let source = source.as_array().unwrap();
    assert_eq!(actual.len(), source.len());
    for (actual, expected) in actual.iter().zip(source) {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        let sequence = u16::from_le_bytes(expected[11..13].try_into().unwrap());
        let encoded = encode_native_server_packet(
            MessageKey {
                class: actual.class,
                opcode: actual.opcode,
            },
            sequence,
            &actual.body,
            actual.compressed,
        )
        .unwrap();
        assert_eq!(
            encoded, expected,
            "entire town rest frame opcode{}",
            actual.opcode
        );
    }
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    assert_eq!(
        (
            actual.id,
            &actual.account_id,
            actual.slot,
            &actual.name,
            actual.level,
            actual.job,
            actual.favorite_slot,
            &actual.other
        ),
        (
            expected.id,
            &expected.account_id,
            expected.slot,
            &expected.name,
            expected.level,
            expected.job,
            expected.favorite_slot,
            &expected.other
        )
    );
}
fn cache(value: &Value) -> Option<TownRestCache> {
    (!value.is_null()).then(|| serde_json::from_value(value.clone()).unwrap())
}
fn same_cache(
    actual: Option<&TownRestCache>,
    expected: &Value,
    input: Option<&TownRestCache>,
    source_input: Option<&TownRestCache>,
    start: i64,
    end: i64,
) -> bool {
    match (actual, cache(expected)) {
        (None, None) => true,
        (Some(a), Some(e)) => {
            a.character == e.character
                && a.left_ms == e.left_ms
                && a.running == e.running
                && a.display == e.display
                && ((Some(a.tick) == input.map(|c| c.tick)
                    && Some(e.tick) == source_input.map(|c| c.tick))
                    || ((start..=end).contains(&a.tick) && (start..=end).contains(&e.tick)))
        }
        _ => false,
    }
}
fn same_role(actual: &CharacterRecord, expected: &CharacterRecord) -> bool {
    let mut actual = actual.clone();
    let state = actual.state().unwrap();
    actual.state_json = expected.state_json.clone();
    actual == *expected && state == expected.state().unwrap()
}
fn same_packets(actual: &[EntryPacket], expected: &Value) -> bool {
    let expected = expected.as_array().unwrap();
    actual.len() == expected.len()
        && actual.iter().zip(expected).all(|(actual, expected)| {
            let bytes = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            bytes[0] == actual.class
                && u16::from_le_bytes([bytes[1], bytes[2]]) == actual.opcode
                && bytes[16..] == actual.body
        })
}
fn pure(
    snapshot: &dof100_native_host::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    before: Option<&TownRestCache>,
    operation: TownRestOperation<'_>,
    context: &TownRestContext<'_>,
) -> TownRestPlan {
    match operation {
        TownRestOperation::Update => update(snapshot, Some(row), before, context),
        TownRestOperation::Leave => leave(
            snapshot,
            Some(row),
            &row.account_id,
            row.id,
            before,
            context,
        ),
        TownRestOperation::Recover(body) => plan9(snapshot, Some(row), before, body, context),
    }
    .unwrap()
}
fn no_updates(sql: &mut Conn, enable: bool) {
    if enable {
        sql.query_drop("CREATE TRIGGER rest_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='rest no-op must not update world'").unwrap();
        sql.query_drop("CREATE TRIGGER rest_noop_role BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='rest no-op must not update role'").unwrap();
    } else {
        sql.query_drop("DROP TRIGGER rest_noop_world").unwrap();
        sql.query_drop("DROP TRIGGER rest_noop_role").unwrap();
    }
}
#[derive(Default)]
struct Counts {
    service: bool,
    fastpaths: usize,
    no_read_proof: bool,
    steps: usize,
    noops: usize,
    source_failures: usize,
    world_rollback: bool,
    role_rollback: bool,
    paid_world_rollback: bool,
    paid_role_rollback: bool,
    paid: usize,
    repeat: usize,
}
struct Expected<'a> {
    row: &'a CharacterRecord,
    cache: &'a Value,
    source_input: Option<&'a TownRestCache>,
    frames: &'a Value,
    phase: &'a str,
    owner: bool,
    now: i64,
    start: i64,
    end: i64,
    store_ok: bool,
}
fn step(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    row: &CharacterRecord,
    before: Option<&TownRestCache>,
    operation: TownRestOperation<'_>,
    expected: Expected<'_>,
    counts: &mut Counts,
) -> (CharacterRecord, Option<TownRestCache>) {
    let snapshot = store.account_snapshot(&row.account_id).unwrap();
    let initial = image(sql);
    let tick = (expected.start..=expected.end)
        .find(|tick| {
            let context = TownRestContext {
                phase: expected.phase,
                current_owner: expected.owner,
                clock: TownRestClock {
                    current_tick: *tick,
                    reset_tick: expected.end,
                },
                now: expected.now,
                store_ok: expected.store_ok,
            };
            let plan = pure(&snapshot, row, before, operation, &context);
            plan.character
                .as_ref()
                .is_some_and(|r| same_role(r, expected.row))
                && same_cache(
                    plan.cache.as_ref(),
                    expected.cache,
                    before,
                    expected.source_input,
                    expected.start,
                    expected.end,
                )
                && same_packets(&plan.packets, expected.frames)
        })
        .unwrap_or_else(|| {
            panic!(
                "source clock window has no exact plan phase={} row={row:?} final={:?} cache={}",
                expected.phase, expected.row, expected.cache
            )
        });
    let context = TownRestContext {
        phase: expected.phase,
        current_owner: expected.owner,
        clock: TownRestClock {
            current_tick: tick,
            reset_tick: expected.end,
        },
        now: expected.now,
        store_ok: true,
    };
    let success = pure(&snapshot, row, before, operation, &context);
    let changed = success.character.as_ref() != Some(row);
    let mut stale = row.clone();
    stale.name.push_str("-stale");
    assert!(matches!(
        store.prepare_town_rest(&stale, before, operation, &context),
        Err(StoreError::RevisionConflict)
    ));
    assert_eq!(image(sql), initial);
    let mut foreign = row.clone();
    foreign.account_id = "town_rest_foreign_account".to_owned();
    assert!(matches!(
        store.prepare_town_rest(&foreign, before, operation, &context),
        Err(StoreError::InvalidRecord)
    ));
    assert_eq!(image(sql), initial);
    if changed && expected.store_ok {
        let paid = matches!(operation, TownRestOperation::Recover(_))
            && row.state().unwrap()["gold"].as_i64().unwrap_or(0)
                > expected.row.state().unwrap()["gold"].as_i64().unwrap_or(0);
        for (table, done) in [
            (
                "cn100_world",
                if paid {
                    &mut counts.paid_world_rollback
                } else {
                    &mut counts.world_rollback
                },
            ),
            (
                "cn100_characters",
                if paid {
                    &mut counts.paid_role_rollback
                } else {
                    &mut counts.role_rollback
                },
            ),
        ] {
            if !*done {
                sql.query_drop(format!("CREATE TRIGGER rest_reject_write BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real rest rollback' ")).unwrap();
                assert!(matches!(
                    store.prepare_town_rest(row, before, operation, &context),
                    Err(StoreError::Unavailable)
                ));
                assert_eq!(
                    image(sql),
                    initial,
                    "both the debit and rest clear must roll back"
                );
                sql.query_drop("DROP TRIGGER rest_reject_write").unwrap();
                *done = true;
            }
        }
    }
    let failed = success.candidate.is_some() && !expected.store_ok;
    if failed {
        sql.query_drop("CREATE TRIGGER rest_source_failure BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original failed save' ").unwrap();
        let service_failure = counts.service.then(|| {
            let mut step = dof100_native_host::town_rest_session::prepare_step(
                store, &snapshot, row, before, operation, &context,
            )
            .unwrap();
            assert_eq!(step.failed_save, Some(StoreError::Unavailable));
            assert!(step.snapshot.is_none());
            let retained = step.cache.clone();
            step.before_publish(expected.end);
            step.after_publish(expected.end);
            assert_eq!(step.cache, retained);
            step
        });
        if !counts.service {
            assert!(matches!(
                store.prepare_town_rest(row, before, operation, &context),
                Err(StoreError::Unavailable)
            ));
        }
        sql.query_drop("DROP TRIGGER rest_source_failure").unwrap();
        assert_eq!(image(sql), initial);
        let failure = pure(
            &snapshot,
            row,
            before,
            operation,
            &TownRestContext {
                store_ok: false,
                ..context
            },
        );
        let after = failure.character.unwrap();
        if let Some(service) = service_failure {
            same_row(&service.character, &after);
            assert_eq!(service.cache, failure.cache);
            packets(&service.packets, expected.frames);
        }
        same_row(&after, expected.row);
        packets(&failure.packets, expected.frames);
        assert!(same_cache(
            failure.cache.as_ref(),
            expected.cache,
            before,
            expected.source_input,
            expected.start,
            expected.end
        ));
        counts.source_failures += 1;
        counts.steps += 1;
        return (after, failure.cache);
    }
    if !changed {
        no_updates(sql, true);
    }
    let (prepared, after) = if counts.service {
        use dof100_native_host::town_rest_session::{ResetStage, prepare_step};
        let mut service = if success.candidate.is_none() && !counts.no_read_proof {
            // Making the authority table absent proves that the cached source
            // path performs no SQL, rather than merely avoiding UPDATE.
            sql.query_drop("RENAME TABLE cn100_world TO rest_temporarily_hidden_world")
                .unwrap();
            let blocked = store.prepare_town_rest(row, before, operation, &context);
            let actual = prepare_step(store, &snapshot, row, before, operation, &context);
            sql.query_drop("RENAME TABLE rest_temporarily_hidden_world TO cn100_world")
                .unwrap();
            assert!(
                blocked.is_err(),
                "the actual Store SQL boundary must fail without its world table"
            );
            counts.no_read_proof = true;
            actual.unwrap()
        } else {
            prepare_step(store, &snapshot, row, before, operation, &context).unwrap()
        };
        assert!(service.failed_save.is_none());
        let stage = service.reset_stage;
        let original = service.cache.clone();
        service.before_publish(expected.end);
        if stage == ResetStage::AfterPublish {
            assert_eq!(service.cache, original);
        }
        service.after_publish(expected.end);
        assert_eq!(service.reset_stage, ResetStage::None);
        let finalized = service.cache.clone();
        service.before_publish(expected.end + 17);
        service.after_publish(expected.end + 19);
        assert_eq!(
            service.cache, finalized,
            "a completed stage never resets a retained timer again"
        );
        (
            dof100_native_host::store::PreparedSessionCommand {
                // A read-only source hook intentionally returns no new SQL
                // snapshot. Only the test's observation uses its prior view.
                snapshot: service.snapshot.unwrap_or_else(|| {
                    counts.fastpaths += 1;
                    dof100_native_host::store::NativeAccountSnapshot {
                        revision: snapshot.revision,
                        account: snapshot.account.clone(),
                        globals: snapshot.globals.clone(),
                        characters: snapshot.characters.clone(),
                    }
                }),
                character: service.character,
                packets: service.packets,
            },
            service.cache,
        )
    } else {
        store
            .prepare_town_rest(row, before, operation, &context)
            .unwrap()
    };
    if !changed {
        no_updates(sql, false);
        assert_eq!(image(sql), initial);
        counts.noops += 1;
    }
    same_row(&prepared.character, expected.row);
    packets(&prepared.packets, expected.frames);
    assert!(same_cache(
        after.as_ref(),
        expected.cache,
        before,
        expected.source_input,
        expected.start,
        expected.end
    ));
    assert_eq!(
        prepared.snapshot.revision,
        snapshot.revision + i64::from(changed)
    );
    assert_eq!(prepared.snapshot.globals, snapshot.globals);
    let final_image = image(sql);
    assert_eq!(final_image.accounts, initial.accounts);
    assert_eq!(final_image.documents, initial.documents);
    assert_eq!(
        serde_json::from_str::<Value>(&final_image.world.1).unwrap(),
        snapshot.globals
    );
    if matches!(operation, TownRestOperation::Recover(_))
        && prepared
            .packets
            .first()
            .is_some_and(|p| p.body.first() == Some(&1))
    {
        counts.paid += 1;
    }
    counts.steps += 1;
    (prepared.character, after)
}

#[test]
#[ignore = "actual original rest/C9 steps with isolated MySQL role/world faults; GitHub Actions only"]
fn actual_csharp_town_rest_atomic_payment_clock_save_failure_and_replay() {
    run(false);
}
#[test]
#[ignore = "actual C# rest/C9 steps through session assembly and staged cache publication; GitHub Actions only"]
fn actual_csharp_town_rest_session_atomic_core_post_and_reset_stages() {
    run(true);
}
fn run(service: bool) {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRest"];
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("isolated rest schema initialization failed: {error}"),
    };
    let mut sql = sql();
    let mut counts = Counts {
        service,
        ..Counts::default()
    };
    let mut guards = 0;
    sql.query_drop("CREATE TRIGGER rest_never_update_account BEFORE UPDATE ON cn100_accounts FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='rest must not update account'").unwrap();
    sql.query_drop("CREATE TRIGGER rest_never_update_document BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='rest must not update documents'").unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 34);
    for (index, case) in cases.iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let before = cache(&case["CacheBefore"]);
        let action = case["Action"].as_str().unwrap();
        if action == "profile" {
            continue;
        }
        if (action == "update" && (case["Selected"] != true || case["CurrentOwner"] != true))
            || (action == "leave" && case["Owner"] != row.account_id)
        {
            guards += 1;
            continue;
        }
        let globals = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
        let foreign = import(&mut sql, &account, &row, globals, 1000 + index as i64);
        step(
            &store,
            &mut sql,
            &row,
            before.as_ref(),
            if action == "leave" {
                TownRestOperation::Leave
            } else {
                TownRestOperation::Update
            },
            Expected {
                row: &expected,
                cache: &case["CacheAfter"],
                source_input: before.as_ref(),
                frames: &case["Frames"],
                phase: case["Phase"].as_str().unwrap(),
                owner: case["CurrentOwner"].as_bool().unwrap(),
                now: case["Now"].as_i64().unwrap(),
                start: case["TickBefore"].as_i64().unwrap(),
                end: case["TickAfter"].as_i64().unwrap(),
                store_ok: case["StoreOk"].as_bool().unwrap(),
            },
            &mut counts,
        );
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
    }
    let cases = data["StaminaCases"].as_array().unwrap();
    assert_eq!(cases.len(), 60);
    for (index, case) in cases.iter().enumerate() {
        if case["Selected"] != true || case["CurrentOwner"] != true {
            guards += 1;
            continue;
        }
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected_core: CharacterRecord =
            serde_json::from_value(case["CoreRow"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let before = cache(&case["CacheBefore"]);
        let source_core = cache(&case["CoreCache"]);
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let globals = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
        let foreign = import(&mut sql, &account, &row, globals, 2000 + index as i64);
        let phase = case["Phase"].as_str().unwrap();
        let now = case["Now"].as_i64().unwrap();
        let store_ok = case["StoreOk"].as_bool().unwrap();
        let (core, core_cache) = step(
            &store,
            &mut sql,
            &row,
            before.as_ref(),
            TownRestOperation::Recover(&body),
            Expected {
                row: &expected_core,
                cache: &case["CoreCache"],
                source_input: before.as_ref(),
                frames: &case["Frames"],
                phase,
                owner: true,
                now,
                start: case["TickBefore"].as_i64().unwrap(),
                end: case["CoreTickAfter"].as_i64().unwrap(),
                store_ok,
            },
            &mut counts,
        );
        let (after, after_cache) = step(
            &store,
            &mut sql,
            &core,
            core_cache.as_ref(),
            TownRestOperation::Update,
            Expected {
                row: &expected,
                cache: &case["CacheAfter"],
                source_input: source_core.as_ref(),
                frames: &case["PostFrames"],
                phase,
                owner: true,
                now,
                start: case["PostTickBefore"].as_i64().unwrap(),
                end: case["TickAfter"].as_i64().unwrap(),
                store_ok,
            },
            &mut counts,
        );
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
        if expected_core
            .state()
            .unwrap()
            .get("town_rest_seconds")
            .is_none()
            && case["Frames"]
                .as_array()
                .unwrap()
                .first()
                .is_some_and(|v| STANDARD.decode(v.as_str().unwrap()).unwrap()[16] == 1)
        {
            let initial = image(&mut sql);
            no_updates(&mut sql, true);
            let (repeat, retained) = store
                .prepare_town_rest(
                    &after,
                    after_cache.as_ref(),
                    TownRestOperation::Recover(&body),
                    &TownRestContext {
                        phase,
                        current_owner: true,
                        clock: TownRestClock {
                            current_tick: case["TickAfter"].as_i64().unwrap(),
                            reset_tick: case["TickAfter"].as_i64().unwrap(),
                        },
                        now,
                        store_ok: true,
                    },
                )
                .unwrap();
            no_updates(&mut sql, false);
            assert_eq!(image(&mut sql), initial);
            same_row(&repeat.character, &after);
            assert_eq!(retained, after_cache);
            assert_eq!(repeat.packets.len(), 2);
            assert_eq!(repeat.packets[0].body, [0, 19, 0]);
            assert_eq!(repeat.packets[1].body, [100]);
            counts.repeat += 1;
        }
    }
    if service {
        let network = &source["Game"]["TownRestNetwork"];
        let chains = network["Chains"].as_array().unwrap();
        assert_eq!(chains.len(), 4);
        for (index, chain) in chains.iter().enumerate() {
            let witness = chain["Steps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|step| step["Opcode"] == 7)
                .unwrap();
            let row: CharacterRecord = serde_json::from_value(witness["Input"].clone()).unwrap();
            let final_row: CharacterRecord =
                serde_json::from_value(witness["Final"].clone()).unwrap();
            let globals =
                &network["Worlds"][witness["BeforeWorldIndex"].as_u64().unwrap() as usize];
            let foreign = import(&mut sql, &account, &row, globals, 4000 + index as i64);
            let mut detached = cache(&witness["CacheBefore"]);
            let before = detached.clone();
            let snapshot = store.account_snapshot(&row.account_id).unwrap();
            let store_ok = chain["LeaveStoreOk"].as_bool().unwrap();
            let start = witness["TickBefore"].as_i64().unwrap();
            let end = witness["TickAfter"].as_i64().unwrap();
            let tick = (start..=end)
                .find(|tick| {
                    let plan = pure(
                        &snapshot,
                        &row,
                        before.as_ref(),
                        TownRestOperation::Leave,
                        &TownRestContext {
                            phase: "CharacterList",
                            current_owner: false,
                            clock: TownRestClock {
                                current_tick: *tick,
                                reset_tick: end,
                            },
                            now: witness["Now"].as_i64().unwrap(),
                            store_ok,
                        },
                    );
                    same_role(plan.character.as_ref().unwrap(), &final_row)
                })
                .unwrap();
            let context = TownRestContext {
                phase: "CharacterList",
                current_owner: false,
                clock: TownRestClock {
                    current_tick: tick,
                    reset_tick: end,
                },
                now: witness["Now"].as_i64().unwrap(),
                store_ok: true,
            };
            if !store_ok {
                sql.query_drop("CREATE TRIGGER rest_c7_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source C7 failed save'").unwrap();
            }
            let actual = dof100_native_host::town_rest_session::leave_after_deselect(
                &store,
                &row.account_id,
                row.id,
                &mut detached,
                &context,
            )
            .unwrap();
            if !store_ok {
                sql.query_drop("DROP TRIGGER rest_c7_fault").unwrap();
            }
            assert!(detached.is_none());
            if let Some(actual) = actual {
                assert!(actual.cache.is_none());
                same_row(&actual.character, &final_row);
                assert!(actual.packets.is_empty());
                assert_eq!(actual.failed_save.is_none(), store_ok);
            } else {
                same_row(&row, &final_row);
                assert!(store_ok);
            }
            assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
            // Missing persisted old rows still remove the matching cache first.
            sql.exec_drop(
                "DELETE FROM cn100_characters WHERE character_id=:id",
                params! {"id"=>row.id},
            )
            .unwrap();
            let mut missing = before;
            assert!(
                dof100_native_host::town_rest_session::leave_after_deselect(
                    &store,
                    &row.account_id,
                    row.id,
                    &mut missing,
                    &context
                )
                .unwrap()
                .is_none()
            );
            assert!(missing.is_none());
        }
    }
    sql.query_drop("DROP TRIGGER rest_never_update_account")
        .unwrap();
    sql.query_drop("DROP TRIGGER rest_never_update_document")
        .unwrap();
    assert!(
        counts.world_rollback
            && counts.role_rollback
            && counts.paid_world_rollback
            && counts.paid_role_rollback
    );
    assert!(
        counts.source_failures >= 4
            && counts.paid >= 10
            && counts.repeat >= 10
            && counts.noops > 70
            && guards > 0
    );
    println!(
        "NATIVE_TOWN_REST_TRANSACTION_PASS steps={} noops={} source-failures={} paid={} repeat={} world-role=atomic core-post=two-transactions leave-failure=cache-removed stale=guard owner=guard foreign=preserved documents=preserved",
        counts.steps, counts.noops, counts.source_failures, counts.paid, counts.repeat
    );
    if service {
        assert!(counts.no_read_proof && counts.fastpaths > 70);
        println!(
            "NATIVE_TOWN_REST_SESSION_TRANSACTION_PASS steps={} source-failures={} reset=before-or-after-exact core-post=independent-tx packet-bytes=source timer-preservation=exact stage-replay=zero",
            counts.steps, counts.source_failures
        );
        println!(
            "NATIVE_TOWN_REST_NO_SQL_CSHARP_PASS fastpaths={} real-world-table=temporarily-absent ordinary-store=failed source-cached-response=exact source-authority=unchanged",
            counts.fastpaths
        );
    }
}

#[test]
#[ignore = "actual two-role source unregister boundaries through real rest service transactions; GitHub Actions only"]
fn actual_csharp_town_rest_registered_role_selection_and_close_transactions() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRestSelectionSessions"];
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("isolated selection-rest schema initialization failed: {error}"),
    };
    let mut sql = sql();
    let mut saves = 0;
    let mut failures = 0;
    let mut cross = 0;
    let mut matched = 0;
    let mut fresh_gold = false;
    let chains = data["Chains"].as_array().unwrap();
    assert_eq!(chains.len(), 6);
    for (chain_index, chain) in chains.iter().enumerate() {
        for (step_index, witness) in chain["Steps"].as_array().unwrap().iter().enumerate() {
            let action = witness["Action"].as_str().unwrap();
            if matches!(
                action,
                "trusted-elapsed" | "external-store-commit" | "duplicate-c4"
            ) {
                continue;
            }
            let owned = witness["OwnedBefore"].as_array().unwrap();
            if owned.is_empty() {
                continue;
            }
            assert_eq!(owned.len(), 1);
            let old = owned[0].as_u64().unwrap() as u16;
            let before: Vec<CharacterRecord> =
                serde_json::from_value(witness["RowsBefore"].clone()).unwrap();
            let after: Vec<CharacterRecord> =
                serde_json::from_value(witness["RowsAfter"].clone()).unwrap();
            assert_eq!(before.len(), 2);
            let row = before.iter().find(|row| row.id == old).unwrap();
            let wanted = after.iter().find(|row| row.id == old).unwrap();
            let initial_cache = cache(&witness["CacheBefore"]);
            let globals = &data["Worlds"][witness["WorldIndex"].as_u64().unwrap() as usize];
            let foreign = import(
                &mut sql,
                &account,
                &before[0],
                globals,
                6000 + (chain_index * 100 + step_index) as i64,
            );
            let peer = &before[1];
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,2,:record)",params!{"id"=>peer.id,"account"=>&peer.account_id,"slot"=>peer.slot,"name"=>&peer.name,"record"=>serde_json::to_string(peer).unwrap()}).unwrap();
            let initial = image(&mut sql);
            let snapshot = store.account_snapshot(&account.id).unwrap();
            assert_eq!(snapshot.characters.len(), 2);
            let is_selection = witness["Opcode"] == 4;
            let selected_id = if action == "c7" {
                None
            } else if is_selection {
                Some(witness["Requested"].as_u64().unwrap() as u16)
            } else {
                witness["SelectedBefore"].as_u64().map(|id| id as u16)
            };
            let mut selected =
                selected_id.map(|id| before.iter().find(|row| row.id == id).unwrap().clone());
            let target_before = selected.clone();
            let fault = witness["Fault"].as_bool().unwrap();
            let begin = witness["TickBefore"].as_i64().unwrap();
            let end = witness["TickAfter"].as_i64().unwrap();
            let tick = (begin..=end)
                .find(|tick| {
                    let plan = pure(
                        &snapshot,
                        row,
                        initial_cache.as_ref(),
                        TownRestOperation::Leave,
                        &TownRestContext {
                            phase: if action == "c7" {
                                "CharacterList"
                            } else {
                                "Town"
                            },
                            current_owner: action != "c7",
                            clock: TownRestClock {
                                current_tick: *tick,
                                reset_tick: end,
                            },
                            now: witness["Now"].as_i64().unwrap(),
                            store_ok: !fault,
                        },
                    );
                    same_role(plan.character.as_ref().unwrap(), wanted)
                })
                .unwrap_or_else(|| {
                    panic!(
                        "source old-role boundary mismatch {} {action}",
                        chain["Name"]
                    )
                });
            let context = TownRestContext {
                phase: if action == "c7" {
                    "CharacterList"
                } else {
                    "Town"
                },
                current_owner: action != "c7",
                clock: TownRestClock {
                    current_tick: tick,
                    reset_tick: end,
                },
                now: witness["Now"].as_i64().unwrap(),
                store_ok: true,
            };
            let mut detached = initial_cache;
            if fault {
                sql.query_drop("CREATE TRIGGER rest_registered_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real registered-role rest failure'").unwrap();
            }
            let actual = dof100_native_host::town_rest_session::leave_registered(
                &store,
                &account.id,
                old,
                &mut selected,
                &mut detached,
                &context,
            )
            .unwrap()
            .unwrap();
            if fault {
                sql.query_drop("DROP TRIGGER rest_registered_fault")
                    .unwrap();
            }
            assert!(detached.is_none() && actual.cache.is_none());
            assert!(actual.packets.is_empty());
            same_row(&actual.character, wanted);
            if selected_id == Some(old) {
                matched += 1;
                same_row(selected.as_ref().unwrap(), wanted);
            } else {
                cross += 1;
                assert_eq!(
                    selected, target_before,
                    "saving old A must never overwrite newly selected B or cleared Selected"
                );
            }
            let persisted = store.characters(&account.id).unwrap();
            same_row(persisted.iter().find(|row| row.id == old).unwrap(), wanted);
            let untouched = before.iter().find(|row| row.id != old).unwrap();
            same_row(
                persisted.iter().find(|row| row.id == untouched.id).unwrap(),
                untouched,
            );
            assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
            let final_image = image(&mut sql);
            assert_eq!(final_image.accounts, initial.accounts);
            assert_eq!(final_image.documents, initial.documents);
            assert_eq!(
                serde_json::from_str::<Value>(&final_image.world.1).unwrap(),
                *globals
            );
            if fault {
                assert_eq!(actual.failed_save, Some(StoreError::Unavailable));
                assert_eq!(final_image, initial);
                failures += 1;
            } else {
                assert!(actual.failed_save.is_none());
                assert_eq!(final_image.world.0, initial.world.0 + 1);
                saves += 1;
            }
            if chain["Variant"] == 2 && action == "c4-second" {
                assert_eq!(wanted.state().unwrap()["gold"], 123456);
                assert_eq!(actual.character.state().unwrap()["gold"], 123456);
                fresh_gold = true;
            }
        }
    }
    assert_eq!((saves, failures, cross, matched), (11, 2, 7, 6));
    assert!(fresh_gold);
    println!(
        "NATIVE_TOWN_REST_REGISTERED_TRANSACTION_PASS source-lanes=6 saves=11 failures=2 selected-match=6 fresh-old-row=7 independent-gold=preserved target-role=preserved cache-removal=before-save owner-roster=actual-two foreign=preserved documents=preserved"
    );
}
