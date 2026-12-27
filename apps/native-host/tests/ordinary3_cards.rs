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
