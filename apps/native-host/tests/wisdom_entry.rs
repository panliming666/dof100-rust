use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure::NativeAdventureProfile,
    entry_actor::ActorContext,
    ordinary3_entry::Ordinary3Context,
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    wisdom_pillar::{
        RewardPlan,
        entry::{self, CostSettings},
    },
};
use serde_json::Value;

#[test]
#[ignore = "actual fd72 paid C4/C36/C16 Source flow; no SQL/native-host claim"]
fn actual_fd72_wisdom_paid_entry_state_and_complete_packets() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 2);
    let mut frames = 0;
    for family in families {
        let case = family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Name"] == "entry")
            .unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let after: CharacterRecord = serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
        let before = &case["Before"];
        let account: AccountRecord = serde_json::from_value(
            before["Accounts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["Id"] == row.account_id)
                .unwrap()
                .clone(),
        )
        .unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: before["Revision"].as_i64().unwrap(),
            globals: before["Globals"].clone(),
            account,
            characters: serde_json::from_value::<Vec<CharacterRecord>>(
                before["Characters"].clone(),
            )
            .unwrap()
            .into_iter()
            .filter(|r| r.account_id == row.account_id)
            .collect(),
        };
        // These are real source input times recorded at the admitted run, not
        // response bytes used to construct a plan or replace source entropy.
        let ticks = case["RuntimeAfter"]["DungeonEnteredAtTicks"]
            .as_i64()
            .unwrap();
        let now = (ticks - 621_355_968_000_000_000) / 10_000_000;
        let difficulty = family["Difficulty"].as_u64().unwrap() as u8;
        let next = entry::debit(&row, difficulty, now, &CostSettings::default(), 1)
            .unwrap()
            .unwrap();
        assert_eq!(
            next, after,
            "actual original admission candidate and raw source StateJson"
        );
        let input = &case["RuntimeBefore"];
        let runtime = RoomRuntime {
            phase: input["Phase"].as_str().unwrap().into(),
            town: input["Town"].as_u64().unwrap() as u32,
            area: input["Area"].as_u64().unwrap() as u32,
            x: input["X"].as_i64().unwrap() as i32,
            y: input["Y"].as_i64().unwrap() as i32,
            dir: input["Dir"].as_u64().unwrap() as u8,
            ..Default::default()
        };
        let profile = NativeAdventureProfile::from_snapshot(&snapshot, now).unwrap();
        let actor = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let context = Ordinary3Context {
            selected: true,
            current_owner: true,
            now,
            entered_ticks: ticks,
            loopback: true,
            runtime: &runtime,
            actor: &actor,
        };
        // Admission owns its already frozen original random input plan. The
        // reward calculator itself is independently covered by 192 draw traces.
        let reward: RewardPlan =
            serde_json::from_value(case["RuntimeAfter"]["WisdomRewardPlan"].clone()).unwrap();
        let plan = entry::after_commit(
            &snapshot,
            &row,
            &next,
            &context,
            difficulty,
            case["RuntimeAfter"]["WisdomBossMap"].as_u64().unwrap() as u32,
            reward,
        )
        .unwrap();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(plan.packets.len(), expected.len());
        for (i, (packet, raw)) in plan.packets.iter().zip(expected).enumerate() {
            let raw = STANDARD.decode(raw.as_str().unwrap()).unwrap();
            assert_eq!(
                (packet.class, packet.opcode),
                (raw[0], u16::from_le_bytes(raw[1..3].try_into().unwrap())),
                "frame order index={i}"
            );
            assert_eq!(
                packet.body,
                raw[16..],
                "entire original packet body index={i} op={}",
                packet.opcode
            );
            frames += 1;
        }
        assert_eq!(plan.runtime.map_id, 100000221);
        assert_eq!(plan.runtime.phase, "DungeonSelect");
        assert_eq!(plan.runtime.pending_room, Some([0, 0, 100000221]));
        assert!(
            !plan.runtime.wisdom.as_ref().unwrap().pillar_initialized,
            "entry N1774 does not initialize the boss-room pillar"
        );
        assert!(!plan.runtime.wisdom.as_ref().unwrap().loot_granted);
        assert!(
            !plan.runtime.material_run_paid,
            "Core does not run the Dispatch fatigue tail"
        );
        let mut post = plan.runtime.clone();
        entry::after_dispatch_fatigue(&mut post, &row, &next, now).unwrap();
        assert_eq!(
            post.material_run_paid,
            case["RuntimeAfter"]["MaterialRunPaid"].as_bool().unwrap()
        );
        assert_eq!(
            i64::from(post.pet_fatigue_paid),
            case["RuntimeAfter"]["PetFatiguePaid"].as_i64().unwrap()
        );
    }
    assert_eq!(frames, 86);
    println!("NATIVE_FD72_WISDOM_ENTRY_PASS families=2 frames=86 source-candidate=true host=false");
}
