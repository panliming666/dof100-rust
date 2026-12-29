// Reuse the already reviewed private SQL import/comparison helpers and keep
// every inherited raw-state/world/document assertion unchanged.
include!("aurora_rules.rs");

#[test]
#[ignore = "actual fd72 C44 source families and isolated jar MySQL"]
fn actual_fd72_jar_contract_atomic_store_and_lazy_prefixes() {
    use dof100_native_host::{
        gold_contract_purchase::Perks,
        jar_contract::{Context, execute, publish},
        store::StoreError,
    };
    let path = std::env::var("CSHARP_JAR_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let database = std::env::var("RUST_JAR_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_jar_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_JAR_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_jar_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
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
    let families = source["Contract"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 4);
    let (mut total, mut commits) = (0, 0);
    for family in families {
        let cases = family["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 16);
        for case in cases {
            seed(&mut sql, &case["Before"]);
            let before = row(&case["Row"]);
            let now = case["Now"].as_i64().unwrap();
            let context = Context {
                current_owner: true,
                phase: "Town",
                now,
                fixed_revision: case["FixedRevision"].as_i64(),
                perks: Perks {
                    room_type: Some(128),
                    black_diamond: false,
                    reward_grade: true,
                    epic: true,
                },
            };
            let fault = case["SqlFault"] == true;
            if fault {
                sql.query_drop("CREATE TRIGGER jar_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated jar failure'").unwrap();
            }
            let actual = execute(&store, Some(&before), &decode(&case["Body"]), &context)
                .unwrap()
                .expect("owned four contract source case");
            if fault {
                sql.query_drop("DROP TRIGGER jar_fault").unwrap();
            }
            assert_eq!(
                actual.prepared.is_some(),
                case["Saved"].as_bool().unwrap(),
                "{}",
                case["Name"]
            );
            compare(
                &mut sql,
                &case["After"],
                "every source asset/premium/world boundary",
            );
            let expected = case["Frames"].as_array().unwrap();
            let mut emitted = 0;
            let result = publish(
                actual,
                context.perks,
                || Ok::<_, StoreError>(now),
                |packet| {
                    let frame = decode(&expected[emitted]);
                    assert_eq!(packet.class, frame[0]);
                    assert_eq!(packet.opcode, u16::from_le_bytes([frame[1], frame[2]]));
                    assert_eq!(
                        packet.body,
                        frame[16..],
                        "entire source ordered body {}",
                        case["Name"]
                    );
                    assert!(!packet.compressed);
                    emitted += 1;
                    Ok(())
                },
            );
            assert_eq!(
                emitted,
                expected.len(),
                "entire source getter/error prefix {}",
                case["Name"]
            );
            if case["Error"].is_null() {
                assert_eq!(result, Ok(()));
            } else {
                assert!(matches!(result, Err(StoreError::InvalidRecord)));
            }
            compare(
                &mut sql,
                &case["After"],
                "publishing never joins another save",
            );
            total += 1;
            commits += usize::from(case["Saved"] == true);
        }
    }
    assert_eq!((total, commits), (64, 24));
    println!("\nNATIVE_FD72_JAR_CONTRACT_SQL_PASS families=4 cases=64 commits=24");
}
