include!("classic_jar_transaction.rs");

#[test]
#[ignore = "actual original five IOException positions, exact committed SQL/cache and ordered frame prefixes"]
fn actual_fd72_classic_jar_source_io_committed_prefixes() {
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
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
    let store = NativeMysqlStore::initialize_empty(configuration).unwrap();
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
    let cases = source["Classic"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 6);
    let settings: dof100_native_host::activity_control::ActivitySnapshot =
        serde_json::from_value(source["Classic"]["Settings"].clone()).unwrap();
    for case in cases {
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        seed(&mut sql, &case["Before"]);
        let before = row(&case["Row"]);
        let fixed_revision = case["Row"]["FixedMaterialRevision"].as_i64();
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let state = State {
            snapshot,
            selected: Some(before),
            auction: Some(JourneyDocument {
                revision: mailbox(&case["Before"])["Revision"].as_i64().unwrap(),
                document: Some(case["CacheBefore"].clone()),
            }),
            reminder: case["ClockBefore"]["Reminder"].as_i64().unwrap(),
            queued_bytes: case["ClockBefore"]["QueuedBytes"].as_i64().unwrap() as i32,
            before_reply: case["ClockBefore"]["BeforeReply"].as_bool().unwrap(),
            clock_character: Some(case["ClockBefore"]["Character"].as_u64().unwrap() as u16),
        };
        let context = Context {
            current_owner: true,
            phase: "Town",
            special_kind: 0,
            special_party: 0,
            raid_channel: false,
            fixed_revision,
        };
        let receipt = case["After"]["Globals"]["LatestAuctionChange"]
            .as_str()
            .unwrap();
        let change = json!({"Added":{"Festivals":case["CacheAfter"]["Festivals"].clone()}});
        let mut random = observed(&change);
        let now = case["Now"].as_i64().unwrap();
        let mut attempts = 0;
        let mut published = 0;
        let result = session::execute_with_random(
            &store,
            state,
            &decode(&case["Body"]),
            &context,
            Callbacks {
                clock: || Ok(now),
                configuration: || Ok(settings.clone()),
                mark_reply: || Ok(0),
                publish:
                    |out: &session::Outcome,
                     _,
                     packets: &[dof100_native_host::town_entry::EntryPacket]| {
                        for packet in packets {
                            let capture = &case["Captures"][attempts];
                            let expected = decode(&capture["Frame"]);
                            assert_eq!(packet.class, expected[0]);
                            assert_eq!(
                                packet.opcode,
                                u16::from_le_bytes([expected[1], expected[2]])
                            );
                            assert!(!packet.compressed);
                            assert_eq!(
                                packet.body,
                                expected[16..],
                                "whole original body at failure {fail_at} attempt {attempts}"
                            );
                            compare(
                                &mut sql,
                                &capture["Image"],
                                "actual source write-attempt committed SQL prefix",
                            );
                            assert_eq!(
                                out.state.selected.as_ref().unwrap(),
                                &row(&capture["Selected"])
                            );
                            assert_eq!(
                                out.state.auction.as_ref().unwrap().document.as_ref(),
                                Some(&capture["Cache"])
                            );
                            assert_eq!(
                                out.state.reminder,
                                capture["Clock"]["Reminder"].as_i64().unwrap()
                            );
                            assert_eq!(
                                out.state.queued_bytes as i64,
                                capture["Clock"]["QueuedBytes"].as_i64().unwrap()
                            );
                            attempts += 1;
                            if attempts == fail_at {
                                return Err(StoreError::Unavailable);
                            }
                            let committed_frame = decode(&case["Frames"][published]);
                            assert_eq!(packet.body, committed_frame[16..]);
                            published += 1;
                        }
                        Ok(())
                    },
            },
            &mut random,
            Some(receipt),
        );
        assert_eq!(result.failure.is_some(), fail_at > 0);
        assert_eq!(attempts, case["Attempted"].as_array().unwrap().len());
        assert_eq!(published, case["Frames"].as_array().unwrap().len());
        assert!(random.0.is_empty());
        assert!(
            result.prepared.is_some(),
            "all output errors happen after the three real save stages"
        );
        compare(
            &mut sql,
            &case["After"],
            "entire source IO failure durable image",
        );
        assert_eq!(
            result.state.selected.as_ref().unwrap(),
            &row(&case["SelectedAfter"])
        );
        assert_eq!(
            result.state.auction.as_ref().unwrap().document.as_ref(),
            Some(&case["CacheAfter"])
        );
        assert_eq!(
            result.state.reminder,
            case["ClockAfterCommand"]["Reminder"].as_i64().unwrap()
        );
        assert_eq!(
            result.state.queued_bytes as i64,
            case["ClockAfterCommand"]["QueuedBytes"].as_i64().unwrap()
        );
    }
    println!("\nNATIVE_FD72_CLASSIC_JAR_PUBLICATION_PASS cases=6 source-io=5 commits=6");
}
