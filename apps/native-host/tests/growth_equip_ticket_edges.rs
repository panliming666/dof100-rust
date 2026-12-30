include!("growth_equip_ticket_transaction.rs");
use dof100_native_host::store::StoreError;

#[test]
#[ignore = "fd72 original boundary commands and all ten committed publication interruption points"]
fn actual_fd72_equipment_slot_ticket_boundaries_and_publication() {
    let bytes = std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_EDGES_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_EDGES_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Edges"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 1);
    let cases = source["BoundaryCases"].as_array().unwrap();
    assert_eq!(cases.len(), 35);
    let (store, mut sql) = database("RUST_GROWTH_EQUIP_DATABASE", "dnf100_growth_equip_rust_");
    let (mut saves, mut silent, mut io, mut denied, mut fresh) = (0, 0, 0, 0, 0);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("GROWTH_EQUIP_EDGE_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let selected: Option<CharacterRecord> =
            serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
        // Retain the original session authority, including sibling tokens.
        // It deliberately differs from fresh SQL in the stale-raw/hidden cases.
        let mut roster = Vec::new();
        let mut authority = BTreeMap::new();
        for cached in case["CacheBefore"].as_array().unwrap() {
            let row = row(&cached["Row"]);
            authority.insert(
                row.id,
                RequestedRoster {
                    row: row.clone(),
                    fixed_revision: serde_json::from_value(cached["FixedRevision"].clone())
                        .unwrap(),
                },
            );
            roster.push(row);
        }
        check_cache(&roster, &authority, &case["CacheBefore"]);
        let now = case["NowMillis"].as_i64().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let context = growth_equip_ticket::Context {
            current_owner: case["Current"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            now_millis: now,
            last_use_millis: Some(case["LastBefore"].as_i64().unwrap()),
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: false,
        };
        let sql_denied = case["SqlDenied"].as_bool().unwrap();
        if sql_denied {
            sql.query_drop("CREATE TRIGGER growth_ticket_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic ticket host rollback'").unwrap();
            denied += 1;
        }
        let result = growth_equip_ticket::execute(
            &store,
            selected.as_ref(),
            opcode,
            &decode(&case["Body"]),
            &context,
        );
        if sql_denied {
            sql.query_drop("DROP TRIGGER growth_ticket_deny").unwrap();
        }
        let outcome = result.unwrap().unwrap();
        let saved = outcome.prepared.as_ref();
        assert_eq!(saved.is_some(), case["Saved"].as_bool().unwrap());
        assert_eq!(outcome.used, saved.is_some());
        let mut adopted = selected.clone();
        let mut marker = case["MarkerBefore"].as_u64().unwrap();
        if let Some(saved) = saved {
            saves += 1;
            adopted = outcome.selected.clone();
            let row = adopted.as_ref().unwrap();
            *roster.iter_mut().find(|old| old.id == row.id).unwrap() = saved.character.clone();
            authority.insert(
                row.id,
                RequestedRoster::from_physical(&saved.snapshot, &saved.character).unwrap(),
            );
            assert!(case["LastAfter"].as_i64().unwrap() >= now);
        } else {
            assert_eq!(case["LastAfter"], case["LastBefore"]);
        }
        match (&adopted, &case["Selected"]) {
            (None, Value::Null) => {}
            (Some(actual), original) => same_row(actual, &row(original)),
            _ => panic!("source selected null mismatch"),
        }
        check_cache(&roster, &authority, &case["CacheAfter"]);
        check_physical(&mut sql, &case["After"]);
        let empty = BTreeSet::new();
        let environment = QuestEnvironment {
            visible_events: &empty,
            sanctuary_week: -1,
        };
        let fail_at = case["FailAt"].as_u64().map(|n| n as usize);
        let adventure = outcome.prepared.as_ref().map(|saved| {
            NativeAdventureProfile::from_snapshot(&saved.snapshot, now / 1000).unwrap()
        });
        let mut frames = Vec::new();
        let published = growth_equip_ticket::publish(
            outcome,
            |_, _, _| {
                Ok(ActorContext {
                    region: 99,
                    channel: 14,
                    adventure_name: &adventure.as_ref().unwrap().name,
                    adventure_level: adventure.as_ref().unwrap().level,
                    has_room: true,
                    black_diamond: false,
                    skill_contract: false,
                    speech_standing: 0,
                    guild_id: 0,
                    guild_group: 0,
                })
            },
            &environment,
            || Ok(now / 1000),
            |packet| {
                if fail_at == Some(frames.len()) {
                    return Err(StoreError::Unavailable);
                }
                frames.push(packet);
                Ok(())
            },
        );
        if fail_at.is_some() {
            assert!(matches!(published, Err(StoreError::Unavailable)));
            assert_eq!(case["Error"], "IOException");
            io += 1;
        } else if published.unwrap() {
            marker = u64::from(adopted.as_ref().unwrap().id);
            fresh += 1;
        }
        assert_eq!(marker, case["Marker"].as_u64().unwrap());
        silent += usize::from(frames.is_empty() && fail_at.is_none());
        ticket_frames(&frames, &case["Frames"]);
        check_physical(&mut sql, &case["After"]);
    }
    assert_eq!((saves, silent, io, denied, fresh), (12, 3, 10, 2, 2));
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_EDGES_SQL_PASS boundary=35 saves=12 silent=3 io=10 denied=2 fresh507=2 old-authority=true"
    );
}
