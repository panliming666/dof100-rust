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

#[test]
#[ignore = "actual original full DispatchAsync C39 and cached account HUD; GitHub Actions only"]
fn actual_csharp_tutorial_combat_full_adventure_and_challenge_dispatch() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let chains = source["Game"]["TutorialNetworkChains"]["Chains"]
        .as_array()
        .unwrap();
    assert_eq!(chains.len(), 18);
    let mut commands = 0;
    for chain in chains {
        for step in chain["Steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|step| step["Opcode"] == 39)
        {
            let before: CharacterRecord =
                serde_json::from_value(step["BeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(step["AfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(step["RuntimeBefore"].clone()).unwrap();
            let after_runtime: RoomRuntime =
                serde_json::from_value(step["RuntimeAfter"].clone()).unwrap();
            let now = step["Now"].as_i64().unwrap();
            let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                globals: step["BeforeWorld"].clone(),
                account: account.clone(),
                characters: serde_json::from_value(step["SourceOwnerRoster"].clone()).unwrap(),
            };
            let mut cache = AdventureSession::from_snapshot(&snapshot, before.id, now).unwrap();
            cache.owner = step["AdventureBefore"]["AdventureOwner"]
                .as_u64()
                .unwrap()
                .try_into()
                .unwrap();
            cache.day = step["AdventureBefore"]["AdventureDay"]
                .as_i64()
                .unwrap()
                .try_into()
                .unwrap();
            cache.progress =
                serde_json::from_value(step["AdventureBefore"]["Adventure"].clone()).unwrap();
            let expected_progress: AdventureProgress =
                serde_json::from_value(step["AdventureAfter"]["Adventure"].clone()).unwrap();
            let expected_packets = step["Frames"]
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
            let mut failures = Vec::new();
            let matched=CombatEntropy::legal_outcomes().any(|entropy| {
                let mut core=plan39(&snapshot,&before,&runtime,true,&body,now,entropy).unwrap();
                let next=NativeAccountSnapshot {revision:0,globals:snapshot.globals.clone(),account:account.clone(),characters:snapshot.characters.iter().map(|r|if r.id==before.id {core.character.clone()}else{r.clone()}).collect()};
                let post=after_tutorial_command(&next,&core.character,&AdventureCommandContext {before:&before,runtime:&core.runtime,cache:&cache,now,guild:(0,0)}).unwrap();
                core.packets.extend(post.packets);
                let packets=core.packets.iter().map(|p|(p.class,p.opcode,p.body.clone())).collect::<Vec<_>>();
                let matched=core.character.state().unwrap()==expected.state().unwrap()
                    && core.runtime==after_runtime && post.globals==step["AfterWorld"]
                    && post.cache.progress==expected_progress && packets==expected_packets;
                if !matched { failures.push(serde_json::json!({"progress":post.cache.progress,"world":post.globals,"packets":packets})); }
                matched
            });
            assert!(
                matched,
                "actual complete dispatcher route={} step={} expected-progress={:?} expected-frames={:?} candidates={:?}",
                chain["Route"], step["Opcode"], expected_progress, expected_packets, failures
            );
            commands += 1;
        }
    }
    assert_eq!(commands, 36);
    println!(
        "NATIVE_TUTORIAL_ADVENTURE_DISPATCH_PASS routes=18 commands=36 dispatcher=full progress=actual challenge=actual random-wear=legal-complete-results"
    );
}
