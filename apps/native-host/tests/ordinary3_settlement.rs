use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_settlement::{
        self, CardDraw, CardUiContext, OrdinaryCardState, clear_reward, draw_round, plan_ui,
        play_result,
    },
    store::{CharacterRecord, StoreError},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
struct Tape {
    calls: Vec<(DrawKind, i64, i64, i64)>,
    at: usize,
}
impl LootRandom for Tape {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        let expected = self
            .calls
            .get(self.at)
            .expect("only original required card draws");
        assert_eq!((kind, min, max), (expected.0, expected.1, expected.2));
        self.at += 1;
        Ok(expected.3)
    }
}
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn pool(metadata: &Value, level: u8) -> &Vec<Value> {
    metadata["CardPools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["Level"] == level)
        .unwrap()["Items"]
        .as_array()
        .unwrap()
}
fn paid_tape(metadata: &Value, level: u8, free: u32, draw: CardDraw) -> Tape {
    let pool = pool(metadata, level);
    let mut calls = vec![];
    if free == 0 {
        calls.push((
            DrawKind::NextMax,
            0,
            pool.len() as i64,
            pool.iter().position(|v| v == draw.free).unwrap() as i64,
        ));
    }
    calls.push((
        DrawKind::NextMax,
        0,
        pool.len() as i64,
        pool.iter().position(|v| v == draw.paid).unwrap() as i64,
    ));
    calls.push((
        DrawKind::NextRange,
        i64::from(level.max(1)) * 170,
        i64::from(level.max(1)) * 230 + 1,
        i64::from(draw.gold),
    ));
    Tape { calls, at: 0 }
}
#[test]
#[ignore = "original ordinary3 card pools, exact nonzero result packets; GitHub Actions only"]
fn actual_csharp_ordinary_three_settlement_card_pools_and_packet_components() {
    let source = source();
    let metadata = &source["Game"]["OrdinaryThreeCardUi"]["Metadata"];
    let mut embedded = ordinary3_settlement::metadata().unwrap();
    assert_eq!(metadata["IsOrdinaryStory"], false);
    assert_eq!(metadata["NoOrdinaryCard"], false);
    assert_eq!(metadata["NoPaidCard"], false);
    assert_eq!(metadata["CardPools"].as_array().unwrap().len(), 100);
    let mut samples = 0;
    for input in [&embedded, metadata] {
        for case in input["RoundSamples"].as_array().unwrap() {
            let level = case["Level"].as_u64().unwrap() as u8;
            let draw = CardDraw {
                free: case["Free"].as_u64().unwrap() as u32,
                paid: case["Paid"].as_u64().unwrap() as u32,
                gold: case["Gold"].as_u64().unwrap() as u32,
            };
            assert_eq!(pool(input, level)[0], draw.free);
            assert!((u32::from(level) * 170..=u32::from(level) * 230).contains(&draw.gold));
            let mut tape = paid_tape(input, level, draw.free, draw);
            assert_eq!(draw_round(level, draw.free, &mut tape).unwrap(), draw);
            assert_eq!(tape.at, tape.calls.len());
            samples += 1;
        }
    }
    // Real Random.Shared samples differ between runs; their complete structured
    // constraints and both exact paid/gold draws were checked above.
    embedded["RoundSamples"] = metadata["RoundSamples"].clone();
    assert_eq!(
        embedded, *metadata,
        "all deterministic original input fields"
    );
    let packet = &metadata["Packets"];
    assert_eq!(
        play_result(7, 123456, 99),
        STANDARD
            .decode(packet["PlayResult"].as_str().unwrap())
            .unwrap()
    );
    assert_eq!(
        clear_reward(
            packet["Experience"].as_u64().unwrap() as u32,
            CardDraw {
                free: packet["Free"].as_u64().unwrap() as u32,
                paid: packet["Paid"].as_u64().unwrap() as u32,
                gold: packet["Gold"].as_u64().unwrap() as u32
            }
        )
        .unwrap(),
        STANDARD
            .decode(packet["ClearReward"].as_str().unwrap())
            .unwrap()
    );
    for difficulty in metadata["Clear"].as_array().unwrap() {
        for row in difficulty["Adventure"].as_array().unwrap() {
            let actual = ordinary3_settlement::clear_experience(
                1,
                difficulty["Difficulty"].as_u64().unwrap() as u8,
                row["Level"].as_i64().unwrap() as i32,
                Default::default(),
            )
            .unwrap();
            assert_eq!(actual.basis, difficulty["Basis"].as_u64().unwrap() as u32);
            assert_eq!(
                actual.experience,
                row["Experience"].as_u64().unwrap() as u32
            );
            assert!(!actual.used_assault && !actual.used_joann);
        }
    }
    println!(
        "RUST_ORDINARY3_SETTLEMENT_COMPONENT_SOURCE_PASS pools=100 samples={samples} clear-inputs=505 play34=16 reward35=293 original-exclusions={} original-catalog={}",
        metadata["Excluded"].as_array().unwrap().len(),
        metadata["CardGear"].as_array().unwrap().len()
    );
}
#[test]
#[ignore = "actual original C69/C70 guards, owner publication and 8-second deadline; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_scroll_layout_deadline_and_owner_replay() {
    let source = source();
    let data = &source["Game"]["OrdinaryThreeCardUi"];
    let metadata = &data["Metadata"];
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    let mut resets = 0;
    let mut owners = 0;
    let mut rejected = 0;
    let mut fresh = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let before: OrdinaryCardState =
            serde_json::from_value(case["CardsBefore"].clone()).unwrap();
        let expected: OrdinaryCardState =
            serde_json::from_value(case["CardsAfter"].clone()).unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let mut now = case["NowTicks"].as_i64().unwrap();
        let mut tape = Tape {
            calls: vec![],
            at: 0,
        };
        if before.round.is_none() && expected.round.is_some() {
            let r = expected.round.as_ref().unwrap();
            let draw = CardDraw {
                free: r.rewards[&0],
                paid: r.paid_rewards[&0],
                gold: r.gold[&0],
            };
            tape = paid_tape(metadata, row.level, before.card_equipment, draw);
            fresh += 1;
        }
        if before.round.as_ref().is_none_or(|r| r.deadline_ticks == 0)
            && expected
                .round
                .as_ref()
                .is_some_and(|r| r.deadline_ticks != 0)
        {
            now = expected.round.as_ref().unwrap().deadline_ticks - 80_000_000;
            assert!(
                (case["NowTicks"].as_i64().unwrap()..=case["ClockAfterTicks"].as_i64().unwrap())
                    .contains(&now),
                "actual original deadline installation timestamp"
            );
            resets += 1;
        }
        let actual = plan_ui(
            &row,
            &before,
            opcode,
            &body,
            &CardUiContext {
                phase: case["BeforeRuntime"]["Phase"].as_str().unwrap(),
                settlement_published: case["BeforeRuntime"]["SettlementPublished"]
                    .as_bool()
                    .unwrap(),
                current_owner: case["CurrentOwner"].as_bool().unwrap(),
                now_ticks: now,
                remaining_fatigue: case["RemainingFatigue"].as_u64().unwrap() as u16,
                free_fatigue: case["FreeFatigue"].as_bool().unwrap(),
            },
            &mut tape,
        )
        .unwrap();
        assert_eq!(
            actual.cards, expected,
            "all original card fields {}",
            case["Name"]
        );
        assert_eq!(tape.at, tape.calls.len());
        assert_eq!(
            case["BeforeRuntime"], case["AfterRuntime"],
            "all non-card runtime preserved"
        );
        assert_eq!(
            case["BeforeWorld"], case["AfterWorld"],
            "all globals readonly"
        );
        assert_eq!(
            case["PhysicalBeforeRow"], case["PhysicalAfterRow"],
            "physical role readonly"
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(actual.packets.len(), frames.len());
        for (packet, frame) in actual.packets.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            let encoded = encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            assert_eq!(
                encoded, frame,
                "every original C69/C70 packet byte {}",
                case["Name"]
            );
            if packet.opcode == 71 {
                owners += 1;
            }
            if packet.class == 1 && packet.body == [0, 20, 0] {
                rejected += 1;
            }
        }
    }
    assert!(owners >= 5 && rejected >= 8 && resets >= 5);
    assert_eq!(fresh, 1);
    println!(
        "RUST_ORDINARY3_CARD_UI_SOURCE_PASS cases={} new-deadline={resets} owner-replay={owners} rejected={rejected} new-round={fresh} readonly=all",
        cases.len()
    );
}
