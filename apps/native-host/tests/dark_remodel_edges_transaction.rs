include!("dark_remodel_transaction.rs");

#[test]
#[ignore = "actual original positive pool, retained raw/hidden authority, SQL rejection and three IO prefixes"]
fn actual_fd72_dark_remodel_authority_and_failure_boundaries() {
    let bytes = std::fs::read(std::env::var("CSHARP_DARK_REMODEL_EDGES_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_DARK_REMODEL_EDGES_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Edges"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 2);
    assert_eq!(source["BoundaryCases"].as_array().unwrap().len(), 16);
    let (store, mut sql) = database("RUST_DARK_REMODEL_DATABASE", "dnf100_dark_remodel_rust_");
    let (mut saves, mut rejected, mut failed_sends) = (0, 0, 0);
    for (index, case) in source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(source["BoundaryCases"].as_array().unwrap())
        .enumerate()
    {
        eprintln!("DARK_REMODEL_EDGE_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let before = (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let cache = case["CacheBefore"].as_array().unwrap();
        let mut roster = cache
            .iter()
            .map(|entry| row(&entry["Row"]))
            .collect::<Vec<_>>();
        let mut authority = cache
            .iter()
            .map(|entry| {
                let row = row(&entry["Row"]);
                (
                    row.id,
                    RequestedRoster {
                        row,
                        fixed_revision: serde_json::from_value(entry["FixedRevision"].clone())
                            .unwrap(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let old_authority = authority
            .iter()
            .map(|(id, view)| (*id, view.row.clone(), view.fixed_revision))
            .collect::<Vec<_>>();
        let now = case["NowMillis"].as_i64().unwrap() / 1000;
        let phase = case["Phase"].as_str().unwrap_or("Town");
        let context = dark_remodel::Context {
            opcode: 160,
            current_owner: before.is_some(),
            phase,
            now,
            tick: 0,
            ready_at: None,
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
        };
        if case["SqlDenied"] == true {
            sql.query_drop("CREATE TRIGGER dark_remodel_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic dark persistence boundary'").unwrap();
        }
        if case["Offline"] == true {
            sql.query_drop("RENAME TABLE cn100_world TO cn100_dark_offline_world")
                .unwrap();
        }
        let result =
            dark_remodel::execute(&store, before.as_ref(), &decode(&case["Body"]), &context);
        if case["Offline"] == true {
            sql.query_drop("RENAME TABLE cn100_dark_offline_world TO cn100_world")
                .unwrap();
        }
        if case["SqlDenied"] == true {
            sql.query_drop("DROP TRIGGER dark_remodel_deny").unwrap();
        }
        let outcome = result.unwrap().unwrap();
        let should_save = case["Saved"].as_bool().unwrap_or(true);
        assert_eq!(
            outcome.prepared.is_some(),
            should_save,
            "original commit boundary index={index}"
        );
        let mut selected = before.clone();
        if let Some(saved) = outcome.prepared.as_ref() {
            saves += 1;
            selected = Some(
                dof100_native_host::selection_switch::source_selected_runtime(
                    &saved.snapshot,
                    &saved.character,
                )
                .unwrap(),
            );
            let current = roster
                .iter_mut()
                .find(|row| row.id == saved.character.id)
                .unwrap();
            *current = saved.character.clone();
            authority.insert(
                saved.character.id,
                RequestedRoster::from_physical(&saved.snapshot, &saved.character).unwrap(),
            );
        } else {
            rejected += 1;
            assert_eq!(
                old_authority,
                authority
                    .iter()
                    .map(|(id, view)| (*id, view.row.clone(), view.fixed_revision))
                    .collect::<Vec<_>>(),
                "reject keeps old sibling authority"
            );
        }
        check_physical(&mut sql, &case["After"]);
        check_cache(&roster, &authority, &case["CacheAfter"]);
        match (selected.as_ref(), case["Selected"].is_null()) {
            (Some(selected), false) => same_row(selected, &row(&case["Selected"])),
            (None, true) => {}
            _ => panic!("source selected lifetime"),
        }
        let fail_at = case["FailAt"].as_u64().map(|index| index as usize);
        let mut frames = Vec::new();
        let published = dark_remodel::publish::<StoreError>(
            outcome,
            || Ok(now),
            |packet| {
                if fail_at == Some(frames.len()) {
                    return Err(StoreError::Unavailable);
                }
                frames.push(packet);
                Ok(())
            },
        );
        if fail_at.is_some() {
            assert!(published.is_err());
            failed_sends += 1;
        } else {
            published.unwrap();
        }
        check_remodel_frames(&frames, &case["Frames"]);
        check_physical(&mut sql, &case["After"]);
    }
    assert_eq!((saves, rejected, failed_sends), (5, 13, 3));
    println!(
        "\nNATIVE_FD72_DARK_REMODEL_EDGES_SQL_PASS positive=2 rejected=13 io=3 saves=5 raw-hidden-fences=true"
    );
}
