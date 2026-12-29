// Keep all inherited Source/native transaction assertions and old tests.
include!("unique_avatar_transaction.rs");

#[test]
#[ignore = "actual fd72 send/getter/protection prefixes and isolated MySQL"]
fn actual_fd72_unique_avatar_source_publication_faults() {
    use dof100_native_host::{
        ordinary3_combat::{DrawKind, LootRandom},
        store::StoreError,
        unique_avatar::{Context, execute_with_random, publish},
    };
    struct Random(bool);
    impl LootRandom for Random {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 10000));
            assert!(!self.0);
            self.0 = true;
            Ok(9999)
        }
    }
    let path = std::env::var("CSHARP_UNIQUE_AVATAR_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let database = std::env::var("RUST_UNIQUE_AVATAR_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_unique_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_UNIQUE_AVATAR_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_unique_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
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
    let store = match NativeMysqlStore::initialize_empty(configuration()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(configuration()).unwrap(),
        Err(error) => panic!("unique isolated schema initialization: {error}"),
    };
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
    let cases = source["Publication"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    let mut io_faults = 0;
    let mut getter = 0;
    let mut restores = 0;
    let mut positive_pool_restores = 0;
    for case in cases {
        seed(&mut sql, &case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let snapshot = store.account_snapshot(&selected.account_id).unwrap();
        let positive = snapshot.globals["AccountFixedMaterials"][&selected.account_id]["Counts"]
            .as_array()
            .is_some_and(|v| v.iter().any(|n| n.as_i64().is_some_and(|n| n > 0)));
        if positive {
            positive_pool_restores += 1;
            // Keep the original source raw input. The verified positive
            // forward-view helper owns physical/CAS representation; this
            // test never replaces Selected or fabricates its hidden token.
            assert_eq!(case["SelectedMatchesCurrent"], true);
            let physical = snapshot
                .characters
                .iter()
                .find(|r| r.id == selected.id)
                .unwrap();
            let native =
                dof100_native_host::selection_switch::source_selected_runtime(&snapshot, physical)
                    .unwrap();
            assert_eq!(native.state().unwrap(), selected.state().unwrap());
        }
        let context = Context {
            current_owner: true,
            phase: "Town",
            special_run_kind: 0,
            special_run_party: 0,
            raid_channel: false,
            now: case["Now"].as_i64().unwrap(),
            fixed_revision: case["FixedRevision"].as_i64(),
        };
        let mut random = Random(false);
        let result = execute_with_random(
            &store,
            Some(&selected),
            &decode(&case["Body"]),
            &context,
            &mut random,
        )
        .unwrap();
        assert!(random.0);
        assert!(result.prepared.is_some());
        let saved = result.prepared.as_ref().unwrap();
        let logical = dof100_native_host::selection_switch::source_selected_runtime(
            &saved.snapshot,
            &saved.character,
        )
        .unwrap();
        assert_eq!(
            logical.state().unwrap(),
            row(&case["SelectedAfter"]).state().unwrap()
        );
        compare(
            &mut sql,
            &case["After"],
            "source failure keeps its one committed asset/account save",
        );
        let expected = case["Frames"].as_array().unwrap();
        let stop = case["Stop"].as_u64().map(|v| v as usize);
        let mut emitted = 0;
        let actual = publish(result, context.now, |packet| {
            if stop == Some(emitted) {
                return Err(StoreError::Unavailable);
            }
            let frame = decode(&expected[emitted]);
            assert_eq!(packet.class, frame[0]);
            assert_eq!(packet.opcode, u16::from_le_bytes([frame[1], frame[2]]));
            assert!(!packet.compressed);
            assert_eq!(
                packet.body,
                frame[16..],
                "entire original publication body {}",
                case["Variant"]
            );
            emitted += 1;
            Ok(())
        });
        assert_eq!(emitted, expected.len(), "entire real source prefix length");
        if stop.is_some() {
            assert_eq!(case["ExceptionType"], "IOException");
            assert_eq!(actual, Err(StoreError::Unavailable));
            io_faults += 1;
        } else if case["GetterFault"] == true {
            assert_eq!(case["ExceptionType"], "JsonException");
            assert_eq!(actual, Err(StoreError::InvalidRecord));
            getter += 1;
        } else {
            assert!(case["ExceptionType"].is_null());
            assert_eq!(actual, Ok(()));
            restores += 1;
        }
        compare(
            &mut sql,
            &case["After"],
            "publication leaves every durable authority exact",
        );
    }
    assert_eq!((io_faults, getter, restores), (5, 1, 1));
    assert_eq!(
        positive_pool_restores, 1,
        "actual old locks and positive fixed pool combination"
    );
    println!("\nNATIVE_FD72_UNIQUE_AVATAR_PUBLICATION_PASS cases=7 io=5 getter=1 locks=1");
}
