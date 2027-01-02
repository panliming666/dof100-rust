//! Ordinary solo tutorial dungeon profile assembled from live native records.
use crate::{
    arad_catalog::AradCatalog,
    entry_actor::{ActorContext, dungeon_detailed_actor, dungeon_scene_actor},
    entry_static::{TownLiteral, town86_body},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};

fn packet(opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body: body.into(),
        compressed: false,
    }
}

pub fn profile(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    now: i64,
    dungeon: u32,
    mut permission: Vec<u8>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let target = permission.get_mut(2..6).ok_or(StoreError::InvalidRecord)?;
    target.copy_from_slice(&dungeon.to_le_bytes());
    let mut out = vec![
        packet(5, permission),
        packet(105, vec![0]),
        packet(2, dungeon_scene_actor(row, context, now)?),
        packet(13, TownLiteral::ItemHead13.body()),
        packet(1437, TownLiteral::N1437.body()),
        packet(13, crate::pet_moves::existing_jades(&row.state()?)?),
        packet(2, dungeon_detailed_actor(row, context, now)?),
        packet(13, crate::inventory::main_bag_body(snapshot, row, now)?),
        packet(13, vec![7, 0, 0]),
        packet(13, vec![31, 0, 0]),
        packet(13, crate::medal_rune::medal_inventory(row)?),
        packet(13, crate::medal_rune::talisman_inventory(row)?),
    ];
    for body in crate::medal_rune::worn_updates(row)? {
        out.push(packet(14, body));
    }
    out.push(packet(13, crate::compass_display::body(&row.state()?)?));
    out.push(packet(205, crate::expert_machine::details(&row.state()?)?));
    for literal in [
        TownLiteral::Dungeon537Part0,
        TownLiteral::Dungeon537Part1,
        TownLiteral::Dungeon537Part2,
        TownLiteral::Dungeon537Part3,
    ] {
        out.push(packet(literal.opcode(), literal.body()));
    }
    out.push(packet(1947, vec![0; 3]));
    out.push(packet(
        14,
        include_bytes!("../resources/native-entry/ItemUpdate14A.bin").to_vec(),
    ));
    out.push(packet(
        14,
        include_bytes!("../resources/native-entry/ItemUpdate14B.bin").to_vec(),
    ));
    out.push(packet(1617, TownLiteral::N1617.body()));
    out.push(packet(86, town86_body(row.id)));
    out.push(packet(251, TownLiteral::N251.body()));
    for skin in crate::skins::skin_packets_for(
        row,
        AradCatalog::pinned()?,
        crate::skins::read_emotes(&snapshot.globals, &row.account_id).as_ref(),
        0..=4,
        now,
    )? {
        out.push(packet(skin.opcode, skin.body));
    }
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    for packet in &mut out {
        craft.project_packet(packet.class, packet.opcode, &mut packet.body)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::{Value, json};

    fn existing_profile(expert: Option<Value>) -> Result<Vec<EntryPacket>, StoreError> {
        // Read-only unit fixture, not character creation or profession
        // qualification. Profession records below are exact old source
        // machine fixtures already verified by the normal read path.
        let mut state = json!({"equipment": [], "inventory": [], "skills": [], "gold": 0});
        if let Some(expert) = expert {
            state["expert_job"] = expert;
        }
        fixture_profile(state, 80)
    }

    fn fixture_profile(mut state: Value, level: u8) -> Result<Vec<EntryPacket>, StoreError> {
        // The original ordinary job-zero initial career contains actual
        // starter skills. The existing skin reader rejects an empty malformed
        // skill archive. Reuse the same pure source shape as role creation.
        let starter = dof100_domain::native_initial_career::initial_career(0, 0).unwrap();
        state["skills"] = json!(
            starter
                .skills()
                .iter()
                .map(|s| json!([s.id, s.rank, s.slot]))
                .collect::<Vec<_>>()
        );
        let row = CharacterRecord {
            id: 1,
            account_id: "profile_fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        // Ordinary account inventory projection requires its already initialized
        // fixed-material ledger. Reuse the existing normal zero-count fixture
        // shape; no item or qualification is granted.
        let globals = json!({"AccountFixedMaterials":{
            "profile_fixture":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
        }});
        let snapshot = NativeAccountSnapshot {
            revision: 2,
            globals: globals.clone(),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        let original = row.clone();
        let facts = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: 1,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let out = profile(&snapshot, &row, &facts, 1_700_000_000, 3, vec![0; 6]);
        assert_eq!(row, original);
        assert_eq!(snapshot.characters, vec![original]);
        assert_eq!(snapshot.globals, globals);
        assert_eq!(snapshot.revision, 2);
        out
    }

    #[test]
    fn ordinary_profile_reads_the_existing_expert_job_like_town() {
        let mut enchanter = vec![1, 1, 2];
        enchanter.extend(10015129_u32.to_le_bytes());
        enchanter.extend(10015130_u32.to_le_bytes());
        enchanter.push(0);
        enchanter.extend(6_u32.to_le_bytes());
        enchanter.extend(100_u32.to_le_bytes());
        let mut disassembler = vec![0, 3];
        disassembler.extend(7_u32.to_le_bytes());
        disassembler.extend(100_u32.to_le_bytes());

        for (existing, expected) in [
            (None, vec![0, 0]),
            (
                Some(json!({"id": 3, "exp": 700, "level": 8, "durability": 100,
                    "machine_level": 7, "giveups": 0, "recipes": []})),
                disassembler,
            ),
            (
                Some(json!({"id": 1, "exp": 500, "level": 6, "durability": 100,
                    "machine_level": 6, "giveups": 1, "recipes": [10015130, 10015129]})),
                enchanter,
            ),
            (Some(json!({"id": 0, "giveups": 2})), vec![2, 0]),
        ] {
            let packets = existing_profile(existing.clone()).unwrap();
            let positions = packets
                .iter()
                .enumerate()
                .filter(|(_, p)| p.class == 0 && p.opcode == 205)
                .collect::<Vec<_>>();
            assert_eq!(positions.len(), 1);
            let (position, detail) = positions[0];
            assert_eq!(detail.body, expected);
            let state = match existing {
                Some(v) => json!({"expert_job": v}),
                None => json!({}),
            };
            assert_eq!(detail.body, crate::expert_machine::details(&state).unwrap());
            assert!(!detail.compressed);
            assert_eq!(
                (packets[position - 1].opcode, packets[position + 1].opcode),
                (13, 537)
            );
        }
        // Preserve the existing production detail parser's malformed-state
        // decision instead of treating unknown profession records as empty.
        assert!(existing_profile(Some(json!({"id": 5}))).is_err());
    }
    #[test]
    #[ignore = "requires the actual fixed-source pure ordinary profession digest"]
    fn actual_source_existing_profession_display_matrix() {
        use sha2::{Digest, Sha256};
        let expected = std::env::var("CSHARP_EXPERT_DISPLAY_SHA256").unwrap();
        assert!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()));
        let values = [
            None,
            Some(Value::Null),
            Some(json!({"id":0,"giveups":2})),
            Some(
                json!({"id":1,"exp":500,"level":6,"machine_level":6,"durability":100,
                "giveups":1,"recipes":[10015129]}),
            ),
            Some(json!({"id":2,"exp":500,"level":6,"giveups":1,"recipes":[2600149]})),
            Some(
                json!({"id":3,"exp":700,"level":8,"machine_level":7,"durability":100,"giveups":0}),
            ),
            Some(json!({"id":4,"exp":500,"level":6,"giveups":0,"recipes":[2600083]})),
        ];
        let mut digest = Sha256::new();
        for (index, value) in values.into_iter().enumerate() {
            let state = match value.clone() {
                Some(v) => json!({"expert_job": v}),
                None => json!({}),
            };
            let original = state.clone();
            let projected = crate::expert_machine::details(&state).unwrap();
            let packets = existing_profile(value).unwrap();
            let views = packets
                .iter()
                .filter(|p| p.class == 0 && p.opcode == 205)
                .collect::<Vec<_>>();
            assert_eq!(views.len(), 1);
            assert!(!views[0].compressed && views[0].body == projected);
            assert_eq!(projected[1], index.saturating_sub(2) as u8);
            assert_eq!(state, original);
            digest.update(projected);
        }
        assert_eq!(format!("{:x}", digest.finalize()), expected);
        println!("NATIVE_EXPERT_DISPLAY_PASS cases=7 professions=4 no_state=true");
    }

    #[test]
    fn ordinary_profile_reads_existing_source_known_jade_and_compass_rows() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        // Same format-only inputs as the already-validated existing readers.
        // This is only observation of an input document, not creating or
        // entering any item, Miang mode, or acquisition path.
        fn existing(slot: u16, item: u32) -> Value {
            let mut raw = vec![0u8; 153];
            raw[2..6].copy_from_slice(&item.to_le_bytes());
            raw[140] = 41;
            json!({"Slot":slot, "ItemId":item, "Raw":STANDARD.encode(raw)})
        }
        let mut state = json!({"equipment": [], "inventory": [], "skills": [], "gold": 0});
        let empty = fixture_profile(state.clone(), 100).unwrap();
        let positions = |packets: &[EntryPacket], list: u8| {
            packets
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    (p.class == 0 && p.opcode == 13 && p.body.first() == Some(&list)).then_some(i)
                })
                .collect::<Vec<_>>()
        };
        for list in [47, 48] {
            let found = positions(&empty, list);
            assert_eq!(found.len(), 1);
            assert_eq!(empty[found[0]].body, [list, 0, 0]);
        }
        state["jade_inventory"] = json!([existing(3, 400410000)]);
        state["miang_compasses"] = json!([existing(97, 490015175), existing(1, 490015177)]);
        let actual = fixture_profile(state.clone(), 100).unwrap();
        assert_eq!(empty.len(), actual.len());
        for (a, b) in empty.iter().zip(&actual) {
            assert_eq!(
                (a.class, a.opcode, a.compressed),
                (b.class, b.opcode, b.compressed)
            );
        }
        for (list, expected) in [
            (47, crate::pet_moves::existing_jades(&state).unwrap()),
            (48, crate::compass_display::body(&state).unwrap()),
        ] {
            let found = positions(&actual, list);
            assert_eq!(found, positions(&empty, list));
            assert_eq!(actual[found[0]].body, expected);
        }
        // Retain each existing reader's fail-closed rules.
        for field in ["jade_inventory", "miang_compasses"] {
            let mut invalid = state.clone();
            invalid[field] = json!([existing(1, 1)]);
            assert!(fixture_profile(invalid, 100).is_err());
        }
        for field in ["jade_inventory", "miang_compasses"] {
            let mut invalid = state.clone();
            invalid[field][0]["Raw"] = json!("bad");
            assert!(fixture_profile(invalid, 100).is_err());
        }
    }
}
