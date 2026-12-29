include!("protection_authority.rs");
use dof100_native_host::{
    adventure::NativeAdventureProfile, entry_actor::ActorContext, growth_equip_ticket,
    quests::QuestEnvironment, town_entry::EntryPacket,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read};

fn ticket_host_source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 34);
    source
}
fn ticket_frames(actual: &[EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        let raw = decode(expected);
        assert_eq!(actual.class, raw[0], "frame={index}");
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes([raw[1], raw[2]]),
            "frame={index}"
        );
        assert_eq!(actual.compressed, raw[15] == 1);
        if actual.compressed {
            let inflate = |body: &[u8]| {
                let mut reader = flate2::read::ZlibDecoder::new(body);
                let mut out = Vec::new();
                reader
                    .by_ref()
                    .take(1_048_577)
                    .read_to_end(&mut out)
                    .unwrap();
                assert!(out.len() < 1_048_577);
                assert_eq!(reader.total_in() as usize, body.len());
                out
            };
            assert_eq!(inflate(&actual.body), inflate(&raw[16..]), "frame={index}");
        } else {
            assert_eq!(actual.body, &raw[16..], "frame={index}");
        }
    }
}
#[test]
#[ignore = "original HTTP/C4/C44/C507, atomic physical saves and exact complete projection"]
fn actual_fd72_equipment_slot_ticket_sql_and_projection() {
    let source = ticket_host_source();
    let (store, mut sql) = database("RUST_GROWTH_EQUIP_DATABASE", "dnf100_growth_equip_rust_");
    let mut total = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        eprintln!("GROWTH_EQUIP_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let before = row(&case["SelectedBefore"]);
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let (mut roster, mut authority) = authority_cache(&snapshot);
        check_cache(&roster, &authority, &case["CacheBefore"]);
        let now = case["NowMillis"].as_i64().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let context = growth_equip_ticket::Context {
            current_owner: true,
            phase: "Town",
            now_millis: now,
            last_use_millis: Some(case["LastBefore"].as_i64().unwrap()),
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
            battle_pass_open: false,
        };
        let outcome = growth_equip_ticket::execute(
            &store,
            Some(&before),
            opcode,
            &decode(&case["Body"]),
            &context,
        )
        .unwrap()
        .unwrap();
        let saved = outcome.prepared.as_ref().unwrap();
        assert!(outcome.used);
        assert!(
            (now..=case["EndMillis"].as_i64().unwrap())
                .contains(&case["LastAfter"].as_i64().unwrap())
        );
        check_physical(&mut sql, &case["After"]);
        same_row(outcome.selected.as_ref().unwrap(), &row(&case["Selected"]));
        let after = saved.snapshot.clone();
        let selected = outcome.selected.as_ref().unwrap().clone();
        *roster.iter_mut().find(|row| row.id == selected.id).unwrap() = saved.character.clone();
        authority.insert(
            selected.id,
            RequestedRoster::from_physical(&after, &saved.character).unwrap(),
        );
        check_cache(&roster, &authority, &case["CacheAfter"]);
        let adventure = NativeAdventureProfile::from_snapshot(&after, now / 1000).unwrap();
        let actor = || ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &adventure.name,
            adventure_level: adventure.level,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let visible = BTreeSet::new();
        let environment = QuestEnvironment {
            visible_events: &visible,
            sanctuary_week: -1,
        };
        let mut frames = Vec::new();
        assert!(
            growth_equip_ticket::publish(
                outcome,
                |_, _, _| Ok(actor()),
                &environment,
                || Ok(now / 1000),
                |frame| {
                    frames.push(frame);
                    Ok(())
                }
            )
            .unwrap()
        );
        ticket_frames(&frames, &case["Frames"]);
        total += frames.len();
        check_physical(&mut sql, &case["After"]);
        let repeat_context = growth_equip_ticket::Context {
            last_use_millis: Some(now),
            ..context
        };
        let repeated = growth_equip_ticket::execute(
            &store,
            Some(&selected),
            opcode,
            &decode(&case["Body"]),
            &repeat_context,
        )
        .unwrap()
        .unwrap();
        assert!(repeated.prepared.is_none());
        assert!(repeated.selected.is_none());
        assert!(!repeated.used);
        let mut repeat_frames = Vec::new();
        assert!(
            !growth_equip_ticket::publish(
                repeated,
                |_, _, _| Ok(actor()),
                &environment,
                || Ok(now / 1000),
                |frame| {
                    repeat_frames.push(frame);
                    Ok(())
                }
            )
            .unwrap()
        );
        ticket_frames(&repeat_frames, &case["RepeatFrames"]);
        check_physical(&mut sql, &case["AfterRepeat"]);
    }
    assert_eq!(total, 340);
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_TICKET_SQL_PASS rules=17 saves=34 frames=340 repeats=34 raw-state=true"
    );
}
