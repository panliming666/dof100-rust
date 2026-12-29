include!("aurora_rules.rs");
use dof100_native_host::{
    adventure::NativeAdventureProfile,
    entry_actor::ActorContext,
    room_loading::RoomRuntime,
    wisdom_pillar::{
        entry::CostSettings,
        rewards::RewardSettings,
        session::{self, Context, State},
    },
};

#[test]
#[ignore = "actual fd72 C16 six original throwing-stream prefixes and isolated SQL"]
fn actual_fd72_wisdom_entry_original_send_failures_and_volatile_stages() {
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
    assert_eq!(families.len(), 6);
    for family in families {
        let case = family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Name"] == "entry")
            .unwrap();
        assert_eq!(case["Error"], "IOException");
        seed(&mut sql, &case["Before"]);
        let selected = row(&case["Row"]);
        let snapshot = store.account_snapshot(&selected.account_id).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let ticks = case["RuntimeAfter"]["DungeonEnteredAtTicks"]
            .as_i64()
            .unwrap();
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
        let before = &case["RuntimeBefore"];
        let runtime = RoomRuntime {
            phase: before["Phase"].as_str().unwrap().into(),
            town: before["Town"].as_u64().unwrap() as u32,
            area: before["Area"].as_u64().unwrap() as u32,
            x: before["X"].as_i64().unwrap() as i32,
            y: before["Y"].as_i64().unwrap() as i32,
            dir: before["Dir"].as_u64().unwrap() as u8,
            backpack_init_sent: before["BackpackInitSent"].as_bool().unwrap(),
            room_load: before["RoomLoad"].as_bool().unwrap(),
            ..Default::default()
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
        let stop = family["Stop"].as_u64().unwrap() as usize;
        let mut attempted = 0;
        let mut delivered = Vec::new();
        let result = session::execute(
            &store,
            State {
                snapshot,
                selected,
                runtime,
            },
            &context,
            |p| {
                if let Some(packet) = p.packet {
                    let at = attempted;
                    attempted += 1;
                    if at == stop {
                        return Err(dof100_native_host::store::StoreError::Unavailable);
                    }
                    delivered.push(packet);
                }
                Ok(())
            },
        );
        assert!(result.fault.is_some());
        assert_eq!(attempted, stop + 1);
        assert_eq!(delivered.len(), stop);
        assert_eq!(
            result.state.selected,
            row(&case["SelectedAfter"]),
            "source committed logical role remains after send error"
        );
        compare(
            &mut sql,
            &case["After"],
            "entire actual source IO durable image",
        );
        let after = &case["RuntimeAfter"];
        let actual = &result.state.runtime;
        assert_eq!(actual.phase, after["Phase"].as_str().unwrap());
        assert_eq!(
            u64::from(actual.dungeon_id),
            after["DungeonId"].as_u64().unwrap()
        );
        assert_eq!(u64::from(actual.map_id), after["MapId"].as_u64().unwrap());
        assert_eq!(i64::from(actual.room), after["Room"].as_i64().unwrap());
        let pending: Option<[u32; 3]> =
            serde_json::from_value(after["PendingRoom"].clone()).unwrap();
        assert_eq!(
            actual.pending_room, pending,
            "N29 argument evaluation, before its send"
        );
        assert_eq!(
            actual.room_load,
            after["RoomLoad"].as_bool().unwrap(),
            "only the successful N29 write starts loading timing"
        );
        assert_eq!(
            actual.backpack_init_sent,
            after["BackpackInitSent"].as_bool().unwrap()
        );
        assert_eq!(
            actual.material_run_paid,
            after["MaterialRunPaid"].as_bool().unwrap()
        );
        assert_eq!(
            actual.pet_fatigue_paid,
            after["PetFatiguePaid"].as_i64().unwrap() as i32
        );
        assert_eq!(actual.dungeon_entered_at_ticks, ticks);
        assert_eq!(
            actual.wisdom.is_some(),
            !after["WisdomRewardPlan"].is_null()
        );
        if let Some(run) = actual.wisdom.as_ref() {
            assert_eq!(
                run.pillar_initialized,
                after["WisdomPillarInitialized"].as_bool().unwrap()
            );
            assert_eq!(
                run.loot_granted,
                after["WisdomLootGranted"].as_bool().unwrap()
            );
            assert!(run.boss_map == 100000222 || (100000491..=100000493).contains(&run.boss_map));
        }
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(delivered.len(), expected.len());
        for (packet, raw) in delivered.iter().zip(expected) {
            let raw = decode(raw);
            assert_eq!(
                (packet.class, packet.opcode),
                (raw[0], u16::from_le_bytes(raw[1..3].try_into().unwrap()))
            );
            if packet.opcode == 1774 {
                assert_eq!(packet.body.len(), 2);
                assert!(matches!(packet.body[0], 0 | 3 | 6));
                assert!(matches!(packet.body[1], 0 | 3 | 6));
            } else {
                assert_eq!(
                    packet.body,
                    raw[16..],
                    "complete actual nonrandom IO prefix body op={}",
                    packet.opcode
                );
            }
        }
    }
    println!(
        "\nNATIVE_FD72_WISDOM_ENTRY_IO_PASS cases=6 actual-source-prefix=true source-bodies-except-rng=true host=false"
    );
}
