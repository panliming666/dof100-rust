use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    elite_loading::{EliteLoadContext, plan_elite_load},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;

#[test]
#[ignore = "actual pinned C# C1810 handler and complete nonempty N1382; GitHub Actions only"]
fn actual_csharp_elite_actor_loading_equipment_skills_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 67_108_864);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["EliteLoading"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 48);
    let mut accepted = 0;
    let mut refused = 0;
    let mut nonempty = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let owner: Option<CharacterRecord> = serde_json::from_value(case["Owner"].clone()).unwrap();
        let context = &case["Context"];
        let context = EliteLoadContext {
            account: context["Account"].as_str().unwrap(),
            current_player: context["CurrentPlayer"].as_bool().unwrap(),
            login_channel_type: context["LoginChannelType"].as_i64().unwrap() as i32,
            dark_ship: context["DarkShip"].as_bool().unwrap(),
            elite_owner: context["EliteOwner"].as_i64().unwrap() as i32,
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let plan = plan_elite_load(
            &snapshot,
            owner.as_ref(),
            &body,
            &context,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            plan.elite_owner,
            case["EliteOwner"].as_i64().unwrap() as i32,
            "source owner assignment {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&plan.loaded).unwrap(),
            case["Loaded"],
            "source loaded APC slots {}",
            case["Name"]
        );
        assert_eq!(
            snapshot.globals, case["AfterGlobals"],
            "source load has no account write {}",
            case["Name"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            plan.packets.len(),
            frames.len(),
            "source packet batch {}",
            case["Name"]
        );
        for (index, (actual, expected)) in plan.packets.iter().zip(frames).enumerate() {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert!(expected.len() >= 16);
            assert_eq!(
                actual.class, expected[0],
                "source class {} #{index}",
                case["Name"]
            );
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap()),
                "source opcode {} #{index}",
                case["Name"]
            );
            assert_eq!(
                actual.body,
                expected[16..],
                "complete source N1810/N1382/N1887 {} #{index}",
                case["Name"]
            );
        }
        if plan.packets.len() == 3 {
            accepted += 1;
        } else {
            refused += 1;
        }
        nonempty += usize::from(plan.loaded.is_some());
    }
    assert!(accepted >= 25 && refused >= 10 && nonempty >= 25);
    println!(
        "NATIVE_ELITE_LOADING_CSHARP_PASS cases={} accepted={} refused={} nonempty={} N1382=exact gear+avatar+craft+skill=actual",
        cases.len(),
        accepted,
        refused,
        nonempty
    );
}
