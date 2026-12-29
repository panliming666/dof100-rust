include!("aurora_rules.rs");
use dof100_native_host::{
    adventure::NativeAdventureProfile,
    entry_actor::ActorContext,
    room_loading::RoomRuntime,
    wisdom_pillar::{
        self,
        entry::CostSettings,
        rewards::RewardSettings,
        session::{self, Context, State},
    },
};

#[test]
#[ignore = "fd72 original paid Wisdom entry and isolated SQL save/publication stages"]
fn actual_fd72_wisdom_entry_sql_and_publication_prefixes() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let database = std::env::var("RUST_WISDOM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_wisdom_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_WISDOM_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_wisdom_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = NativeMysqlStore::initialize_empty(config).unwrap();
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
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 2);
    let mut passes = 0;
    for family in families {
        let case = family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Name"] == "entry")
            .unwrap();
        let selected = row(&case["Row"]);
        let ticks = case["RuntimeAfter"]["DungeonEnteredAtTicks"]
            .as_i64()
            .unwrap();
        let now = (ticks - 621_355_968_000_000_000) / 10_000_000;
        let view = &case["RuntimeBefore"];
        let runtime = RoomRuntime {
            phase: view["Phase"].as_str().unwrap().into(),
            town: view["Town"].as_u64().unwrap() as u32,
            area: view["Area"].as_u64().unwrap() as u32,
            x: view["X"].as_i64().unwrap() as i32,
            y: view["Y"].as_i64().unwrap() as i32,
            dir: view["Dir"].as_u64().unwrap() as u8,
            ..Default::default()
        };
        // Every run imports its entire actual pre-entry authority image.
        for failure in [None, Some(0usize), Some(1), Some(2), Some(39), Some(40)] {
            seed(&mut sql, &case["Before"]);
            let snapshot = store.account_snapshot(&selected.account_id).unwrap();
            let profile = NativeAdventureProfile::from_snapshot(&snapshot, now).unwrap();
            let actor = ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: false,
                speech_standing: 0,
                guild_id: 0,
                guild_group: 0,
            };
            let costs = CostSettings::default();
            let body = decode(&case["Body"]);
            let context = Context {
                members: 1,
                current_owner: true,
                body: &body,
                now,
                entered_ticks: ticks,
                actor: &actor,
                costs: &costs,
                rewards: RewardSettings::default(),
                fatigue_multiplier: 1,
                loopback: true,
            };
            let state = State {
                snapshot,
                selected: selected.clone(),
                runtime: runtime.clone(),
            };
            let mut delivered = Vec::new();
            let mut attempts = 0;
            let result = session::execute(&store, state, &context, |publication| {
                if let Some(packet) = publication.packet {
                    let index = attempts;
                    attempts += 1;
                    if failure == Some(index) {
                        return Err(dof100_native_host::store::StoreError::Unavailable);
                    }
                    delivered.push(packet);
                }
                Ok(())
            });
            assert_eq!(
                result.fault.is_some(),
                failure.is_some(),
                "publication boundary remains visible"
            );
            assert_eq!(
                result.state.selected,
                row(&case["SelectedAfter"]),
                "committed debit survives every failed send"
            );
            compare(
                &mut sql,
                &case["After"],
                "entire actual original paid entry persistence",
            );
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(delivered.len(), failure.unwrap_or(expected.len()));
            for (i, (packet, raw)) in delivered.iter().zip(expected).enumerate() {
                let raw = decode(raw);
                assert_eq!(
                    (packet.class, packet.opcode),
                    (raw[0], u16::from_le_bytes(raw[1..3].try_into().unwrap())),
                    "exact source packet order index={i}"
                );
                if packet.opcode == 1774 {
                    assert_eq!(packet.body.len(), 2);
                    assert!(matches!(packet.body[0], 0 | 3 | 6));
                    assert!(matches!(packet.body[1], 0 | 3 | 6));
                } else {
                    assert_eq!(
                        packet.body,
                        raw[16..],
                        "entire nonrandom original body index={i}"
                    );
                }
            }
            if failure == Some(0) {
                assert_eq!(result.state.runtime.map_id, runtime.map_id);
                assert!(result.state.runtime.wisdom.is_none());
                assert!(!result.admitted);
            } else {
                let run = result.state.runtime.wisdom.as_ref().unwrap();
                assert!(!run.pillar_initialized);
                assert!(!run.loot_granted);
                assert!(wisdom_pillar::reward_actor(run.boss_map).unwrap() > 0);
                assert!(result.admitted);
            }
            passes += 1;
        }
        // A real MySQL world write failure retains every source input byte and
        // only emits the original failed-payment ACK, without phantom entry.
        seed(&mut sql, &case["Before"]);
        let snapshot = store.account_snapshot(&selected.account_id).unwrap();
        let profile = NativeAdventureProfile::from_snapshot(&snapshot, now).unwrap();
        let actor = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let costs = CostSettings::default();
        let body = decode(&case["Body"]);
        let context = Context {
            members: 1,
            current_owner: true,
            body: &body,
            now,
            entered_ticks: ticks,
            actor: &actor,
            costs: &costs,
            rewards: RewardSettings::default(),
            fatigue_multiplier: 1,
            loopback: true,
        };
        sql.query_drop("CREATE TRIGGER wisdom_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom entry failure'").unwrap();
        let mut frames = Vec::new();
        let failed = session::execute(
            &store,
            State {
                snapshot,
                selected: selected.clone(),
                runtime: runtime.clone(),
            },
            &context,
            |p| {
                if let Some(packet) = p.packet {
                    frames.push(packet);
                }
                Ok(())
            },
        );
        sql.query_drop("DROP TRIGGER wisdom_fault").unwrap();
        assert!(failed.fault.is_none());
        assert!(!failed.admitted);
        assert_eq!(failed.state.selected, selected);
        assert!(failed.state.runtime.wisdom.is_none());
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].body, [0, 20, 0]);
        compare(
            &mut sql,
            &case["Before"],
            "real failed entry rolls back all authority",
        );
        passes += 1;
    }
    assert_eq!(passes, 14);
    println!(
        "\nNATIVE_FD72_WISDOM_ENTRY_SQL_PASS cases=14 original-debit=true source-bodies-except-rng=true host=false"
    );
}
