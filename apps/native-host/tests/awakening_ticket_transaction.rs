include!("growth_equip_ticket_transaction.rs");
use dof100_native_host::awakening_ticket;

#[test]
#[ignore = "original nine qualified awakening products, lazy complete projection and role-change adventure suffix"]
fn actual_fd72_awakening_ticket_atomic_store_and_publication() {
    let bytes = std::fs::read(std::env::var("CSHARP_AWAKENING_TICKET_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_AWAKENING_TICKET_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    assert_eq!(source["LegacyEntry"], false);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let (store, mut sql) = database(
        "RUST_AWAKENING_TICKET_DATABASE",
        "dnf100_awakening_ticket_rust_",
    );
    let (mut total, mut negative, mut repeated) = (0, 0, 0);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("AWAKENING_TICKET_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let before = row(&case["SelectedBefore"]);
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let (mut roster, mut authority) = authority_cache(&snapshot);
        check_cache(&roster, &authority, &case["CacheBefore"]);
        let now = case["NowMillis"].as_i64().unwrap();
        let context = awakening_ticket::Context {
            current_owner: true,
            phase: "Town",
            now_millis: now,
            last_use_millis: Some(case["LastBefore"].as_i64().unwrap()),
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: false,
        };
        let adventure = NativeAdventureProfile::from_snapshot(&snapshot, now / 1000).unwrap();
        let actor = || ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &adventure.name,
            adventure_level: adventure.level,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let empty = BTreeSet::new();
        let environment = QuestEnvironment {
            visible_events: &empty,
            sanctuary_week: -1,
        };
        for denied in case["Negatives"].as_array().unwrap() {
            let outcome = awakening_ticket::execute(
                &store,
                Some(&before),
                denied["Opcode"].as_u64().unwrap() as u16,
                &decode(&denied["Body"]),
                &context,
            )
            .unwrap()
            .unwrap();
            assert!(!outcome.used && outcome.prepared.is_none() && outcome.selected.is_none());
            let mut frames = Vec::new();
            assert!(
                !awakening_ticket::publish(
                    outcome,
                    |_, _, _| Ok(actor()),
                    &environment,
                    || Ok(now / 1000),
                    |packet| {
                        frames.push(packet);
                        Ok(())
                    }
                )
                .unwrap()
            );
            ticket_frames(&frames, &denied["Frames"]);
            check_physical(&mut sql, &case["Before"]);
            check_cache(&roster, &authority, &case["CacheBefore"]);
            negative += 1;
        }
        let outcome =
            awakening_ticket::execute(&store, Some(&before), 507, &decode(&case["Body"]), &context)
                .unwrap()
                .unwrap();
        assert!(outcome.used);
        let saved = outcome.prepared.as_ref().unwrap();
        let after = saved.snapshot.clone();
        let adopted = outcome.selected.as_ref().unwrap().clone();
        same_row(&adopted, &row(&case["Selected"]));
        check_physical(&mut sql, &case["After"]);
        *roster.iter_mut().find(|row| row.id == adopted.id).unwrap() = saved.character.clone();
        authority.insert(
            adopted.id,
            RequestedRoster::from_physical(&after, &saved.character).unwrap(),
        );
        check_cache(&roster, &authority, &case["CacheAfter"]);
        let mut frames = Vec::new();
        assert!(
            awakening_ticket::publish(
                outcome,
                |_, _, _| Ok(actor()),
                &environment,
                || Ok(now / 1000),
                |packet| {
                    frames.push(packet);
                    Ok(())
                }
            )
            .unwrap()
        );
        frames.extend(
            awakening_ticket::adventure_change(&after, &before, &adopted, now / 1000).unwrap(),
        );
        ticket_frames(&frames, &case["Frames"]);
        total += frames.len();
        check_physical(&mut sql, &case["After"]);
        let repeat_context = awakening_ticket::Context {
            last_use_millis: Some(now),
            ..context
        };
        let outcome = awakening_ticket::execute(
            &store,
            Some(&adopted),
            507,
            &decode(&case["Body"]),
            &repeat_context,
        )
        .unwrap()
        .unwrap();
        assert!(!outcome.used && outcome.prepared.is_none() && outcome.selected.is_none());
        let mut frames = Vec::new();
        assert!(
            !awakening_ticket::publish(
                outcome,
                |_, _, _| Ok(actor()),
                &environment,
                || Ok(now / 1000),
                |packet| {
                    frames.push(packet);
                    Ok(())
                }
            )
            .unwrap()
        );
        ticket_frames(&frames, &case["RepeatFrames"]);
        check_physical(&mut sql, &case["AfterRepeat"]);
        repeated += 1;
    }
    assert_eq!((total, negative, repeated), (254, 54, 18));
    println!(
        "\nNATIVE_FD72_AWAKENING_TICKET_SQL_PASS rules=9 saves=18 frames=254 negatives=54 repeats=18 raw-state=true current-cache-only=true"
    );
}
