include!("protection_authority.rs");
use dof100_native_host::growth_equip_ticket;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "original ActivityControl management and type13/character single transaction"]
fn actual_fd72_slot_ticket_pass_fact_atomic_store() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_PASS_STORE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_PASS_STORE_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["PassEnabled"], true);
    assert_eq!(source["Store"], true);
    assert_eq!(source["Host"], false);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 34);
    let (store, mut sql) = database("RUST_GROWTH_EQUIP_DATABASE", "dnf100_growth_equip_rust_");
    let mut pass_writes = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        eprintln!("GROWTH_EQUIP_PASS_SQL_CASE index={index}");
        seed(&mut sql, &case["BeforePhysical"]);
        let before = row(&case["Before"]);
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let mut body = vec![0; 15];
        body[..2].copy_from_slice(&65u16.to_le_bytes());
        body[3..7].copy_from_slice(&7u32.to_le_bytes());
        body[7..11].copy_from_slice(&(case["Item"].as_i64().unwrap() as u32).to_le_bytes());
        let context = growth_equip_ticket::Context {
            current_owner: true,
            phase: "Town",
            now_millis: case["Now"].as_i64().unwrap() * 1000,
            last_use_millis: None,
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: true,
        };
        let outcome = growth_equip_ticket::execute(&store, Some(&before), 44, &body, &context)
            .unwrap()
            .unwrap();
        let saved = outcome.prepared.unwrap();
        pass_writes +=
            usize::from(snapshot.globals["BattlePass"] != saved.snapshot.globals["BattlePass"]);
        assert!(outcome.used);
        same_row(outcome.selected.as_ref().unwrap(), &row(&case["After"]));
        check_physical(&mut sql, &case["AfterPhysical"]);
    }
    assert!(pass_writes > 0);
    assert_eq!(source["Failures"].as_array().unwrap().len(), 1);
    for case in source["Failures"].as_array().unwrap() {
        seed(&mut sql, &case["BeforePhysical"]);
        let before = row(&case["Before"]);
        let mut body = vec![0; 15];
        body[..2].copy_from_slice(&65u16.to_le_bytes());
        body[7..11].copy_from_slice(&10158900u32.to_le_bytes());
        let context = growth_equip_ticket::Context {
            current_owner: true,
            phase: "Town",
            now_millis: case["Now"].as_i64().unwrap() * 1000,
            last_use_millis: None,
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: true,
        };
        sql.query_drop("CREATE TRIGGER growth_ticket_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic completion-ticket rollback'").unwrap();
        let result = growth_equip_ticket::execute(&store, Some(&before), 44, &body, &context);
        sql.query_drop("DROP TRIGGER growth_ticket_deny").unwrap();
        let outcome = result.unwrap().unwrap();
        assert!(outcome.prepared.is_none());
        assert!(!outcome.used);
        assert!(outcome.selected.is_none());
        check_physical(&mut sql, &case["AfterPhysical"]);
        assert_eq!(case["CachedPassBefore"], case["CachedPassAfter"]);
    }
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_PASS_SQL_PASS rules=17 cases=34 saves=34 rollback=1 atomic=true host=false"
    );
}
