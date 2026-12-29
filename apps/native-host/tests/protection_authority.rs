include!("bag_protection.rs");
use dof100_native_host::selection_session::RequestedRoster;
fn authority_source() -> Value {
    let raw = std::fs::read(std::env::var("CSHARP_PROTECTION_AUTHORITY_JSON").unwrap()).unwrap();
    assert!(raw.len() < 67_108_864);
    let v: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        v["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(v["Cases"].as_array().unwrap().len(), 10);
    v
}
fn authority_cache(
    snapshot: &dof100_native_host::store::NativeAccountSnapshot,
) -> (Vec<CharacterRecord>, BTreeMap<u16, RequestedRoster>) {
    (
        snapshot.characters.clone(),
        snapshot
            .characters
            .iter()
            .map(|row| {
                (
                    row.id,
                    RequestedRoster::from_physical(snapshot, row).unwrap(),
                )
            })
            .collect(),
    )
}
fn check_cache(
    roster: &[CharacterRecord],
    authority: &BTreeMap<u16, RequestedRoster>,
    expected: &Value,
) {
    let expected = expected.as_array().unwrap();
    assert_eq!(roster.len(), expected.len());
    assert_eq!(authority.len(), expected.len());
    for entry in expected {
        let row = row(&entry["Row"]);
        let old = &authority[&row.id];
        same_row(&old.row, &row);
        assert_eq!(
            serde_json::to_value(old.fixed_revision).unwrap(),
            entry["FixedRevision"]
        );
        let physical = roster.iter().find(|r| r.id == row.id).unwrap();
        assert_eq!(
            (
                physical.id,
                &physical.account_id,
                physical.slot,
                &physical.name,
                physical.level
            ),
            (row.id, &row.account_id, row.slot, &row.name, row.level)
        );
    }
}
fn external_authority(store: &NativeMysqlStore, owner: &str, step: &Value) {
    let snapshot = store.account_snapshot(owner).unwrap();
    let mut row = snapshot
        .characters
        .iter()
        .find(|r| u64::from(r.id) == step["Character"].as_u64().unwrap())
        .unwrap()
        .clone();
    let mut globals = snapshot.globals.clone();
    match step["Kind"].as_str().unwrap() {
        "gold" => {
            let mut state = row.state().unwrap();
            state["gold"] = serde_json::json!(
                state["gold"].as_i64().unwrap() + step["Delta"].as_i64().unwrap()
            );
            row.state_json = state.to_string();
        }
        "fixed" => {
            let pool = &mut globals["AccountFixedMaterials"][owner];
            pool["Counts"][0] = serde_json::json!(
                pool["Counts"][0].as_i64().unwrap() + step["Delta"].as_i64().unwrap()
            );
            pool["Revision"] = serde_json::json!(pool["Revision"].as_i64().unwrap() + 1);
        }
        _ => panic!("unknown original external operation"),
    };
    store
        .save_native_world_stage(&snapshot, &row, &globals, true)
        .unwrap();
}
#[test]
#[ignore = "fd72 original positive pool and retained session authority; isolated MySQL"]
fn actual_fd72_protection_authority_sql() {
    run_authority_sql(
        authority_source(),
        "dnf100_protection_authority_rust_",
        (4, 2, 4),
    );
    println!(
        "\nNATIVE_PROTECTION_AUTHORITY_SQL_PASS cases=10 saves=4 denied=2 offline-noop=4 old-peer-cache=true"
    );
}

fn run_authority_sql(data: Value, prefix: &str, expected: (usize, usize, usize)) {
    let cases = data["Cases"].as_array().unwrap();
    let (store, mut sql) = database("RUST_PROTECTION_AUTHORITY_DATABASE", prefix);
    seed(&mut sql, &cases[0]["BeforeExternal"]);
    let selected0 = row(&cases[0]["SelectedBefore"]);
    let owner = selected0.account_id.clone();
    let mut cached = Some(store.account_snapshot(&owner).unwrap());
    let mut selected = Some(selected0);
    let (mut roster, mut authority) = authority_cache(cached.as_ref().unwrap());
    let mut accepted = Vec::new();
    let (mut saves, mut denied, mut offline) = (0, 0, 0);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("PROTECTION_AUTHORITY_SQL_CASE index={index}");
        check_physical(&mut sql, &case["BeforeExternal"]);
        if case["Reselect"] == true {
            let snapshot = store.account_snapshot(&owner).unwrap();
            let current = snapshot.characters.iter().find(|r| r.slot == 0).unwrap();
            selected = Some(
                dof100_native_host::selection_switch::source_selected_runtime(&snapshot, current)
                    .unwrap(),
            );
            (roster, authority) = authority_cache(&snapshot);
            cached = Some(snapshot);
        }
        for step in case["ExternalSteps"].as_array().unwrap() {
            external_authority(&store, &owner, step);
            check_physical(&mut sql, &step["After"]);
        }
        check_physical(&mut sql, &case["Before"]);
        same_row(selected.as_ref().unwrap(), &row(&case["SelectedBefore"]));
        check_cache(&roster, &authority, &case["CacheBefore"]);
        let old_snapshot = cached.as_ref().unwrap().clone();
        let old_authority = authority
            .iter()
            .map(|(id, old)| (*id, old.row.clone(), old.fixed_revision))
            .collect::<Vec<_>>();
        let body = decode(&case["Body"]);
        if case["Offline"] == true {
            sql.query_drop("RENAME TABLE cn100_world TO cn100_authority_offline_world")
                .unwrap();
        }
        let result = bag_protection::execute(
            &store,
            Scope {
                selected: selected.as_ref(),
                account: Some(&owner),
                current_player: true,
                phase: "Town",
                opcode: case["Opcode"].as_u64().unwrap() as u16,
                body: &body,
                now: (case["NowMillis"].as_i64().unwrap() / 1000),
                cached: cached.as_ref(),
            },
        )
        .unwrap();
        if case["Offline"] == true {
            sql.query_drop("RENAME TABLE cn100_authority_offline_world TO cn100_world")
                .unwrap();
            offline += 1;
        }
        assert_eq!(result.unsupported_item, None);
        assert_eq!(result.saved.is_some(), case["Saved"] == true);
        saves += usize::from(result.saved.is_some());
        denied += usize::from(case["Success"] == false);
        let mut frames = Vec::new();
        result
            .publish(
                Publication {
                    selected: &mut selected,
                    cached: &mut cached,
                    roster: &mut roster,
                    authority: &mut authority,
                    accepted: &mut accepted,
                },
                |packet| {
                    frames.push(packet);
                    Ok(())
                },
            )
            .unwrap();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len());
        for (actual, original) in frames.iter().zip(expected) {
            let original = decode(original);
            assert_eq!(actual.class, original[0]);
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes([original[1], original[2]])
            );
            assert_eq!(actual.body, &original[16..]);
        }
        same_row(selected.as_ref().unwrap(), &row(&case["Selected"]));
        check_cache(&roster, &authority, &case["CacheAfter"]);
        check_physical(&mut sql, &case["After"]);
        if case["Saved"] == false {
            assert_eq!(cached.as_ref().unwrap().revision, old_snapshot.revision);
            assert_eq!(cached.as_ref().unwrap().globals, old_snapshot.globals);
            let current = authority
                .iter()
                .map(|(id, old)| (*id, old.row.clone(), old.fixed_revision))
                .collect::<Vec<_>>();
            assert_eq!(
                old_authority, current,
                "no-op or denied edit must not refresh hidden authority"
            );
        }
    }
    assert_eq!((saves, denied, offline), expected);
}
