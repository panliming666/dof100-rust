//! Read-only normal learned starter display against the fixed C# serializer.
use dof100_native_host::{
    skills::{NativeTpCatalog, skill19_body},
    store::CharacterRecord,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn fixture() -> CharacterRecord {
    CharacterRecord {
        id: 1,
        account_id: "display-fixture".into(),
        slot: 0,
        name: "Local".into(),
        level: 1,
        job: 0,
        state_json: json!({
            "level": 1, "grow_type": 0, "skills": [], "sp_spent": 0, "completed_quests": []
        })
        .to_string(),
        favorite_slot: 0,
        other: Default::default(),
    }
}

fn with_commands(row: &CharacterRecord, commands: Value) -> CharacterRecord {
    let mut state = row.state().unwrap();
    state["skill_commands"] = commands;
    let mut projected = row.clone();
    projected.state_json = state.to_string();
    projected
}

#[test]
#[ignore = "requires actual fixed C# detached source digest; no DB or transport"]
fn actual_source_signed_skill_command_projection() {
    let expected = std::env::var("CSHARP_SKILL_COMMAND_DISPLAY_SHA256")
        .expect("real fixed-source digest required");
    assert!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()));
    let row = fixture();
    let catalog = NativeTpCatalog::pinned().unwrap();
    let render = |r: &CharacterRecord| {
        let before = r.clone();
        let result = skill19_body(r, catalog, false).unwrap();
        assert!(r == &before);
        result
    };
    let baseline = render(&row);
    let positive = render(&with_commands(&row, json!({"5": "BA=="})));
    assert_ne!(positive, baseline);
    let cases = [
        baseline.clone(),
        render(&with_commands(&row, Value::Null)),
        positive.clone(),
        render(&with_commands(
            &row,
            json!({"-7":"BA==","0":"BA==","5":"BA==","2147483647":"BA=="}),
        )),
        render(&with_commands(&row, json!({"-7":"BA==","0":"BA=="}))),
        render(&with_commands(&row, json!({"2147483647":"BA=="}))),
    ];
    assert_eq!(cases[1], baseline);
    assert_eq!(cases[3], positive);
    assert_eq!(cases[4], baseline);
    assert_eq!(cases[5], baseline);
    for malformed in [
        json!({"2147483648":"BA=="}),
        json!({"-2147483649":"BA=="}),
        json!({"-7":"!","5":"BA=="}),
        json!({"5":"!"}),
    ] {
        let candidate = with_commands(&row, malformed);
        let before = candidate.clone();
        assert!(skill19_body(&candidate, catalog, false).is_err());
        assert!(candidate == before);
    }
    let mut digest = Sha256::new();
    for case in cases {
        digest.update(case);
    }
    assert_eq!(format!("{:x}", digest.finalize()), expected);
    println!("NATIVE_SKILL_COMMAND_DISPLAY_PASS cases=6 invalid=4 no_state=true");
}
