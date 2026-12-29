include!("growth_equip_ticket_transaction.rs");

#[test]
#[ignore = "original managed enable after entry: C44 commits a fact, C507 publishes the shared view afterward"]
fn actual_fd72_slot_ticket_managed_pass_post_dispatch() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_PASS_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_PASS_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["PassFlow"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 2);
    let (store, mut sql) = database("RUST_GROWTH_EQUIP_DATABASE", "dnf100_growth_equip_rust_");
    let mut total = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        eprintln!("GROWTH_EQUIP_PASS_HOST_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let before = row(&case["SelectedBefore"]);
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["NowMillis"].as_i64().unwrap();
        let context = growth_equip_ticket::Context {
            current_owner: true,
            phase: "Town",
            now_millis: now,
            last_use_millis: Some(case["LastBefore"].as_i64().unwrap()),
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: true,
        };
        let outcome = growth_equip_ticket::execute(
            &store,
            Some(&before),
            opcode,
            &decode(&case["Body"]),
            &context,
        )
        .unwrap()
        .unwrap();
        let saved = outcome.prepared.as_ref().unwrap();
        let after = outcome.selected.as_ref().unwrap().clone();
        let snapshot = saved.snapshot.clone();
        same_row(&after, &row(&case["Selected"]));
        check_physical(&mut sql, &case["After"]);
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
        let events = BTreeSet::from([2520]);
        let environment = QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        let mut frames = Vec::new();
        assert!(
            growth_equip_ticket::publish(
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
            growth_equip_ticket::post::switch_changes(&before, &after, now / 1000, false).unwrap(),
        );
        let mut marker = None;
        if opcode == 507 {
            let post = growth_equip_ticket::post::prepare_pass_view(
                &store,
                &after,
                context.fixed_revision,
                None,
                "Town",
                true,
                now / 1000,
            )
            .unwrap();
            assert!(post.prepared.is_none());
            let view = post.view.unwrap();
            for part in 0..3 {
                frames.push(view.packet(part).unwrap());
            }
            marker = Some(view.marker.clone());
            frames.extend(view.hint_packets(false).unwrap());
        }
        ticket_frames(&frames, &case["Frames"]);
        total += frames.len();
        check_physical(&mut sql, &case["After"]);
        match marker.as_ref() {
            None => assert!(case["PassViewAfter"].is_null()),
            Some(marker) => {
                assert_eq!(
                    marker.character,
                    u16::try_from(case["PassViewAfter"]["Character"].as_i64().unwrap()).unwrap()
                );
                assert_eq!(marker.day, case["PassViewAfter"]["Day"].as_i64().unwrap());
                assert_eq!(
                    marker.revision,
                    case["PassViewAfter"]["Revision"].as_i64().unwrap()
                );
            }
        }
        let repeated = growth_equip_ticket::execute(
            &store,
            Some(&after),
            opcode,
            &decode(&case["Body"]),
            &growth_equip_ticket::Context {
                last_use_millis: Some(now),
                ..context
            },
        )
        .unwrap()
        .unwrap();
        assert!(repeated.prepared.is_none());
        let mut repeat = Vec::new();
        assert!(
            !growth_equip_ticket::publish(
                repeated,
                |_, _, _| Ok(actor()),
                &environment,
                || Ok(now / 1000),
                |packet| {
                    repeat.push(packet);
                    Ok(())
                }
            )
            .unwrap()
        );
        if opcode == 507 {
            let post = growth_equip_ticket::post::prepare_pass_view(
                &store,
                &after,
                context.fixed_revision,
                marker.as_ref(),
                "Town",
                true,
                now / 1000,
            )
            .unwrap();
            assert!(post.prepared.is_none());
            assert!(post.view.is_none());
        }
        ticket_frames(&repeat, &case["RepeatFrames"]);
        check_physical(&mut sql, &case["AfterRepeat"]);
    }
    assert!(total > 23);
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_PASS_HOST_SQL_PASS cases=2 saves=2 repeats=2 post-dispatch=true"
    );
}
