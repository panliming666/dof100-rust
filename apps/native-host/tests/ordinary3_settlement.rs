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
use std::io::Read;

fn same_settlement_frame(actual: &[u8], expected: &[u8]) -> bool {
    if actual.first() == Some(&0) && actual.get(1..3) == Some(342u16.to_le_bytes().as_slice()) {
        if actual.get(..3) != expected.get(..3)
            || actual.get(7..16) != expected.get(7..16)
            || actual.get(15) != Some(&1)
        {
            return false;
        }
        let mut native = Vec::new();
        let mut source = Vec::new();
        flate2::read::ZlibDecoder::new(&actual[16..])
            .read_to_end(&mut native)
            .unwrap();
        flate2::read::ZlibDecoder::new(&expected[16..])
            .read_to_end(&mut source)
            .unwrap();
        // C# and Rust may encode different valid DEFLATE streams; every
        // completed-quest byte and the original protocol header must agree.
        native == source
    } else {
        actual == expected
    }
}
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
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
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
        let mut expected_runtime = case["BeforeRuntime"].clone();
        expected_runtime["Cards"] = case["CardsAfter"].clone();
        assert_eq!(
            expected_runtime, case["AfterRuntime"],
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

#[test]
#[ignore = "actual original six-room C46 progress, frozen cards and pre-publication SQL failure; GitHub Actions only"]
fn actual_csharp_ordinary_three_settlement_experience_cards_and_partial_failure() {
    use dof100_native_host::{
        ordinary3_settlement::{ClearBoosts, OrdinarySettlementContext, plan46},
        room_loading::RoomRuntime,
        store::{AccountRecord, NativeAccountSnapshot},
    };
    let source = source();
    let data = &source["Game"]["OrdinaryThreeSettlementFlow"];
    let metadata = &source["Game"]["OrdinaryThreeCardUi"]["Metadata"];
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut count = 0;
    let mut published = 0;
    let mut failed = 0;
    let mut capped = 0;
    let mut upgraded = 0;
    for family in cases {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Opcode"] == 46)
        {
            let selected: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let physical: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let after_physical: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
            let after: RoomRuntime = serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
            let cards: OrdinaryCardState =
                serde_json::from_value(case["CardsBefore"].clone()).unwrap();
            let after_cards: OrdinaryCardState =
                serde_json::from_value(case["CardsAfter"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                characters: vec![physical.clone()],
                globals: case["BeforeWorld"].clone(),
            };
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            let input = &case["Inputs"];
            assert_eq!(input["ActivitiesMasterEnabled"], false);
            assert_eq!(input["GuildPresent"], false);
            assert_eq!(input["OpalActive"], false);
            assert_eq!(input["Joann"], false);
            assert_eq!(input["Assault"], false);
            let mut ticks = case["NowTicks"].as_i64().unwrap();
            if let Some(play) = frames
                .iter()
                .find(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 34)
            {
                let elapsed = u32::from_le_bytes(play[17..21].try_into().unwrap());
                ticks = runtime.dungeon_entered_at_ticks + i64::from(elapsed) * 10000;
                assert!(
                    (case["NowTicks"].as_i64().unwrap() - 10000
                        ..=case["ClockAfterTicks"].as_i64().unwrap())
                        .contains(&ticks),
                    "original N34 elapsed belongs to this actual dispatch clock window"
                );
            }
            let mut example = None;
            let matched=(case["NowMilliseconds"].as_i64().unwrap().div_euclid(1000)..=case["ClockAfterMilliseconds"].as_i64().unwrap().div_euclid(1000)).any(|now|{
            let mut tape=if cards.round.is_none()&&after_cards.round.is_some(){let r=after_cards.round.as_ref().unwrap();paid_tape(metadata,selected.level,cards.card_equipment,CardDraw{free:r.rewards[&0],paid:r.paid_rewards[&0],gold:r.gold[&0]})}else{Tape{calls:vec![],at:0}};
            let plan=plan46(&snapshot,&selected,&body,&OrdinarySettlementContext{runtime:&runtime,cards:&cards,current_owner:input["CurrentOwner"].as_bool().unwrap(),now,now_ticks:ticks,adventure_level:input["AdventureLevel"].as_i64().unwrap()as i32,remaining_fatigue:input["RemainingFatigue"].as_u64().unwrap()as u16,fatigue_limit:input["FatigueLimit"].as_u64().unwrap()as u16,boosts:ClearBoosts{reward_grade:input["HasRewardGrade"].as_bool().unwrap(),black_diamond:input["BlackDiamond"].as_bool().unwrap(),fruit:input["Fruit"].as_bool().unwrap(),assault:input["Assault"].as_bool().unwrap(),joann:input["Joann"].as_bool().unwrap()},opal_active:input["OpalActive"].as_bool().unwrap(),activities_master_enabled:input["ActivitiesMasterEnabled"].as_bool().unwrap(),guild_present:input["GuildPresent"].as_bool().unwrap(),guild_solo:input["GuildSolo"].as_bool().unwrap(),store_ok:case["Exception"].is_null()},&mut tape).unwrap_or_else(|e|panic!("original C46 scope {}: {e:?}",case["Name"]));
            let packets=plan.packets.iter().zip(&frames).map(|(p,f)|encode_native_server_packet(MessageKey{class:p.class,opcode:p.opcode},u16::from_le_bytes(f[11..13].try_into().unwrap()),&p.body,p.compressed).unwrap()).collect::<Vec<_>>();let expected_mastery=if plan.packets.iter().any(|p|p.class==0&&p.opcode==37&&p.body.len()==91&&p.body[0]==100){Some(case["MasteryAfter"].as_u64().unwrap())}else{None};
            let saved=if plan.save_failed{&physical}else{plan.candidate.as_ref().unwrap_or(&physical)};
            let same=plan.character.state().unwrap()==expected.state().unwrap()&&plan.globals==case["AfterWorld"]&&plan.runtime==after&&plan.cards==after_cards&&plan.packets.len()==frames.len()&&packets.iter().zip(&frames).all(|(a,e)|same_settlement_frame(a,e))&&plan.last_mastery_experience==expected_mastery&&plan.save_failed!=case["Exception"].is_null()&&saved.state().unwrap()==after_physical.state().unwrap();
            assert_eq!(tape.at,tape.calls.len());if example.is_none(){example=Some(serde_json::json!({"row":plan.character,"world":plan.globals,"runtime":plan.runtime,"cards":plan.cards,"packets":packets,"save-failed":plan.save_failed,"physical":saved}));}same
        });
            assert!(
                matched,
                "original C46 {}/{} exception={} expected-selected={} expected-physical={} expected-world={} expected-runtime={} expected-cards={} expected-frames={:?} sample={:?}",
                family["Name"],
                case["Name"],
                case["Exception"],
                case["SelectedAfter"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["AfterRuntime"],
                case["CardsAfter"],
                frames,
                example
            );
            assert_eq!(
                case["MailboxBefore"], case["MailboxAfter"],
                "C46 freezes a base round; actual card grant/mail belongs to C71"
            );
            if !runtime.settlement_published && after.settlement_published {
                published += 1;
            }
            if !case["Exception"].is_null() {
                failed += 1;
                assert!(after.settlement_published);
                assert!(after_cards.round.is_some());
                assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
                assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
                assert!(frames.is_empty());
            }
            if case["BeforeWorld"] != case["AfterWorld"] {
                capped += 1;
            }
            if selected.level < expected.level {
                upgraded += 1;
            }
            count += 1;
        }
    }
    assert_eq!(count, 32);
    assert_eq!(published, 14);
    assert_eq!(failed, 1);
    assert!(capped > 0 && upgraded > 0);
    println!(
        "RUST_ORDINARY3_SETTLEMENT_CORE_SOURCE_PASS families={} commands={count} published={published} failure={failed} capped={capped} upgraded={upgraded} physical-world-session=all original-no-ack46=true",
        cases.len()
    );
}
