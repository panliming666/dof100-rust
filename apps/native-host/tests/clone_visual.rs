use dof100_native_host::{clone_visual, store::CharacterRecord};
use serde_json::Value;
use std::collections::BTreeMap;

#[test]
#[ignore = "actual fd72 CloneVisual, ExchangeCloneVisual and mode-0 summary evidence"]
fn actual_fd72_clone_visual_component_matches_source() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let bytes = std::fs::read(std::env::var("CSHARP_CLONE_VISUAL_SOURCE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(source["Schema"], 1);
    let catalog: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/clone-visual-fd72.json"
    ))
    .unwrap();
    assert_eq!(
        catalog, source["Catalog"],
        "entire original factory classification"
    );
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let getters = source["Getters"].as_array().unwrap();
    let exchanges = source["Exchanges"].as_array().unwrap();
    let scenes = source["Scenes"].as_array().unwrap();
    assert_eq!(getters.len(), 188);
    assert_eq!(exchanges.len(), 418);
    assert_eq!(scenes.len(), 12);
    let mut errors = 0;
    let mut direct_inheritance = 0;
    let mut chain_inheritance = 0;
    for case in getters {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let before = row.clone();
        let result = clone_visual::visual(
            &row,
            case["Part"].as_i64().unwrap().try_into().unwrap(),
            case["Worn"].as_i64().unwrap(),
        );
        assert_eq!(row, before, "getter must remain read-only");
        if case["Error"].is_null() {
            assert_eq!(
                result.unwrap(),
                case["Result"].as_u64().unwrap() as u32,
                "getter {}",
                case["Name"]
            );
        } else {
            assert!(result.is_err(), "getter rejection {}", case["Name"]);
            errors += 1;
        }
    }
    for case in exchanges {
        let row: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let before = row.clone();
        let result = clone_visual::exchange(
            &row,
            case["After"].as_str().unwrap(),
            case["Part"].as_i64().unwrap().try_into().unwrap(),
            case["Incoming"].as_i64().unwrap(),
            case["Outgoing"].as_i64().unwrap(),
        );
        assert_eq!(row, before, "exchange must not mutate its input");
        if case["Error"].is_null() {
            // No-op gates preserve exact raw strings; actual JsonNode writes
            // also compare exact .NET escaping and property insertion order.
            assert_eq!(
                result.unwrap(),
                case["Result"].as_str().unwrap(),
                "exchange {}",
                case["Name"]
            );
            let name = case["Name"].as_str().unwrap();
            direct_inheritance += usize::from(name.starts_with("ordinary-to-clone-"));
            chain_inheritance += usize::from(name.starts_with("clone-chain-"));
        } else {
            assert!(result.is_err(), "exchange rejection {}", case["Name"]);
            errors += 1;
        }
    }
    for case in scenes {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let avatars: BTreeMap<u8, u32> = serde_json::from_value(case["Avatars"].clone()).unwrap();
        let mut body = STANDARD.decode(case["Before"].as_str().unwrap()).unwrap();
        // Before is the actual original no-clone FillTownAvatarSummary output,
        // whose optional aura payload has already been inserted. The native
        // pipeline overlays clone rows before that existing insertion stage.
        let aura_insert = avatars
            .get(&9)
            .filter(|&&item| item > 0 && item < u32::MAX)
            .map(|_| {
                let name = u32::from_le_bytes(body[147..151].try_into().unwrap()) as usize;
                151 + name + 6 + 9 * 25 + 20
            });
        if let Some(at) = aura_insert {
            assert_eq!(body[at..at + 4], [0; 4]);
            body.drain(at..at + 4);
        }
        clone_visual::overlay_summary(&row, &avatars, &mut body).unwrap();
        if let Some(at) = aura_insert {
            body.splice(at..at, [0; 4]);
        }
        assert_eq!(
            body,
            STANDARD.decode(case["After"].as_str().unwrap()).unwrap(),
            "full summary {}",
            case["Name"]
        );
    }
    assert_eq!(direct_inheritance, 128);
    assert_eq!(chain_inheritance, 128);
    assert!(errors >= 4);
    println!(
        "NATIVE_CLONE_VISUAL_FD72_COMPONENT_PASS getters={} exchanges={} scenes={} direct=128 chain=128 mysql=false tcp=false",
        getters.len(),
        exchanges.len(),
        scenes.len()
    );
}
