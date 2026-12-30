include!("protection_authority_tcp.rs");
use sha2::{Digest, Sha256};
#[test]
#[ignore = "fd72 real managed close and retained business ledger through HTTP/585/C8/C4"]
fn actual_fd72_closed_battle_pass_entry_tcp() {
    let bytes = std::fs::read(std::env::var("CSHARP_CLOSED_PASS_ENTRY_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_CLOSED_PASS_ENTRY_SHA256").unwrap()
    );
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        data["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(data["ClosedPass"], true);
    assert_eq!(data["Activity"]["MasterEnabled"], false);
    assert_eq!(data["SetupCases"].as_array().unwrap().len(), 2);
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    let name = std::env::var("RUST_GROWTH_EQUIP_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_growth_equip_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login = std::env::var("RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PROTECTION_AUTHORITY_MAC").unwrap();
    assert_eq!(login.len(), 32);
    assert_eq!(mac.len(), 12);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &name,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut total = 0;
    for (index, case) in cases.iter().enumerate() {
        eprintln!("CLOSED_PASS_ENTRY_TCP_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let owner = row(&case["Selected"]).account_id;
        let input = store.account_snapshot(&owner).unwrap();
        assert_eq!(input.globals["BattlePass"][&owner], data["Ledger"]);
        dof100_native_host::town_entry::retained_closed_pass_account(&input).unwrap();
        for key in ["DevilServices", "BladeSong", "RubyChests"] {
            let mut denied = input.clone();
            denied.globals[key] = serde_json::json!({owner.clone():{}});
            assert!(dof100_native_host::town_entry::retained_closed_pass_account(&denied).is_err());
        }
        let mut bad = input.clone();
        bad.globals["BattlePass"][&owner]["AccountId"] = serde_json::json!("foreign");
        assert!(dof100_native_host::town_entry::retained_closed_pass_account(&bad).is_err());
        // Existing execution entry points remain strict. Only the explicit
        // host policy below may admit this retained, disabled-account ledger.
        let all = input.characters.clone();
        let guild = dof100_native_host::guild::GuildRuntime::default();
        let target = all
            .iter()
            .find(|r| r.id == row(&case["Selected"]).id)
            .unwrap();
        let requested = RequestedRoster::from_physical(&input, target).unwrap();
        let context = dof100_native_host::selection_session::SelectionContext {
            target: target.id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let state = dof100_native_host::selection_session::SelectionSessionState {
            snapshot: input.clone(),
            selected: None,
            runtime: Default::default(),
            adventure: None,
            auction: None,
            guild_circles: serde_json::json!({}),
            scene_guild: 0,
            scene_circle: 0,
            arad_refresh_at: 0,
            entry_quest_sync_pending: false,
        };
        let mut publications = 0;
        let strict = dof100_native_host::selection_session::execute_requested(
            &store,
            state,
            &context,
            &requested,
            || (case["EntryMillis"].as_u64().unwrap() / 1000) as i64,
            |_, _| {
                publications += 1;
                Ok(())
            },
        );
        assert!(!strict.completed && strict.close_transport);
        assert_eq!(
            strict.failure.unwrap().error,
            dof100_native_host::store::StoreError::InvalidRecord
        );
        assert_eq!(publications, 0);
        check_physical(&mut sql, &case["Before"]);
        seed(&mut sql, &case["AfterRoster"]);
        let mut service_state = strict.state;
        service_state.snapshot = store.account_snapshot(&owner).unwrap();
        let fresh = service_state
            .snapshot
            .characters
            .iter()
            .find(|r| r.id == target.id)
            .unwrap();
        let fresh_requested =
            RequestedRoster::from_physical(&service_state.snapshot, fresh).unwrap();
        let service = dof100_native_host::selection_session::execute_retained_closed_pass_requested(
            &store,
            service_state,
            &context,
            &fresh_requested,
            None,
            || (case["EntryMillis"].as_u64().unwrap() / 1000) as i64,
            |_, _| Ok(()),
        );
        assert!(
            service.completed,
            "closed pass service failure: {:?}",
            service.failure
        );
        same_row(
            service.state.selected.as_ref().unwrap(),
            &row(&case["Selected"]),
        );
        check_physical(&mut sql, &case["After"]);
        seed(&mut sql, &case["Before"]);
        let now = case["NowMillis"].as_u64().unwrap();
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        assert_eq!(
            AuthService::new(store.clone(), pending.clone())
                .login(
                    &serde_json::to_vec(
                        &serde_json::json!({"account":owner,"password":login,"mac":mac})
                    )
                    .unwrap(),
                    now
                )
                .unwrap()
                .status,
            200
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let activity = ClosedActivity::new(&data["Activity"]);
        let server = NativeGameServer::start_with_clock_and_activity_file_and_arad_entropy(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
            Some(activity.path.clone()),
            Arc::new(observed_arad::ObservedArad::new(&owner, &data["EntryEntropy"]).unwrap()),
        )
        .unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        frame(&mut stream);
        client(
            &mut stream,
            585,
            &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
        );
        client(&mut stream, 8, &[]);
        let roster = barrier(&mut stream, false, true);
        let expected = case["LoginFrames"]
            .as_array()
            .unwrap()
            .iter()
            .chain(case["RosterFrames"].as_array().unwrap());
        assert_eq!(roster.len(), expected.clone().count());
        for (actual, expected) in roster.iter().zip(expected) {
            compare(actual, expected);
        }
        check_physical(&mut sql, &case["AfterRoster"]);
        clock
            .0
            .store(case["EntryMillis"].as_u64().unwrap(), Ordering::SeqCst);
        client(&mut stream, 4, &[case["Index"].as_u64().unwrap() as u8, 0]);
        let frames = barrier(&mut stream, true, true);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len());
        for (actual, expected) in frames.iter().zip(expected) {
            compare(actual, expected);
        }
        total += frames.len();
        check_physical(&mut sql, &case["After"]);
        assert_eq!(
            store.account_snapshot(&owner).unwrap().globals["BattlePass"][&owner],
            data["Ledger"]
        );
        drop(stream);
        server.stop();
    }
    println!(
        "\nNATIVE_FD72_CLOSED_PASS_ENTRY_TCP_PASS sessions=3 frames={total} retained=true original-http=true"
    );
}

struct ClosedActivity {
    path: std::path::PathBuf,
}
impl ClosedActivity {
    fn new(value: &Value) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "dof100-closed-pass-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("activities.json");
        std::fs::write(&path, value.to_string()).unwrap();
        Self { path }
    }
}
impl Drop for ClosedActivity {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir(self.path.parent().unwrap());
    }
}
