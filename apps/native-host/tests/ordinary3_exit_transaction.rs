use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::ActorContext,
    ordinary3_exit::Ordinary3ExitContext,
    ordinary3_exit_session::prepare_exit,
    room_loading::RoomRuntime,
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
    town_entry::EntryPacket,
    town_rest::{TownRestCache, TownRestClock, TownRestContext},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::io::Read;

fn frames(actual: &[EntryPacket], expected: &Value, name: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "complete dispatch {name}");
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        let native = encode_native_server_packet(
            MessageKey {
                class: actual.class,
                opcode: actual.opcode,
            },
            u16::from_le_bytes(expected[11..13].try_into().unwrap()),
            &actual.body,
            actual.compressed,
        )
        .unwrap();
        if actual.class == 0 && actual.opcode == 342 {
            assert_eq!(&native[..3], &expected[..3]);
            assert_eq!(&native[7..16], &expected[7..16]);
            let (mut a, mut b) = (Vec::new(), Vec::new());
            flate2::read::ZlibDecoder::new(actual.body.as_slice())
                .read_to_end(&mut a)
                .unwrap();
            flate2::read::ZlibDecoder::new(&expected[16..])
                .read_to_end(&mut b)
                .unwrap();
            assert_eq!(a, b, "full quest bitmap {name}");
        } else {
            assert_eq!(native, expected, "all frame bytes {name}");
        }
    }
}

#[test]
#[ignore = "original C42 independent retreat/title saves and actual MySQL failures; GitHub Actions only"]
fn actual_csharp_ordinary_three_exit_independent_commits_partial_failure_and_post_update() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreeExit"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 22);
    let database = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_rest_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        &password,
    )
    .unwrap();
    let store = match NativeMysqlStore::initialize_empty(config.clone()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config).unwrap(),
        Err(e) => panic!("isolated schema: {e}"),
    };
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let (mut resets, mut two_saves, mut partials, mut rejected) = (0, 0, 0, 0);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let physical: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:record)",params!{"id"=>&account.id,"record"=>serde_json::to_string(&account).unwrap()}).unwrap();
        let mut foreign = physical.clone();
        foreign.id = 60001;
        foreign.account_id = "ordinary_exit_foreign".to_owned();
        foreign.name = "exit-foreign".to_owned();
        foreign.slot = 0;
        let mut peer_account = account.clone();
        peer_account.id = foreign.account_id.clone();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,1,:record)",params!{"id"=>&peer_account.id,"record"=>serde_json::to_string(&peer_account).unwrap()}).unwrap();
        for (ordinal, role) in [&physical, &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:record)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop(
            "UPDATE cn100_world SET revision=100,globals_json=:globals WHERE singleton=1",
            params! {"globals"=>case["BeforeWorld"].to_string()},
        )
        .unwrap();
        sql.query_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',7,'{\"foreign\":[9,8,7]}')").unwrap();
        let documents: Vec<(String, i64, String)> = sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 100,
            account: account.clone(),
            characters: vec![row.clone()],
            globals: case["BeforeWorld"].clone(),
        };
        let actor = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: case["Actor"]["AdventureName"].as_str().unwrap(),
            adventure_level: case["Actor"]["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: case["Actor"]["SkillContract"].as_bool().unwrap(),
            speech_standing: case["Actor"]["Standing"].as_i64().unwrap() as i32,
            guild_id: 0,
            guild_group: 0,
        };
        let context = Ordinary3ExitContext {
            selected: case["Selected"].as_bool().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            now_millis: case["NowMillis"].as_i64().unwrap(),
            runtime: &runtime,
            actor: &actor,
            rest_store_ok: true,
            title_store_ok: true,
            pending_clear: false,
            unclaimed_free_card: false,
        };
        let variant = case["Variant"].as_u64().unwrap();
        if variant == 14 {
            sql.query_drop("CREATE TRIGGER exit_stage_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='exit whole failure'").unwrap();
        }
        if variant == 20 || variant == 21 {
            let (path, value) = if variant == 20 {
                ("$.title_actions.\"6539\"", 1)
            } else {
                ("$.town_rest_seconds", 600)
            };
            sql.query_drop(format!("CREATE TRIGGER exit_stage_role BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF COALESCE(CAST(JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'{path}')) AS SIGNED),0)={value} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='exit independent failure'; END IF; END")).unwrap();
        }
        let cache: Option<TownRestCache> = (!case["RestBefore"].is_null()).then(|| {
            let mut value = case["RestBefore"].clone();
            value["Tick"] = 1000.into();
            serde_json::from_value(value).unwrap()
        });
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let mut ticks = 0;
        let mut step = prepare_exit(
            &store,
            &snapshot,
            &row,
            &body,
            &context,
            cache.as_ref(),
            || {
                ticks += 1;
                Ok(2000)
            },
        )
        .unwrap();
        if variant == 14 {
            sql.query_drop("DROP TRIGGER exit_stage_world").unwrap();
        }
        if variant == 20 || variant == 21 {
            sql.query_drop("DROP TRIGGER exit_stage_role").unwrap();
        }
        if context.selected && context.current_owner {
            let post = dof100_native_host::town_rest_session::prepare_step(
                &store,
                &step.snapshot,
                &step.character,
                step.rest_cache.as_ref(),
                dof100_native_host::store::TownRestOperation::Update,
                &TownRestContext {
                    phase: &step.runtime.phase,
                    current_owner: true,
                    clock: TownRestClock {
                        current_tick: 2000,
                        reset_tick: 2000,
                    },
                    now: context.now,
                    store_ok: true,
                },
            )
            .unwrap();
            assert!(
                post.snapshot.is_none(),
                "rest was reset before title and remains a cache-only post"
            );
            step.packets.extend(post.packets);
            step.rest_cache = post.cache;
        }
        frames(&step.packets, &case["Frames"], &case["Name"]);
        let expected: CharacterRecord = serde_json::from_value(if context.selected {
            case["SelectedAfter"].clone()
        } else {
            case["PhysicalAfterRow"].clone()
        })
        .unwrap();
        assert_eq!(
            step.character.state().unwrap(),
            expected.state().unwrap(),
            "selected {}",
            case["Name"]
        );
        let mut metadata = expected;
        metadata.state_json = step.character.state_json.clone();
        assert_eq!(step.character, metadata);
        assert_eq!(
            step.runtime,
            serde_json::from_value::<RoomRuntime>(case["AfterRuntime"].clone()).unwrap()
        );
        let actual = store
            .characters(&row.account_id)
            .unwrap()
            .into_iter()
            .find(|r| r.id == row.id)
            .unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        assert_eq!(actual.state().unwrap(), expected.state().unwrap());
        let world = store.account_snapshot(&row.account_id).unwrap();
        assert_eq!(world.globals, case["AfterWorld"]);
        assert_eq!(
            store.characters(&foreign.account_id).unwrap(),
            vec![foreign]
        );
        let current_documents: Vec<(String, i64, String)> = sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap();
        assert_eq!(current_documents, documents);
        assert_eq!(ticks, usize::from(step.reset_tick.is_some()));
        if let Some(cache) = step.rest_cache.as_ref() {
            if step.reset_tick.is_some() {
                assert_eq!(
                    (cache.left_ms, cache.tick, cache.running, cache.display),
                    (600000, 2000, true, 50)
                );
                resets += 1;
            }
        }
        match variant {
            20 => {
                assert!(step.rest_failed.is_none() && step.title_failed.is_some());
                assert_eq!(world.revision, 101);
                partials += 1;
            }
            21 => {
                assert!(step.rest_failed.is_some() && step.title_failed.is_none());
                assert_eq!(world.revision, 101);
                partials += 1;
            }
            14 | 15 => {
                assert!(step.rest_failed.is_some());
                assert_eq!(world.revision, 100);
                rejected += 1;
            }
            _ => {
                if world.revision == 102 {
                    two_saves += 1;
                }
            }
        }
    }
    assert!(resets >= 8 && two_saves >= 1);
    assert_eq!((partials, rejected), (2, 2));
    println!(
        "NATIVE_ORDINARY3_EXIT_TRANSACTION_PASS cases=22 resets={resets} two-independent-saves={two_saves} partials=2 stale-and-world=2 foreign=preserved documents=unchanged core-and-post=source"
    );
}
