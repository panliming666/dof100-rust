use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::{
        AdventureCommandContext, AdventureProgress, AdventureSession, after_tutorial_command,
    },
    mailbox::prepare_level100_mail,
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    tutorial_combat::{CombatEntropy, expert_level_packet, plan39},
};
use serde_json::Value;
#[path = "support/native_world.rs"]
mod native_world;

#[test]
#[ignore = "real original DispatchAsync includes cross-100 mailbox, expert205 and adventure hooks; GitHub Actions only"]
fn actual_csharp_advanced_tutorial_full_dispatch_mail_expert_and_replays() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["TutorialAdvancedNetwork"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 108);
    let mut mail_count = 0;
    let mut expert_count = 0;
    let mut upgrades = 0;
    let mut repeats = 0;
    for case in cases {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let expected_packets = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        let start = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        assert!((start..=start + 30).contains(&end));
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: case["BeforeWorld"].clone(),
            account: account.clone(),
            characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
        };
        let mut cache = AdventureSession::from_snapshot(&snapshot, row.id, start).unwrap();
        let source_cache = &case["AdventureBefore"];
        cache.owner = source_cache["AdventureOwner"]
            .as_u64()
            .unwrap()
            .try_into()
            .unwrap();
        cache.day = source_cache["AdventureDay"]
            .as_i64()
            .unwrap()
            .try_into()
            .unwrap();
        cache.progress = serde_json::from_value(source_cache["Adventure"].clone()).unwrap();
        cache.mastery_level = source_cache["ChallengeMasteryLevel"]
            .as_u64()
            .unwrap()
            .try_into()
            .unwrap();
        cache.last_mastery_experience = source_cache["LastMasteryExperience"].as_u64().unwrap();
        let expected_progress: AdventureProgress =
            serde_json::from_value(case["AdventureAfter"]["Adventure"].clone()).unwrap();
        let expert = expert_level_packet(&row, &expected).unwrap();
        if let Some(expert) = &expert {
            assert_eq!(
                expert.body,
                STANDARD
                    .decode(case["ExpertDetails205"].as_str().unwrap())
                    .unwrap()
            );
            expert_count += 1;
        }
        let mut failure = None;
        let matched = (start..=end).any(|core_now| CombatEntropy::legal_outcomes().any(|entropy| {
            let core = plan39(&snapshot,&row,&runtime,true,&body,core_now,entropy).unwrap();
            (start..=end).any(|mail_now| {
                let mut after = core.character.clone();
                let mut document = case["MailboxBefore"].clone();
                let mut packets = core.packets.iter().map(|p|(p.class,p.opcode,p.body.clone())).collect::<Vec<_>>();
                if row.level < 100 && after.level >= 100 {
                    let mail = prepare_level100_mail((!document.is_null()).then_some(&document),&after,mail_now).unwrap();
                    after = mail.character;
                    if let Some(next) = mail.document { document = next; }
                    if mail.notifications.created { packets.push((0,99,mail.notifications.after.to_le_bytes().to_vec())); }
                }
                if let Some(expert) = expert_level_packet(&row,&after).unwrap() { packets.push((expert.class,expert.opcode,expert.body)); }
                let next = NativeAccountSnapshot {
                    revision: 0,globals: core.globals.clone(),account: account.clone(),
                    characters: snapshot.characters.iter().map(|r|if r.id==after.id {after.clone()}else{r.clone()}).collect(),
                };
                let mut next_cache = cache.clone();
                if let Some(total) = core.last_mastery_experience { next_cache.last_mastery_experience = total; }
                (start..=end).any(|post_now| {
                    let post = after_tutorial_command(&next,&after,&AdventureCommandContext {before:&row,runtime:&core.runtime,cache:&next_cache,now:post_now,guild:(0,0)}).unwrap();
                    let mut all = packets.clone();
                    all.extend(post.packets.iter().map(|p|(p.class,p.opcode,p.body.clone())));
                    let same = after.state().unwrap()==expected.state().unwrap() && core.runtime==expected_runtime
                        && document==case["MailboxAfter"] && native_world::normalized(post.globals.clone())==native_world::normalized(case["AfterWorld"].clone()) && all==expected_packets
                        && post.cache.progress==expected_progress
                        && post.cache.last_mastery_experience==case["AdventureAfter"]["LastMasteryExperience"].as_u64().unwrap()
                        && u64::from(post.cache.mastery_level)==case["AdventureAfter"]["ChallengeMasteryLevel"].as_u64().unwrap();
                    if !same && failure.is_none() {failure=Some(serde_json::json!({"row":after,"world":post.globals,"mailbox":document,"runtime":core.runtime,"packets":all,"cache":post.cache.progress}));}
                    same
                })
            })
        }));
        assert!(
            matched,
            "actual complete C39 dispatch {} expected-row={} expected-mailbox={} expected-packets={:?} candidate={:?}",
            case["Name"], case["PhysicalAfterRow"], case["MailboxAfter"], expected_packets, failure
        );
        if row.level < expected.level {
            upgrades += 1;
        }
        if row.level < 100 && expected.level == 100 {
            mail_count += 1;
            assert_eq!(
                expected.state().unwrap()["level100_highest_mail_sent"],
                true
            );
            assert!(
                expected_packets
                    .iter()
                    .any(|(class, opcode, _)| *class == 0 && *opcode == 99)
            );
        }
        if row.level == expected.level {
            repeats += 1;
            assert_eq!(
                case["MailboxBefore"], case["MailboxAfter"],
                "repeat mail {}",
                case["Name"]
            );
            assert!(expert.is_none());
        }
    }
    assert_eq!(
        (upgrades, mail_count, expert_count, repeats),
        (54, 18, 36, 54)
    );
    println!(
        "NATIVE_TUTORIAL_ADVANCED_NETWORK_CSHARP_PASS cases=108 routes=18 dispatch=complete upgrades=54 mailbox=18 expert205=36 repeats=54 packets=ordered-entire world=exact mailbox=exact cache=actual"
    );
}
