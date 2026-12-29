//! The same c1 production projection, isolated from SQL/session registration.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    skill_switch_projection::{self, SwitchLoadout, SwitchPart},
    store, town_entry,
};
use serde_json::Value;
#[path = "../src/skill_switch_c1.rs"]
mod projection;

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn view(value: &Value) -> SwitchLoadout {
    SwitchLoadout {
        skill: value["Skill"].as_u64().unwrap() as u16,
        parts: serde_json::from_value::<Vec<SwitchPart>>(value["Parts"].clone()).unwrap(),
    }
}
fn original_delta(previous: &SwitchLoadout, next: &SwitchLoadout, original: &Value) {
    let packets = projection::change_packets(previous, next).unwrap();
    let body = decode(original);
    if body[0] == 0 {
        assert!(packets.is_empty());
    } else {
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].opcode, 1360);
        assert_eq!(packets[0].body, body);
    }
}

#[test]
#[ignore = "original c1 SwitchPacket metadata only; no MySQL or socket"]
fn actual_csharp_c1_switch_pure_serialization() {
    let raw = std::fs::read(std::env::var("CSHARP_SWITCH_C1_PURE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 1_048_576);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Pure"], true);
    assert!(source.get("Steps").is_none() && source.get("Faults").is_none());
    let cases = source["Full"].as_array().unwrap();
    assert_eq!(cases.len(), 43);
    for case in cases {
        let active = view(&case["View"]);
        let body = projection::full_switch_body(&active, false);
        assert_eq!(body, decode(&case["Body"]));
        assert_eq!(body.len(), 193);
        assert_eq!(body[2], 38);
        for (target, selector) in body[3..].chunks_exact(5).enumerate() {
            assert_eq!(usize::from(selector[1]), target);
        }
        let packets = projection::inventory_packets(&active);
        assert_eq!(packets.len(), if active.skill == 0 { 1 } else { 2 });
        assert!(
            packets
                .iter()
                .all(|p| p.class == 0 && p.opcode == 1361 && !p.compressed)
        );
        assert_eq!(packets.last().unwrap().body, body);
        if active.skill != 0 {
            assert_eq!(packets[0].body, decode(&case["ClearBody"]));
        }
        let old = skill_switch_projection::inventory_body(&active).unwrap();
        let upgraded = projection::upgrade_legacy_packet(town_entry::EntryPacket {
            class: 0,
            opcode: 1361,
            body: old,
            compressed: false,
        })
        .unwrap();
        assert_eq!(upgraded.len(), packets.len());
        for (actual, expected) in upgraded.iter().zip(&packets) {
            assert_eq!(actual.body, expected.body);
        }
        for packet in packets {
            let expected = packet.body.clone();
            let projected = projection::projected_packet(packet).unwrap();
            assert_eq!(projected.body, expected);
        }
        let empty = SwitchLoadout {
            skill: active.skill,
            parts: vec![],
        };
        original_delta(&empty, &active, &case["DeltaFromEmpty"]);
        original_delta(&active, &empty, &case["DeltaToEmpty"]);
        let different = SwitchLoadout {
            skill: if active.skill == 0 { 38 } else { 0 },
            parts: vec![],
        };
        let changed = projection::change_packets(&different, &active).unwrap();
        assert_eq!(changed.last().unwrap().body, body);
    }
    println!(
        "\nNATIVE_SWITCH_C1_PURE_PASS full=43 targets=38 legacy-upgrade=true original-deltas=true mysql=false tcp=false"
    );
}

#[test]
#[ignore = "original c1 dense SwitchPacket and saved-reader bounds; no MySQL"]
fn actual_csharp_c1_dense38_producer_boundaries() {
    let bytes = std::fs::read(std::env::var("CSHARP_SWITCH_C1_DENSE_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 1_048_576);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Pure"], true);
    let cases = source["Dense"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let view = view(&case["View"]);
        assert_eq!(view.parts.len(), 38);
        let old = skill_switch_projection::inventory_body(&view).unwrap();
        // Same bytes, distinct producer contracts: legacy needs replay reset;
        // an explicit c1 frame has already been placed in its source sequence.
        assert_eq!(old, decode(&case["Body"]));
        assert_eq!(old.len(), 193);
        let upgraded = projection::upgrade_legacy_packet(town_entry::EntryPacket {
            class: 0,
            opcode: 1361,
            body: old.clone(),
            compressed: false,
        })
        .unwrap();
        assert_eq!(upgraded.len(), if view.skill == 0 { 1 } else { 2 });
        assert_eq!(upgraded.last().unwrap().body, old);
        if view.skill != 0 {
            assert_eq!(upgraded[0].body, decode(&case["ClearBody"]));
        }
        let projected = projection::projected_packet(town_entry::EntryPacket {
            class: 0,
            opcode: 1361,
            body: old.clone(),
            compressed: false,
        })
        .unwrap();
        assert_eq!(projected.body, old);
        assert_eq!(case["ReadAccepted"], false);
        let row: store::CharacterRecord = serde_json::from_value(case["Role"].clone()).unwrap();
        assert_eq!(
            skill_switch_projection::active_switch(&row, 0, false).unwrap(),
            SwitchLoadout::default()
        );
    }
    println!(
        "\nNATIVE_SWITCH_C1_DENSE_PURE_PASS cases=2 explicit-producer=true saved-max=25 active38=false"
    );
}
