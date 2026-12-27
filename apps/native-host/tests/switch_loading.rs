use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::{RoomLoadingContext, RoomRuntime, plan_loading_with_switch, preserved_life},
    store::CharacterRecord,
};
use serde_json::Value;

#[test]
#[ignore = "actual pinned C# C4 and full C37 switch projections; GitHub Actions only"]
fn actual_csharp_switch_loading_live_projection_and_contract_independence() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["SwitchLoading"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 24);
    let replays = data["ReplayCases"].as_array().unwrap();
    assert_eq!(replays.len(), 16);
    let mut accepted = 0;
    let mut refused = 0;
    let mut nonempty = 0;
    let mut contracts = [0; 4];
    for case in cases.iter().chain(replays) {
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let final_row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let contract22 = case["GrowthContract"].as_bool().unwrap();
        let contract27 = case["SkillContract"].as_bool().unwrap();
        contracts[usize::from(contract22) + 2 * usize::from(contract27)] += 1;
        let context = RoomLoadingContext {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            has_room: case["HasRoom"].as_bool().unwrap(),
            room_type: Some(case["RoomType"].as_u64().unwrap() as u8),
            skill_contract: contract27,
            privilege_enabled: case["PrivilegeEnabled"].as_bool().unwrap(),
            privilege_until: case["PrivilegeUntil"].as_i64().unwrap(),
        };
        let plan = plan_loading_with_switch(
            case["Selected"].as_bool().unwrap().then_some(&row),
            &runtime,
            &context,
            contract22,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&plan.runtime).unwrap(),
            case["Runtime"],
            "source full runtime {}",
            case["Name"]
        );
        assert_eq!(
            row.state_json, final_row.state_json,
            "C37 preserves exact physical row {}",
            case["Name"]
        );
        assert_eq!(
            case["InputWorld"], case["AfterWorld"],
            "source generic switch loading has no hidden account write"
        );
        let mut packets = plan.packets;
        if plan.accepted {
            accepted += 1;
            let switch = packets.iter().find(|packet| packet.opcode == 1361).unwrap();
            nonempty += usize::from(switch.body[2] > 0);
            if let Some(life) = preserved_life(&row, &plan.runtime) {
                packets.push(life);
            }
        } else {
            refused += 1;
        }
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            packets.len(),
            frames.len(),
            "source complete C37 batch {}",
            case["Name"]
        );
        for (index, (actual, expected)) in packets.iter().zip(frames).enumerate() {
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
                "source N1361 and full generic batch {} #{index}",
                case["Name"]
            );
        }
    }
    assert_eq!(accepted, 32);
    assert_eq!(refused, 8);
    assert!(nonempty >= 12);
    assert_eq!(contracts, [10; 4]);
    println!(
        "NATIVE_SWITCH_LOADING_CSHARP_PASS cases={} accepted={} refused={} nonempty={} contracts22+27=independent C4=actual C37=full",
        cases.len() + replays.len(),
        accepted,
        refused,
        nonempty
    );
}
