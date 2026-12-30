include!("growth_equip_ticket_tcp.rs");

#[test]
#[ignore = "original retained C44 authority versus C507 fresh FindCharacter through the actual socket host"]
fn actual_fd72_slot_ticket_authority_native_tcp() {
    let bytes = std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_EDGES_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_EDGES_SHA256").unwrap()
    );
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        data["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = data["BoundaryCases"].as_array().unwrap();
    assert_eq!(cases.len(), 35);
    let name = std::env::var("RUST_GROWTH_EQUIP_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_growth_equip_rust_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PROTECTION_AUTHORITY_MAC").unwrap();
    assert_eq!(login_password.len(), 32);
    assert_eq!(mac.len(), 12);
    let store = Arc::new(
        NativeMysqlStore::open(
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
    for (stale_name, fresh_name, hidden) in [
        ("stale-raw44", "fresh-raw507", false),
        ("stale-hidden44", "fresh-hidden507", true),
    ] {
        eprintln!("GROWTH_EQUIP_AUTHORITY_TCP_PAIR hidden={hidden}");
        let stale = cases
            .iter()
            .find(|case| case["Name"] == stale_name)
            .unwrap();
        let fresh = cases
            .iter()
            .find(|case| case["Name"] == fresh_name)
            .unwrap();
        let selected = row(&stale["SelectedBefore"]);
        let owner = &selected.account_id;
        seed(&mut sql, &stale["BeforeExternal"]);
        let now = stale["NowMillis"].as_u64().unwrap();
        let input = store.account_snapshot(owner).unwrap();
        let target = input
            .characters
            .iter()
            .find(|row| row.id == selected.id)
            .unwrap();
        let row_ok =
            dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch(target)
                .is_ok();
        let deferred = ["DevilServices", "BattlePass", "BladeSong", "RubyChests"]
            .iter()
            .enumerate()
            .fold(0u8, |bits, (index, key)| {
                bits | if input
                    .globals
                    .get(*key)
                    .and_then(|value| value.get(owner))
                    .is_some_and(|value| !value.is_null())
                {
                    1 << index
                } else {
                    0
                }
            });
        let all = input.characters.clone();
        let guild = dof100_native_host::guild::GuildRuntime::default();
        let context = dof100_native_host::selection_session::SelectionContext {
            target: selected.id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let state = dof100_native_host::selection_session::SelectionSessionState {
            snapshot: input,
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
        let admission = dof100_native_host::selection_session::validate_admission(
            &state,
            all.iter().find(|row| row.id == selected.id).unwrap(),
            &context,
            (now / 1000) as i64,
        )
        .is_ok();
        eprintln!(
            "FIXTURE_SELECTION_PRECONDITION row={} deferred={} admission={}",
            usize::from(row_ok),
            deferred,
            usize::from(admission)
        );
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &serde_json::json!({"account":owner,"password":login_password,"mac":mac})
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
        let server = NativeGameServer::start_with_clock_and_arad_entropy(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
            Arc::new(observed_arad::ObservedArad::new(owner, &data["EntryEntropy"]).unwrap()),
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
        eprintln!(
            "FIXTURE_CHECKPOINT ticket_auth_roster index={}",
            usize::from(hidden)
        );
        barrier(&mut stream, false, true);
        assert_eq!(row(&stale["CacheBefore"][0]["Row"]).id, selected.id);
        // Original Host.Prepare selects roster index zero, not CharRow.Slot.
        client(&mut stream, 4, &[0, 0]);
        eprintln!(
            "FIXTURE_CHECKPOINT ticket_auth_selection index={}",
            usize::from(hidden)
        );
        barrier_observed(&mut stream, true, true, |packet| {
            if packet[0] == 1 && u16::from_le_bytes([packet[1], packet[2]]) == 4 {
                if let Some(byte) = packet.get(16) {
                    eprintln!("FIXTURE_CHECKPOINT ticket_select_byte index={byte}");
                }
                if let Some(code) = packet.get(17) {
                    eprintln!("FIXTURE_CHECKPOINT ticket_select_code index={code}");
                }
            }
        });
        check_physical(&mut sql, &stale["BeforeExternal"]);
        for (index, step) in stale["ExternalSteps"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            if hidden {
                let peer = row(&step["Row"]);
                assert_ne!(peer.id, selected.id);
                assert_eq!(peer.account_id, *owner);
                external_authority(
                    &store,
                    owner,
                    &serde_json::json!({"Kind":"fixed","Character":peer.id,"Delta":if index == 0 {1} else {-1}}),
                );
            } else {
                let snapshot = store.account_snapshot(owner).unwrap();
                store
                    .save_native_character_no_cera_delta_stage(&snapshot, &row(&step["Row"]))
                    .unwrap();
            }
        }
        check_physical(&mut sql, &stale["Before"]);
        for case in [stale, fresh] {
            eprintln!("FIXTURE_CHECKPOINT ticket_auth_command index={total}");
            clock
                .0
                .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
            client(
                &mut stream,
                case["Opcode"].as_u64().unwrap() as u16,
                &decode(&case["Body"]),
            );
            for expected in case["Frames"].as_array().unwrap() {
                compare(&frame(&mut stream), expected);
                total += 1;
            }
            barrier(&mut stream, true, false);
            check_physical(&mut sql, &case["After"]);
        }
        drop(stream);
        server.stop();
        check_physical(&mut sql, &fresh["After"]);
    }
    assert_eq!(total, 22);
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_AUTHORITY_TCP_PASS sessions=2 requests=4 frames=22 old44-rejected=2 fresh507-saved=2"
    );
}
