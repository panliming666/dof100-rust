use dof100_domain::native_awakening_source_metadata::raw_awakening_profile;
use dof100_native_host::{awakening_ticket, premium_reconcile::ReconcileCatalog};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[test]
#[ignore = "actual fd72 embedded profile/branch/floor inputs, no role qualification or host claim"]
fn actual_fd72_awakening_ticket_catalog_and_skill_inputs() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_AWAKENING_TICKET_METADATA_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 16_777_216);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_AWAKENING_TICKET_METADATA_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    let exported: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/awakening-ticket-catalog.json"
    ))
    .unwrap();
    assert_eq!(
        exported["Rules"], source["Rules"],
        "full original product catalog, including shop fields unused by consumption"
    );
    let rules: Vec<awakening_ticket::Rule> =
        serde_json::from_value(source["Rules"].clone()).unwrap();
    assert_eq!(awakening_ticket::rules().unwrap(), rules);
    let catalog = ReconcileCatalog::pinned().unwrap();
    let old = ReconcileCatalog::metadata().unwrap();
    for key in ["SkillBlob", "InitialBlob", "ProfileBlob", "CapBlob"] {
        assert_eq!(
            source["Blobs"][key], old[key],
            "actual fd72 blobs agree with the existing historical metadata, whose pin is retained"
        );
    }
    for profile in source["Profiles"].as_array().unwrap() {
        let job = profile["Job"].as_u64().unwrap() as u8;
        let branch = profile["Branch"].as_u64().unwrap() as u8;
        let stage = profile["Stage"].as_u64().unwrap() as u8;
        let raw = raw_awakening_profile(job, branch, stage).unwrap();
        assert_eq!(
            json!({"Job":raw.job,"Branch":raw.branch,"Stage":raw.stage,"Skills":raw.skills,"Selectable":raw.selectable,"Quests":raw.quests,"MinLevel":raw.raw_min_level,"Routes":raw.routes}),
            *profile
        );
    }
    for branch in source["Branches"].as_array().unwrap() {
        assert_eq!(
            catalog.has_branch(
                branch["Job"].as_u64().unwrap() as u8,
                branch["Branch"].as_u64().unwrap() as u8
            ),
            branch["Exists"].as_bool().unwrap()
        );
    }
    for input in source["Initial"].as_array().unwrap() {
        let rows = catalog
            .initial(
                input["Job"].as_u64().unwrap() as u8,
                input["Grow"].as_u64().unwrap() as u8,
                input["Level"].as_i64().unwrap() as i32,
            )
            .unwrap();
        let rows = rows
            .iter()
            .map(|row| [row.id, row.rank, row.slot])
            .collect::<Vec<_>>();
        assert_eq!(json!(rows), input["Rows"]);
    }
    assert_eq!(source["Profiles"].as_array().unwrap().len(), 195);
    assert_eq!(source["Initial"].as_array().unwrap().len(), 693);
    assert_eq!(source["Branches"].as_array().unwrap().len(), 96);
    println!(
        "\nNATIVE_FD72_AWAKENING_TICKET_METADATA_PASS rules=9 profiles=195 initial=693 branches=96 host=false no-mysql=true"
    );
}

#[test]
#[ignore = "original nine awakening tickets, real first-awakening prerequisites and exact committed raw state"]
fn actual_fd72_awakening_ticket_plan_and_skill_grants() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_AWAKENING_TICKET_STORE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_AWAKENING_TICKET_STORE_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    assert_eq!(source["PrerequisiteSaves"], 10);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("AWAKENING_TICKET_PLAN_CASE index={index}");
        let before: dof100_native_host::store::CharacterRecord =
            serde_json::from_value(case["Before"].clone()).unwrap();
        let expected: dof100_native_host::store::CharacterRecord =
            serde_json::from_value(case["After"].clone()).unwrap();
        let plan = awakening_ticket::plan(
            &before,
            case["Slot"].as_i64().unwrap() as i32,
            case["Item"].as_i64().unwrap(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(json!(plan.route), case["Route"]);
        assert_eq!(json!(plan.remaining), case["Remaining"]);
        assert_eq!(plan.character.state().unwrap(), expected.state().unwrap());
        assert_eq!(
            plan.character, expected,
            "all original character fields and exact raw StateJson"
        );
    }
    println!(
        "\nNATIVE_FD72_AWAKENING_TICKET_PLAN_PASS rules=9 cases=18 first-prerequisites=10 raw-state=true host=false no-mysql=true"
    );
}
