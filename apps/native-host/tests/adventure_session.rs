use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::{
        AdventureCommandContext, AdventureProgress, AdventureSession, after_tutorial_command,
    },
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    tutorial_combat::{CombatEntropy, plan39},
};
use serde_json::Value;
#[path = "support/native_world.rs"]
mod native_world;

fn verify(step: &Value, account: &AccountRecord) {
    let before: CharacterRecord = serde_json::from_value(
        step.get("BeforeRow")
            .unwrap_or(&step["PhysicalBeforeRow"])
            .clone(),
    )
    .unwrap();
    let expected: CharacterRecord =
        serde_json::from_value(step.get("PostRow").unwrap_or(&step["AfterRow"]).clone()).unwrap();
    let runtime: RoomRuntime = serde_json::from_value(step["RuntimeBefore"].clone()).unwrap();
    let expected_runtime: RoomRuntime =
        serde_json::from_value(step["RuntimeAfter"].clone()).unwrap();
    let start = step["Now"].as_i64().unwrap();
    let end = step
        .get("ClockAfter")
        .and_then(Value::as_i64)
        .unwrap_or(start);
    let post_start = step.get("PostNow").and_then(Value::as_i64).unwrap_or(start);
    let post_end = step
        .get("PostClockAfter")
        .and_then(Value::as_i64)
        .unwrap_or(post_start);
    assert!((0..=30).contains(&(end - start)) && (0..=30).contains(&(post_end - post_start)));
    let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
    let snapshot = NativeAccountSnapshot {
        revision: 0,
        globals: step["BeforeWorld"].clone(),
        account: account.clone(),
        characters: serde_json::from_value(step["SourceOwnerRoster"].clone()).unwrap(),
    };
    let mut cache = AdventureSession::from_snapshot(&snapshot, before.id, start).unwrap();
    let cached = &step["AdventureBefore"];
    cache.owner = cached["AdventureOwner"]
        .as_u64()
        .unwrap()
        .try_into()
        .unwrap();
    cache.day = cached["AdventureDay"].as_i64().unwrap().try_into().unwrap();
    cache.progress = serde_json::from_value(cached["Adventure"].clone()).unwrap();
    cache.mastery_level = cached["ChallengeMasteryLevel"]
        .as_u64()
        .unwrap()
        .try_into()
        .unwrap();
    cache.last_mastery_experience = cached["LastMasteryExperience"].as_u64().unwrap();
    let expected_progress: AdventureProgress =
        serde_json::from_value(step["AdventureAfter"]["Adventure"].clone()).unwrap();
    let expected_world = step.get("PostWorld").unwrap_or(&step["AfterWorld"]);
    let mut frames = step["Frames"].as_array().unwrap().clone();
    if let Some(post) = step.get("PostFrames") {
        frames.extend(post.as_array().unwrap().clone());
    }
    let expected_packets = frames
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
    let mut failures = Vec::new();
    let matched = (start..=end).any(|now| CombatEntropy::legal_outcomes().any(|entropy| {
        let core = plan39(&snapshot, &before, &runtime, true, &body, now, entropy).unwrap();
        (post_start..=post_end).any(|post_now| {
            let next = NativeAccountSnapshot {
                revision: 0, globals: core.globals.clone(), account: account.clone(),
                characters: snapshot.characters.iter().map(|r| if r.id==before.id { core.character.clone() } else { r.clone() }).collect(),
            };
            let mut projected_cache = cache.clone();
            if let Some(total) = core.last_mastery_experience { projected_cache.last_mastery_experience = total; }
            let post = after_tutorial_command(&next, &core.character, &AdventureCommandContext {
                before: &before, runtime: &core.runtime, cache: &projected_cache, now: post_now, guild: (0,0),
            }).unwrap();
            let packets = core.packets.iter().chain(&post.packets).map(|p| (p.class,p.opcode,p.body.clone())).collect::<Vec<_>>();
            let matched = core.character.state().unwrap()==expected.state().unwrap()
                && core.runtime==expected_runtime && native_world::normalized(post.globals.clone())==native_world::normalized(expected_world.clone())
                && post.cache.progress==expected_progress && packets==expected_packets
                && post.cache.last_mastery_experience==step["AdventureAfter"]["LastMasteryExperience"].as_u64().unwrap()
                && u64::from(post.cache.mastery_level)==step["AdventureAfter"]["ChallengeMasteryLevel"].as_u64().unwrap();
            if !matched && failures.len()<2 { failures.push(serde_json::json!({"progress":post.cache.progress,"world":post.globals,"packets":packets})); }
            matched
        })
    }));
    assert!(
        matched,
        "original C39 plus account hooks {} expected-progress={:?} expected-frames={:?} candidates={:?}",
        step.get("Name").unwrap_or(&Value::Null),
        expected_progress,
        expected_packets,
        failures
    );
}

#[test]
#[ignore = "actual original full fresh dispatcher and independent legacy account hooks; GitHub Actions only"]
fn actual_csharp_tutorial_combat_full_adventure_and_challenge_dispatch() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let chains = source["Game"]["TutorialNetworkChains"]["Chains"]
        .as_array()
        .unwrap();
    assert_eq!(chains.len(), 18);
    let mut fresh = 0;
    for chain in chains {
        for step in chain["Steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|step| step["Opcode"] == 39)
        {
            verify(step, &account);
            fresh += 1;
        }
    }
    assert_eq!(fresh, 36);
    let advanced = source["Game"]["TutorialAdvanced"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(advanced.len(), 360);
    for step in advanced {
        verify(step, &account);
    }
    let retained = source["Game"]["TutorialAccepted"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(retained.len(), 72);
    for step in retained {
        verify(step, &account);
    }
    println!(
        "NATIVE_TUTORIAL_ADVENTURE_DISPATCH_PASS routes=18 fresh-full-dispatch={fresh} advanced-core-sync=360 retained-core-sync=72 progress=actual challenge=actual mastery-cache=actual random-wear=legal-complete-results"
    );
}
