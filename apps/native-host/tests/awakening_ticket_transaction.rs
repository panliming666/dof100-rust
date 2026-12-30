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

#[test]
#[ignore = "actual source selected owned first/second awakening ticket then exact title claims; dedicated isolated schema"]
fn source_awakenings_then_title_claims() {
    use dof100_native_host::{period_inventory, quest_accept, quest_complete};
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
        "RUST_AWAKENING_TITLE_DATABASE",
        "dnf100_awakening_title_rust_",
    );
    for (id, item, ticket, expected_stage) in [
        (6761u16, 100331608i64, 10318999i64, 1u64),
        (6762, 100331607, 10319000, 2),
    ] {
        let case = cases
            .iter()
            .find(|c| c["Item"] == ticket && c["Variant"] == 0)
            .unwrap();
        let now_ms = case["NowMillis"].as_i64().unwrap();
        let now = now_ms / 1000;
        let before = row(&case["SelectedBefore"]);
        assert_eq!(before.account_id, "awakening_ticket");
        assert_eq!(before.level, 100);
        let stage =
            |role: &CharacterRecord| role.state().unwrap()["grow_type"].as_u64().unwrap() >> 4;
        let held = |role: &CharacterRecord, item| {
            period_inventory::effective_inventory(&role.state().unwrap(), now)
                .iter()
                .filter(|(_, i, _)| *i == item)
                .map(|(_, _, n)| n)
                .sum::<i64>()
        };
        assert_eq!(stage(&before), expected_stage - 1);
        assert_eq!(held(&before, ticket), 1);
        assert_eq!(held(&before, item), 0);
        let owner = before.account_id.as_str();
        let [a, b] = id.to_le_bytes();
        let body = [0, 0, a, b, 0, 0];

        // Actual source pre-stage state, no manufactured title qualification.
        seed(&mut sql, &case["Before"]);
        check_physical(&mut sql, &case["Before"]);
        let accepted =
            quest_accept::execute(&store, Some(&before), Some(owner), true, "Town", &body, now)
                .unwrap();
        let pending = accepted
            .saved
            .expect("ordinary original C31 title acceptance")
            .character;
        let physical_before = physical(&mut sql);
        assert!(
            quest_complete::execute(
                &store,
                Some(&pending),
                Some(owner),
                true,
                "Town",
                &body,
                now
            )
            .unwrap()
            .saved
            .is_none()
        );
        assert_eq!(physical(&mut sql), physical_before);

        // Reuse the *unchanged* existing #451 original qualified held ticket
        // fixture. The actual Rust ticket service must perform the stage
        // transition and reproduce the existing physical Source after-state.
        seed(&mut sql, &case["Before"]);
        let context = awakening_ticket::Context {
            current_owner: true,
            phase: "Town",
            now_millis: now_ms,
            last_use_millis: Some(case["LastBefore"].as_i64().unwrap()),
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: false,
        };
        let result =
            awakening_ticket::execute(&store, Some(&before), 507, &decode(&case["Body"]), &context)
                .unwrap()
                .unwrap();
        assert!(result.used);
        let earned = result.selected.expect("actual adopted ticket stage");
        same_row(&earned, &row(&case["Selected"]));
        check_physical(&mut sql, &case["After"]);
        assert_eq!(stage(&earned), expected_stage);
        assert_eq!(held(&earned, ticket), 0);
        assert_eq!(held(&earned, item), 0);
        assert!(result.prepared.is_some());
        let accepted =
            quest_accept::execute(&store, Some(&earned), Some(owner), true, "Town", &body, now)
                .unwrap();
        let pending = accepted
            .saved
            .expect("actual C31 owned acceptance")
            .character;
        let before_claim = physical(&mut sql);
        let claim = |role: &CharacterRecord, account: Option<&str>, current| {
            quest_complete::execute(&store, Some(role), account, current, "Town", &body, now)
                .unwrap()
        };
        // Incorrect owner/current role and stale selected pre-stage state
        // cannot grant this fixed title after another row has earned it.
        assert!(claim(&pending, Some("not_the_owner"), true).saved.is_none());
        assert!(claim(&pending, Some(owner), false).saved.is_none());
        assert!(claim(&before, Some(owner), true).saved.is_none());
        assert_eq!(physical(&mut sql), before_claim);
        sql.query_drop("CREATE TRIGGER awake_title_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated title rollback'").unwrap();
        assert!(claim(&pending, Some(owner), true).saved.is_none());
        assert_eq!(physical(&mut sql), before_claim);
        sql.query_drop("DROP TRIGGER awake_title_fault").unwrap();
        let result = claim(&pending, Some(owner), true);
        assert_eq!(result.exp, 0);
        let saved = result.saved.expect("actual earned title C34 save");
        assert_eq!(held(&saved.character, item), 1);
        assert_eq!(stage(&saved.character), expected_stage);
        for key in ["exp", "gold", "grow_type", "skills", "sp_spent"] {
            assert_eq!(
                saved.character.state().unwrap()[key],
                pending.state().unwrap()[key]
            );
        }
        let actual = store.account_snapshot(owner).unwrap();
        let fresh = actual
            .characters
            .iter()
            .find(|r| r.id == saved.character.id)
            .unwrap();
        assert_eq!(held(fresh, item), 1);
        assert_eq!(
            fresh.state().unwrap()["completed_quests"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q.as_u64() == Some(u64::from(id)))
                .count(),
            1
        );
        let after_claim = physical(&mut sql);
        assert!(claim(fresh, Some(owner), true).saved.is_none());
        assert_eq!(physical(&mut sql), after_claim);
        assert_eq!(after_claim["Accounts"], before_claim["Accounts"]);
        assert_eq!(after_claim["Documents"], before_claim["Documents"]);
    }
}
