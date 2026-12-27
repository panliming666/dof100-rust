use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_cards::{self, CardClaimContext, plan71, resume_mail},
    ordinary3_settlement::OrdinaryCardState,
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
fn document(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

#[test]
#[ignore = "original C71 exact StateJson CAS witnesses; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_raw_state_cas_witnesses() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let families = source["Game"]["OrdinaryThreeCardClaim"]["ServiceCases"]
        .as_array()
        .unwrap();
    assert_eq!(families.len(), 7);
    let mut count = 0;
    for family in families
        .iter()
        .filter(|f| (36..=38).contains(&f["Variant"].as_i64().unwrap()))
    {
        for case in family["Commands"].as_array().unwrap() {
            let selected: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let current: CharacterRecord =
                serde_json::from_value(case["CurrentBeforeRow"].clone()).unwrap();
            let physical: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let after: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let selected_after: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: case["BeforeRevision"].as_i64().unwrap(),
                account: account.clone(),
                characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
                globals: case["BeforeWorld"].clone(),
            };
            assert_eq!(case["SourceSelectedRawMatchesCurrent"], false);
            assert_ne!(selected.state_json, current.state_json);
            assert!(
                !dof100_native_host::ordinary3_card_session::selected_matches_current(
                    &snapshot, &selected
                )
                .unwrap()
            );
            if family["Variant"] == 38 {
                assert_eq!(physical.state_json, selected.state_json);
                assert_ne!(current.state().unwrap(), selected.state().unwrap());
            } else {
                assert_eq!(physical.state().unwrap(), selected.state().unwrap());
                assert_ne!(physical.state_json, selected.state_json);
            }
            assert_eq!(selected_after.state_json, selected.state_json);
            assert_eq!(after.state_json, physical.state_json);
            assert_eq!(case["BeforeRevision"], case["AfterRevision"]);
            assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
            assert_eq!(
                case["BeforeDocumentRevision"],
                case["AfterDocumentRevision"]
            );
            assert_eq!(case["MailboxBefore"], case["MailboxAfter"]);
            assert_eq!(case["CacheBefore"], case["CacheAfter"]);
            assert_eq!(case["Frames"].as_array().unwrap().len(), 1);
            let frame = STANDARD
                .decode(case["Frames"][0].as_str().unwrap())
                .unwrap();
            let expected = encode_native_server_packet(
                MessageKey {
                    class: 1,
                    opcode: 71,
                },
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                &dof100_native_host::ordinary3_settlement::card_rejection(22),
                false,
            )
            .unwrap();
            assert_eq!(frame, expected);
            count += 1;
        }
    }
    assert_eq!(count, 9);
    println!(
        "RUST_ORDINARY3_CARD_RAW_CAS_SOURCE_PASS commands=9 whitespace=3 escaped-key=3 zero-to-positive-pool=3 original-raw-rejection=true"
    );
}

#[test]
#[ignore = "actual C4/C7 retain GameSession references in solo card rounds; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_round_selection_identity() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreeCardSelection"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 4);
    let mut count = 0;
    let mut deselected_rounds = 0;
    let mut published_remaps = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            if case["Opcode"] != 4 && case["Opcode"] != 7 {
                continue;
            }
            let before = &case["Before"];
            let after = &case["After"];
            let mut runtime: RoomRuntime =
                serde_json::from_value(before["Runtime"].clone()).unwrap();
            let after_runtime: RoomRuntime =
                serde_json::from_value(after["Runtime"].clone()).unwrap();
            let before_cards: OrdinaryCardState =
                serde_json::from_value(before["Cards"].clone()).unwrap();
            let after_cards: OrdinaryCardState =
                serde_json::from_value(after["Cards"].clone()).unwrap();
            assert_eq!(
                runtime.cards, before_cards,
                "source view has one card authority"
            );
            assert_eq!(after_runtime.cards, after_cards);
            let old = before["SelectedId"]
                .as_u64()
                .map(|v| u16::try_from(v).unwrap());
            let new = after["SelectedId"]
                .as_u64()
                .map(|v| u16::try_from(v).unwrap());
            runtime.cards.selection_changed(old, new).unwrap();
            assert_eq!(
                runtime.cards, after_cards,
                "all original card fields and session-key projections {}/{}",
                family["Name"], case["Name"]
            );
            if let Some(round) = after_cards.round.as_ref() {
                assert_eq!(round.members, [new.unwrap_or(0)]);
                if new.is_none() {
                    deselected_rounds += 1;
                }
                if !round.published_free.is_empty() || !round.published_paid.is_empty() {
                    published_remaps += 1;
                    assert!(
                        round
                            .published_free
                            .keys()
                            .chain(round.published_paid.keys())
                            .all(|&id| id == new.unwrap_or(0))
                    );
                }
            }
            assert!(
                !case["Frames"].as_array().unwrap().is_empty(),
                "actual selection/deselection completed its responses"
            );
            count += 1;
        }
    }
    assert_eq!((count, deselected_rounds, published_remaps), (20, 6, 10));
    println!(
        "RUST_ORDINARY3_CARD_SELECTION_SOURCE_PASS families=4 commands=20 c7-null-member=observed runtime-authority=single"
    );
}

#[test]
#[ignore = "actual C71/C72 after C7 has cleared Selected; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_commands_after_deselection() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreeCardSelection"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 4);
    let mut rejected = 0;
    let mut silent = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            if !matches!(opcode, 71 | 72) {
                continue;
            }
            assert!(case["Before"]["SelectedId"].is_null());
            assert_eq!(
                case["Before"], case["After"],
                "unselected card requests preserve the retained round and complete observable session"
            );
            let actual = ordinary3_cards::unselected_packets(opcode).unwrap();
            let frames = case["Frames"].as_array().unwrap();
            assert_eq!(actual.len(), frames.len());
            for (packet, frame) in actual.iter().zip(frames) {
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
                assert_eq!(encoded, frame, "complete original unselected card response");
            }
            if opcode == 71 {
                rejected += 1;
                assert_eq!(actual[0].body.len(), 35);
            } else {
                silent += 1;
                assert!(actual.is_empty());
            }
        }
    }
    assert_eq!((rejected, silent), (8, 8));
    println!(
        "RUST_ORDINARY3_CARD_UNSELECTED_SOURCE_PASS c71-full-rejection=8 c72-silent=8 stale-round=preserved"
    );
}

#[test]
#[ignore = "original C4/C7 entire ordinary room runtime, including dirty retained state and unregister clearing; GitHub Actions only"]
fn actual_csharp_ordinary_three_selection_and_deselection_full_runtime() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreeCardSelection"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 4);
    let mut count = 0;
    let mut dirty_clear = 0;
    let mut dirty_preserved = 0;
    let mut reconnect = 0;
    let mut privilege_clears = 0;
    let mut roster_privilege_clears = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            let opcode = case["Opcode"].as_u64().unwrap();
            if !matches!(opcode, 4 | 7) {
                continue;
            }
            let before: &Value = &case["Before"];
            let after: &Value = &case["After"];
            let before_runtime: RoomRuntime =
                serde_json::from_value(before["Runtime"].clone()).unwrap();
            let expected: RoomRuntime = serde_json::from_value(after["Runtime"].clone()).unwrap();
            let previous = before["SelectedId"]
                .as_u64()
                .map(|v| u16::try_from(v).unwrap());
            let mut actual = before_runtime.clone();
            if opcode == 4 {
                let request = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
                let index = usize::from(u16::from_le_bytes(request[..2].try_into().unwrap()));
                let row: CharacterRecord =
                    serde_json::from_value(before["Roster"][index].clone()).unwrap();
                assert_eq!(
                    row.id,
                    u16::try_from(after["SelectedId"].as_u64().unwrap()).unwrap()
                );
                assert_eq!(
                    case["PostgresUp"], false,
                    "pinned native MySQL path executes town privilege refresh"
                );
                actual
                    .apply_ordinary_selection(
                        previous,
                        &row,
                        case["ChannelReconnect"].as_bool().unwrap(),
                        case["RoomType"].as_u64().unwrap() as u8,
                    )
                    .unwrap();
                // Host identity is already updated at C4's early Selected
                // assignment. The final adapter is also valid in that order.
                let mut early = before_runtime.clone();
                early
                    .cards
                    .selection_changed(previous, Some(row.id))
                    .unwrap();
                early
                    .apply_ordinary_selection(
                        previous,
                        &row,
                        case["ChannelReconnect"].as_bool().unwrap(),
                        case["RoomType"].as_u64().unwrap() as u8,
                    )
                    .unwrap();
                assert_eq!(early, actual);
                if case["ChannelReconnect"] == true {
                    reconnect += 1;
                }
            } else {
                actual.apply_ordinary_deselection(previous).unwrap();
                assert_eq!(
                    case["PhysicalBeforeRow"], case["PhysicalAfterRow"],
                    "original38/1 login room is not a last_public_town save"
                );
            }
            assert_eq!(
                actual, expected,
                "every original runtime field {}/{}",
                family["Name"], case["Name"]
            );
            if !before_runtime.potion_ready_at.is_empty() {
                dirty_clear += 1;
                assert!(
                    actual.potion_ready_at.is_empty(),
                    "UnregisterOnline clears potion cooldowns for both commands"
                );
                assert!(actual.seria_motion.is_none());
            }
            if before_runtime.privilege_buff_entry != 0 {
                privilege_clears += 1;
                if opcode == 7 {
                    roster_privilege_clears += 1;
                }
                assert_eq!(
                    actual.privilege_buff_entry, 0,
                    "C4 Town refresh and C7 SendRosterAsync privilege publication clear the entry"
                );
            }
            if !before_runtime.ground_drops.is_empty() {
                dirty_preserved += 1;
                assert_eq!(actual.ground_drops, before_runtime.ground_drops);
                assert_eq!(
                    actual.dungeon_entered_at_ticks,
                    before_runtime.dungeon_entered_at_ticks
                );
                assert_eq!(
                    actual.paid_revival_entry_ticks,
                    before_runtime.paid_revival_entry_ticks
                );
                assert_eq!(
                    actual.settlement_published,
                    before_runtime.settlement_published
                );
            }
            count += 1;
        }
    }
    assert_eq!(
        (
            count,
            dirty_clear,
            dirty_preserved,
            reconnect,
            privilege_clears,
            roster_privilege_clears
        ),
        (20, 3, 5, 1, 3, 2)
    );
    println!(
        "RUST_ORDINARY3_SELECTION_RUNTIME_SOURCE_PASS commands=20 full-runtime=source retained-ground=5 potion-clears=source no-pure-town-save=true privilege-clears=3 c7-roster-privilege-clears=2"
    );
}

struct FreeChoice {
    card: i32,
    available: Vec<i32>,
    calls: usize,
}
impl dof100_native_host::ordinary3_combat::LootRandom for FreeChoice {
    fn draw(
        &mut self,
        kind: dof100_native_host::ordinary3_combat::DrawKind,
        min: i64,
        max: i64,
    ) -> Result<i64, dof100_native_host::store::StoreError> {
        assert_eq!(
            kind,
            dof100_native_host::ordinary3_combat::DrawKind::NextMax
        );
        assert_eq!((min, max), (0, self.available.len() as i64));
        self.calls += 1;
        assert_eq!(self.calls, 1, "one original free-card random choice");
        Ok(self.available.iter().position(|&c| c == self.card).unwrap() as i64)
    }
}

#[test]
#[ignore = "actual C72/automatic idle/exit free card helpers and retained complete C42 tail; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_choice_timeout_and_exit_free() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreeCardFlow"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 24);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut exits = 0;
    let mut automatic = 0;
    let mut forced_layout = 0;
    let mut shape_after_claim = 0;
    for case in cases {
        assert!(
            case["Exception"].is_null(),
            "original flow {} {}",
            case["Name"],
            case["Exception"]
        );
        let before = &case["Before"];
        let after = &case["After"];
        let row: CharacterRecord = serde_json::from_value(before["Row"].clone()).unwrap();
        let physical: CharacterRecord =
            serde_json::from_value(before["PhysicalRow"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(after["Row"].clone()).unwrap();
        let expected_physical: CharacterRecord =
            serde_json::from_value(after["PhysicalRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(before["Runtime"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(after["Runtime"].clone()).unwrap();
        let cards: OrdinaryCardState = serde_json::from_value(before["Cards"].clone()).unwrap();
        let expected_cards: OrdinaryCardState =
            serde_json::from_value(after["Cards"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: account.clone(),
            characters: vec![physical],
            globals: before["World"].clone(),
        };
        let frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
            .collect::<Vec<_>>();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let available = (0..4)
            .filter(|c| !cards.round.as_ref().unwrap().free_owners.contains_key(c))
            .collect::<Vec<_>>();
        let chosen = if expected_cards.free_card_index >= 0 {
            expected_cards.free_card_index
        } else {
            available[0]
        };
        let mut ticks = case["NowTicks"].as_i64().unwrap();
        if expected_cards.auto_card_due_ticks != cards.auto_card_due_ticks
            && expected_cards.auto_card_due_ticks != 0
        {
            ticks = expected_cards.auto_card_due_ticks - 50_000_000;
            assert!(
                (case["NowTicks"].as_i64().unwrap()..=case["ClockAfterTicks"].as_i64().unwrap())
                    .contains(&ticks)
            );
        }
        let mut example = None;
        let matched=(case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()).any(|now|{
            let context=CardClaimContext{runtime:&runtime,cards:&cards,current_owner:case["CurrentOwner"].as_bool().unwrap(),now,now_ticks:ticks,mailbox:document(&before["Cache"]),persisted_mailbox:document(&before["Mailbox"]),asset_store_ok:true,reserve_store_ok:true,mail_store_ok:true,confirm_store_ok:true};
            let mut random=FreeChoice{card:chosen,available:available.clone(),calls:0};
            let plan=match case["Kind"].as_str().unwrap(){"Choice"=>ordinary3_cards::plan72(&snapshot,&row,&body,&context,&mut random),"Automatic"=>ordinary3_cards::plan_automatic(&snapshot,&row,&context,case["PollTicks"].as_i64().unwrap(),&mut random),"Exit"=>ordinary3_cards::plan_exit_free(&snapshot,&row,&context,&mut random),_=>unreachable!()}.unwrap_or_else(|e|panic!("original card flow {} {e:?}",case["Name"]));
            let grant=&plan.grant;
            let packets=grant.packets.iter().zip(&frames).map(|(p,f)|encode_native_server_packet(MessageKey{class:p.class,opcode:p.opcode},u16::from_le_bytes(f[11..13].try_into().unwrap()),&p.body,p.compressed).unwrap()).collect::<Vec<_>>();
            let same=grant.character.state().unwrap()==expected.state().unwrap()&&grant.stored_character.state().unwrap()==expected_physical.state().unwrap()&&grant.globals==after["World"]&&grant.runtime==expected_runtime&&grant.cards==expected_cards&&grant.persisted_document.clone().unwrap_or(Value::Null)==after["Mailbox"]&&grant.runtime_document.clone().unwrap_or(Value::Null)==after["Cache"]&&grant.packets.len()==frames.len()&&packets==frames&&plan.town_exit_requested==case["TownExitRequested"].as_bool().unwrap();
            assert_eq!(random.calls,usize::from(plan.attempted&&!available.is_empty()));
            if example.is_none(){example=Some(serde_json::json!({"selected":grant.character,"physical":grant.stored_character,"world":grant.globals,"runtime":grant.runtime,"cards":grant.cards,"physical-doc":grant.persisted_document,"cache":grant.runtime_document,"packets":packets,"attempted":plan.attempted,"exit":plan.town_exit_requested}));}same
        });
        assert!(
            matched,
            "original flow {} expected={} frames={frames:?} sample={example:?}",
            case["Name"], after
        );
        if case["TownExitRequested"] == true {
            exits += 1;
            assert!(
                !case["TailFrames"].as_array().unwrap().is_empty(),
                "real C42 continuation is retained"
            );
            assert_eq!(case["Final"]["Runtime"]["Phase"], "Town");
            assert_eq!(
                case["Final"]["PhysicalRow"], after["PhysicalRow"],
                "ordinary cleared exit does not grant assets twice"
            );
        } else {
            assert_eq!(
                case["Final"], *after,
                "non-return helper has no hidden tail"
            );
            assert!(case["TailFrames"].as_array().unwrap().is_empty());
        }
        if case["Kind"] == "Automatic" {
            automatic += 1;
        }
        if case["Kind"] == "Exit" && !cards.card_layout_ready && expected_cards.card_layout_ready {
            forced_layout += 1;
        }
        if matches!(case["Variant"].as_i64(), Some(1 | 2 | 5)) {
            shape_after_claim += 1;
            assert!(
                expected_cards.free_card_claimed,
                "source grants free card before validating C72 shape"
            );
            assert!(
                !frames
                    .iter()
                    .any(|f| f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 72)
            );
        }
    }
    assert_eq!(
        (exits, automatic, forced_layout, shape_after_claim),
        (3, 8, 1, 3)
    );
    println!(
        "RUST_ORDINARY3_CARD_FLOW_SOURCE_PASS cases=24 choice=12 automatic=8 exit-free=4 complete-town-tail=retained"
    );
}
#[test]
#[ignore = "original C71 scalar gear/bag fallback/mail confirm stages and cache versus physical documents; GitHub Actions only"]
fn actual_csharp_ordinary_three_free_paid_cards_and_mail_partial_saves() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["OrdinaryThreeCardClaim"];
    assert_eq!(ordinary3_cards::metadata().unwrap(), data["Metadata"]);
    assert_eq!(ordinary3_cards::validate_catalog().unwrap(), 3219);
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 32);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut count = 0;
    let mut mail = 0;
    let mut rejected = 0;
    let mut cache_split = 0;
    let mut doc_failed = 0;
    let mut confirm_failed = 0;
    let mut asset_failed = 0;
    let mut delivered_resume = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            assert!(
                case["Exception"].is_null(),
                "original fixture remains supported {} {}",
                family["Name"],
                case["Exception"]
            );
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let physical: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let expected_physical: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
            let cards: OrdinaryCardState =
                serde_json::from_value(case["CardsBefore"].clone()).unwrap();
            let expected_cards: OrdinaryCardState =
                serde_json::from_value(case["CardsAfter"].clone()).unwrap();
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                characters: vec![physical],
                globals: case["BeforeWorld"].clone(),
            };
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            let mut ticks = case["NowTicks"].as_i64().unwrap();
            if expected_cards.auto_card_due_ticks != cards.auto_card_due_ticks
                && expected_cards.auto_card_due_ticks != 0
            {
                ticks = expected_cards.auto_card_due_ticks - 50_000_000;
                assert!(
                    (case["NowTicks"].as_i64().unwrap()
                        ..=case["ClockAfterTicks"].as_i64().unwrap())
                        .contains(&ticks)
                );
            }
            let mut example = None;
            let matched=(case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()).any(|now|{
            let context=CardClaimContext{runtime:&runtime,cards:&cards,current_owner:case["CurrentOwner"].as_bool().unwrap(),now,now_ticks:ticks,mailbox:document(&case["CacheBefore"]),persisted_mailbox:document(&case["MailboxBefore"]),asset_store_ok:case["AssetStoreOk"].as_bool().unwrap(),reserve_store_ok:case["ReserveStoreOk"].as_bool().unwrap(),mail_store_ok:case["MailStoreOk"].as_bool().unwrap(),confirm_store_ok:case["ConfirmStoreOk"].as_bool().unwrap()};
            let plan=if case["Kind"]=="Deliver"{resume_mail(&snapshot,&row,&context)}else{plan71(&snapshot,&row,&body,&context)}.unwrap_or_else(|e|panic!("source original card {} {} error={e:?}",family["Name"],case["Name"]));let packets=plan.packets.iter().zip(&frames).map(|(p,f)|encode_native_server_packet(MessageKey{class:p.class,opcode:p.opcode},u16::from_le_bytes(f[11..13].try_into().unwrap()),&p.body,p.compressed).unwrap()).collect::<Vec<_>>();
            let stored_doc=plan.persisted_document.clone().unwrap_or(Value::Null);let runtime_doc=plan.runtime_document.clone().unwrap_or(Value::Null);let same=plan.character.state().unwrap()==expected.state().unwrap()&&plan.stored_character.state().unwrap()==expected_physical.state().unwrap()&&plan.globals==case["AfterWorld"]&&plan.runtime==expected_runtime&&plan.cards==expected_cards&&stored_doc==case["MailboxAfter"]&&runtime_doc==case["CacheAfter"]&&plan.packets.len()==frames.len()&&packets==frames;
            if example.is_none(){example=Some(serde_json::json!({"selected":plan.character,"stored-role":plan.stored_character,"globals":plan.globals,"runtime":plan.runtime,"cards":plan.cards,"physical-doc":stored_doc,"cache-doc":runtime_doc,"packets":packets,"asset":plan.asset_candidate.is_some(),"reserve":plan.reserve_candidate.is_some(),"mail":plan.mail_candidate.is_some(),"confirm":plan.confirm_candidate.is_some()}));}same
        });
            assert!(
                matched,
                "all original card stages {}/{} expected-selected={} expected-physical={} expected-world={} expected-runtime={} expected-cards={} physical-doc={} cache-doc={} frames={:?} sample={:?}",
                family["Name"],
                case["Name"],
                case["SelectedAfter"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["AfterRuntime"],
                case["CardsAfter"],
                case["MailboxAfter"],
                case["CacheAfter"],
                frames,
                example
            );
            if case["CacheAfter"] != case["MailboxAfter"] {
                cache_split += 1;
            }
            if !case["MailStoreOk"].as_bool().unwrap() {
                doc_failed += 1;
                assert_eq!(case["MailboxBefore"], case["MailboxAfter"]);
                assert!(expected_cards.free_card_claimed);
                assert!(
                    expected
                        .state()
                        .unwrap()
                        .get("pending_story_card_mail")
                        .is_some()
                );
            }
            if !case["ConfirmStoreOk"].as_bool().unwrap() {
                confirm_failed += 1;
                assert!(
                    expected
                        .state()
                        .unwrap()
                        .get("pending_story_card_mail")
                        .is_some()
                );
                assert_ne!(case["MailboxBefore"], case["MailboxAfter"]);
            }
            if !case["AssetStoreOk"].as_bool().unwrap() {
                asset_failed += 1;
                assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
                assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
            }
            for frame in &frames {
                let opcode = u16::from_le_bytes([frame[1], frame[2]]);
                if opcode == 99 {
                    mail += 1;
                    if case["Kind"] == "Deliver" {
                        delivered_resume += 1;
                    }
                }
                if frame[0] == 1 && opcode == 71 && frame[16] == 0 {
                    if case["CurrentOwner"] == false {
                        assert_eq!(
                            &frame[16..],
                            &[0, 20, 0],
                            "original common owner guard precedes the C71 handler"
                        );
                    } else {
                        assert_eq!(
                            frame.len() - 16,
                            35,
                            "original handler rejection still carries all eight card positions"
                        );
                    }
                    rejected += 1;
                }
            }
            count += 1;
        }
    }
    assert_eq!(count, 100);
    assert_eq!(doc_failed, 1);
    assert_eq!(confirm_failed, 1);
    assert_eq!(asset_failed, 4);
    assert!(mail >= 8 && rejected > 15 && cache_split > 4 && delivered_resume == 1);
    println!(
        "RUST_ORDINARY3_CARD_CLAIM_SOURCE_PASS families={} commands={count} mailbox-alarms={mail} rejection={rejected} cache-physical-split={cache_split} asset-failure={asset_failed} document-failure={doc_failed} confirm-failure={confirm_failed} resume={delivered_resume} stage-authority=all",
        cases.len()
    );
}

#[test]
#[ignore = "two original six-room clears on one selected session, return and next entry; GitHub Actions only"]
fn actual_csharp_ordinary_three_two_entries_preserve_card_receipt_boundaries() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreeCardCycle"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 2);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut commands = 0;
    let mut kills = 0;
    for family in cases {
        let entries = family["Entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        let mut previous_ticks = None;
        let mut previous_receipts = Value::Null;
        let mut previous_card = None;
        for entry in entries {
            kills += entry["Killed"].as_u64().unwrap();
            assert_eq!(entry["Killed"], 32);
            // Original C70 requires the actual prior C69 scroll handshake.
            // Compare both complete UI responses rather than forcing flags.
            for (opcode, before_key, after_key, frames_key) in [
                (69, "AfterResult", "AfterScroll", "ScrollFrames"),
                (70, "AfterScroll", "AfterLayout", "LayoutFrames"),
            ] {
                let before: &Value = &entry[before_key];
                let after: &Value = &entry[after_key];
                let row: CharacterRecord = serde_json::from_value(before["Row"].clone()).unwrap();
                let cards: OrdinaryCardState =
                    serde_json::from_value(before["Cards"].clone()).unwrap();
                let expected: OrdinaryCardState =
                    serde_json::from_value(after["Cards"].clone()).unwrap();
                let ticks = if opcode == 70 {
                    let ticks = expected.round.as_ref().unwrap().deadline_ticks - 80_000_000;
                    assert!(
                        (entry["LayoutNowTicks"].as_i64().unwrap()
                            ..=entry["UiClockAfterTicks"].as_i64().unwrap())
                            .contains(&ticks)
                    );
                    ticks
                } else {
                    entry["ScrollNowTicks"].as_i64().unwrap()
                };
                let mut random = FreeChoice {
                    card: 0,
                    available: vec![0, 1, 2, 3],
                    calls: 0,
                };
                let ui = dof100_native_host::ordinary3_settlement::plan_ui(
                    &row,
                    &cards,
                    opcode,
                    &[],
                    &dof100_native_host::ordinary3_settlement::CardUiContext {
                        phase: "Dungeon",
                        settlement_published: true,
                        current_owner: true,
                        now_ticks: ticks,
                        remaining_fatigue: entry["RemainingFatigue"].as_u64().unwrap() as u16,
                        free_fatigue: entry["FreeFatigue"].as_bool().unwrap(),
                    },
                    &mut random,
                )
                .unwrap();
                assert_eq!(random.calls, 0, "the original C46 already froze this round");
                assert_eq!(ui.cards, expected);
                let frames = entry[frames_key].as_array().unwrap();
                assert_eq!(ui.packets.len(), frames.len());
                for (packet, frame) in ui.packets.iter().zip(frames) {
                    let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                    let native = encode_native_server_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                        &packet.body,
                        packet.compressed,
                    )
                    .unwrap();
                    assert_eq!(native, frame, "complete original C69/C70 initialization");
                }
            }
            let selection: OrdinaryCardState =
                serde_json::from_value(entry["AfterSelection"]["Cards"].clone()).unwrap();
            assert_eq!(
                selection,
                OrdinaryCardState::default(),
                "C16 resets the new card round"
            );
            let ticks = entry["AfterSelection"]["Runtime"]["DungeonEnteredAtTicks"]
                .as_i64()
                .unwrap();
            if let Some(old) = previous_ticks {
                assert_ne!(ticks, old, "new receipt uses the actual new entry time");
            }
            previous_ticks = Some(ticks);
            if let Some(old) = previous_card {
                let before: OrdinaryCardState =
                    serde_json::from_value(entry["BeforeEntry"]["Cards"].clone()).unwrap();
                assert_eq!(
                    before, old,
                    "return and readiness preserve the previous frozen card state until C16"
                );
            }
            let selected: CharacterRecord =
                serde_json::from_value(entry["AfterSelection"]["PhysicalRow"].clone()).unwrap();
            let selected_state = selected.state().unwrap();
            assert_eq!(
                selected_state
                    .get("dungeon_reward_receipts")
                    .cloned()
                    .unwrap_or(Value::Null),
                previous_receipts,
                "C16 retains already-issued reward receipts"
            );
            for case in entry["Commands"].as_array().unwrap() {
                assert!(
                    case["Exception"].is_null(),
                    "original continuous command {} {}",
                    family["Name"],
                    case["Exception"]
                );
                let before = &case["Before"];
                let after = &case["After"];
                let row: CharacterRecord = serde_json::from_value(before["Row"].clone()).unwrap();
                let physical: CharacterRecord =
                    serde_json::from_value(before["PhysicalRow"].clone()).unwrap();
                let expected: CharacterRecord =
                    serde_json::from_value(after["Row"].clone()).unwrap();
                let expected_physical: CharacterRecord =
                    serde_json::from_value(after["PhysicalRow"].clone()).unwrap();
                let runtime: RoomRuntime =
                    serde_json::from_value(before["Runtime"].clone()).unwrap();
                let cards: OrdinaryCardState =
                    serde_json::from_value(before["Cards"].clone()).unwrap();
                let expected_runtime: RoomRuntime =
                    serde_json::from_value(after["Runtime"].clone()).unwrap();
                let expected_cards: OrdinaryCardState =
                    serde_json::from_value(after["Cards"].clone()).unwrap();
                let snapshot = NativeAccountSnapshot {
                    revision: 0,
                    account: account.clone(),
                    characters: vec![physical],
                    globals: before["World"].clone(),
                };
                let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
                let frames = case["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                let mut example = None;
                let matched=(case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()).any(|now|{
                    let context=CardClaimContext{runtime:&runtime,cards:&cards,current_owner:case["CurrentOwner"].as_bool().unwrap(),now,now_ticks:case["NowTicks"].as_i64().unwrap(),mailbox:document(&before["Cache"]),persisted_mailbox:document(&before["Mailbox"]),asset_store_ok:true,reserve_store_ok:true,mail_store_ok:true,confirm_store_ok:true};
                    let grant=if case["Opcode"]==71{plan71(&snapshot,&row,&body,&context).unwrap()}else{let mut random=FreeChoice{card:0,available:vec![0,1,2,3],calls:0};let plan=ordinary3_cards::plan72(&snapshot,&row,&body,&context,&mut random).unwrap();assert_eq!(random.calls,0,"previous C71 already claimed this run");assert!(plan.town_exit_requested);plan.grant};
                    let packets=grant.packets.iter().zip(&frames).map(|(p,f)|encode_native_server_packet(MessageKey{class:p.class,opcode:p.opcode},u16::from_le_bytes(f[11..13].try_into().unwrap()),&p.body,p.compressed).unwrap()).collect::<Vec<_>>();
                    let same=grant.character.state().unwrap()==expected.state().unwrap()&&grant.stored_character.state().unwrap()==expected_physical.state().unwrap()&&grant.globals==after["World"]&&grant.runtime==expected_runtime&&grant.cards==expected_cards&&grant.persisted_document.clone().unwrap_or(Value::Null)==after["Mailbox"]&&grant.runtime_document.clone().unwrap_or(Value::Null)==after["Cache"]&&grant.packets.len()==frames.len()&&packets==frames;
                    if example.is_none(){example=Some(serde_json::json!({"row":grant.character,"physical":grant.stored_character,"world":grant.globals,"runtime":grant.runtime,"cards":grant.cards,"mailbox":grant.persisted_document,"cache":grant.runtime_document,"packets":packets}));}same
                });
                assert!(
                    matched,
                    "complete continuous card command {}/{} expected={} frames={frames:?} sample={example:?}",
                    family["Name"], case["Name"], after
                );
                if case["Opcode"] == 72 {
                    assert!(!case["TailFrames"].as_array().unwrap().is_empty());
                    assert_eq!(case["Final"]["Runtime"]["Phase"], "Town");
                }
                commands += 1;
            }
            let town_card: OrdinaryCardState =
                serde_json::from_value(entry["Town"]["Cards"].clone()).unwrap();
            let ready_card: OrdinaryCardState =
                serde_json::from_value(entry["AfterReady"]["Cards"].clone()).unwrap();
            assert_eq!(
                town_card, ready_card,
                "C1715 readiness leaves the old card state intact"
            );
            previous_card = Some(ready_card);
            let stored: CharacterRecord =
                serde_json::from_value(entry["AfterReady"]["PhysicalRow"].clone()).unwrap();
            let state = stored.state().unwrap();
            previous_receipts = state["dungeon_reward_receipts"].clone();
            assert!(previous_receipts.get(format!("card:{ticks}")).is_some());
            assert!(
                state.get("pending_story_card_mail").is_none(),
                "each original mail reservation was confirmed"
            );
        }
        let expected = if family["Variant"] == 0 { 4 } else { 2 };
        assert_eq!(
            previous_receipts.as_object().unwrap().len(),
            expected,
            "normal bag gets free+paid per entry; full bag only receives free mail"
        );
    }
    assert_eq!((commands, kills), (16, 128));
    println!(
        "RUST_ORDINARY3_CARD_CYCLE_SOURCE_PASS families=2 entries=4 commands=16 original-kills=128 receipt-boundaries=source"
    );
}
