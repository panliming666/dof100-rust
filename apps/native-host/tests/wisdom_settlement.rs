use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootRandom},
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot, StoreError},
    wisdom_pillar::settlement,
};
#[path = "support/wisdom_runtime.rs"]
mod wisdom_runtime;
use serde_json::Value;
struct Draw {
    index: i64,
    calls: usize,
}
impl LootRandom for Draw {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!(kind, DrawKind::NextMax);
        assert_eq!((min, max), (0, 198));
        self.calls += 1;
        Ok(self.index)
    }
}
fn row(v: &Value) -> CharacterRecord {
    serde_json::from_value(v.clone()).unwrap()
}
fn raw(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn op(v: &Value) -> u16 {
    let bytes = raw(v);
    u16::from_le_bytes(bytes[1..3].try_into().unwrap())
}
#[test]
#[ignore = "fd72 actual cleared Wisdom run, original three C46 store boundaries"]
fn actual_fd72_wisdom_piece_receipt_and_clear_candidates() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(settlement::metadata().unwrap(), &source["SettlementFacts"]);
    let mut cases = 0;
    for family in source["WisdomFlow"]["Families"].as_array().unwrap() {
        let Some(case) = family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Name"] == "settle-pieces")
        else {
            continue;
        };
        let selected = row(&case["Row"]);
        let now = case["Now"].as_i64().unwrap();
        let before = &case["Before"];
        let mut snapshot = NativeAccountSnapshot {
            revision: before["Revision"].as_i64().unwrap(),
            globals: before["Globals"].clone(),
            account: serde_json::from_value::<AccountRecord>(
                before["Accounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|a| a["Id"] == selected.account_id)
                    .unwrap()
                    .clone(),
            )
            .unwrap(),
            characters: before["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["AccountId"] == selected.account_id)
                .map(row)
                .collect(),
        };
        let mut runtime = wisdom_runtime::read(&case["RuntimeBefore"]);
        assert!(settlement::can_settle(&runtime, true).unwrap());
        let published = case["Published"].as_array().unwrap();
        assert_eq!(op(&published[0]["Frame"]), 1140);
        wisdom_runtime::compare(&runtime, &published[0]["State"]["Runtime"]);
        let expected = &published[0]["State"]["Sql"];
        let prior = &snapshot.globals["AdventureAccounts"][&selected.account_id]["EpicPieces"];
        let after = &expected["Globals"]["AdventureAccounts"][&selected.account_id]["EpicPieces"];
        let changed = after
            .as_object()
            .unwrap()
            .iter()
            .filter(|(key, count)| prior.get(*key) != Some(*count))
            .collect::<Vec<_>>();
        assert_eq!(changed.len(), 1);
        let piece = changed[0].0.parse::<u32>().unwrap();
        let pieces = settlement::metadata().unwrap()["Pieces"]
            .as_array()
            .unwrap();
        let mut draw = Draw {
            index: pieces
                .iter()
                .position(|p| p.as_u64() == Some(u64::from(piece)))
                .unwrap() as i64,
            calls: 0,
        };
        let plan = settlement::piece_plan(&snapshot, &selected, &runtime, true, now, &mut draw)
            .unwrap()
            .unwrap();
        assert_eq!(draw.calls, 1);
        assert_eq!(plan.piece, Some(piece));
        assert_eq!(plan.globals, expected["Globals"]);
        assert_eq!(
            plan.character,
            row(expected["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == selected.id)
                .unwrap())
        );
        assert_eq!(
            settlement::piece_packet(&plan.globals, &selected.account_id)
                .unwrap()
                .body,
            raw(&published[0]["Frame"])[16..]
        );
        snapshot.globals = plan.globals;
        snapshot
            .characters
            .iter_mut()
            .filter(|r| r.id == selected.id)
            .for_each(|r| *r = plan.character.clone());
        snapshot.revision += 1;
        let logical = dof100_native_host::selection_switch::source_selected_runtime(
            &snapshot,
            &plan.character,
        )
        .unwrap();
        let replay = settlement::piece_plan(&snapshot, &logical, &runtime, true, now, &mut draw)
            .unwrap()
            .unwrap();
        assert_eq!(draw.calls, 1);
        assert_eq!(replay.piece, None);
        assert_eq!(replay.character, logical);
        assert_eq!(replay.globals, snapshot.globals);
        runtime.settlement_published = true;
        let globals = settlement::record_adventure(&snapshot, &logical, &runtime, now).unwrap();
        let quest = settlement::quest_progress_candidate(&snapshot, &logical, now)
            .unwrap()
            .unwrap();
        let first561 = published.iter().find(|p| op(&p["Frame"]) == 561).unwrap();
        assert_eq!(globals, first561["State"]["Sql"]["Globals"]);
        assert_eq!(
            quest,
            row(first561["State"]["Sql"]["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == selected.id)
                .unwrap())
        );
        assert_eq!(
            first561["State"]["Sql"]["Revision"].as_i64().unwrap()
                - before["Revision"].as_i64().unwrap(),
            3
        );
        let reward = published.iter().find(|p| op(&p["Frame"]) == 35).unwrap();
        assert_eq!(
            raw(&settlement::metadata().unwrap()["ClearReward"]),
            raw(&reward["Frame"])[16..]
        );
        cases += 1;
    }
    assert_eq!(cases, 1);
    println!(
        "NATIVE_FD72_WISDOM_SETTLEMENT_COMPONENT_PASS source-case=1 piece-replay=true record=true quest=true no-result-card=true host=false"
    );
}
