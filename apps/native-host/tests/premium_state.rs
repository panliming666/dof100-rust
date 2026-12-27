use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    premium_reconcile::{ReconcileCatalog, reconcile_growth},
    premium_state::{PcClaimView, PremiumView, premium_list},
    skills::{NativeTpCatalog, skill19_body},
    store::CharacterRecord,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
fn word(hash: &mut Sha256, value: i32) {
    hash.update(value.to_le_bytes());
}
fn vector(hash: &mut Sha256, values: &[i32]) {
    word(hash, values.len() as i32);
    for &value in values {
        word(hash, value);
    }
}
fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|v| format!("{v:02x}")).collect()
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

#[test]
#[ignore = "requires pinned C# premium publisher, skill planner and metadata; GitHub Actions only"]
fn actual_csharp_premium_state_and_skill_reconcile() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["PremiumState"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let mut refund = 0;
    let mut cascade = 0;
    let mut all_types = false;
    for case in cases {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let premium = PremiumView::read(&case["Globals"], &input.account_id).unwrap();
        let pc = PcClaimView::read(&case["Globals"], &input.account_id, now).unwrap();
        assert_eq!(
            serde_json::to_value(&premium.expirations).unwrap(),
            case["Expirations"],
            "original owned contracts {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&pc.receipt).unwrap(),
            case["Receipt"],
            "original current PC day {}",
            case["Name"]
        );
        assert_eq!(
            case["Globals"], case["AfterGlobals"],
            "read/display never changes saved claims or deadlines"
        );
        let planned = reconcile_growth(&input, &premium, now).unwrap();
        assert_eq!(
            planned.state().unwrap(),
            row.state().unwrap(),
            "complete original selection skill plan {}",
            case["Name"]
        );
        let packets = premium.packets(now, Some(128), false).unwrap();
        let mut actual = packets
            .into_iter()
            .map(|p| (p.opcode, p.body))
            .collect::<Vec<_>>();
        let (login, rental) = pc.flags(Some(row.id), true, true);
        actual.push((1505, login.to_vec()));
        actual.push((1627, rental.to_vec()));
        actual.push((1740, vec![1]));
        let expected = case["Packets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p["Opcode"].as_u64().unwrap() as u16, bytes(&p["Body"])))
            .collect::<Vec<_>>();
        assert_eq!(
            actual, expected,
            "actual complete premium/claim publisher {}",
            case["Name"]
        );
        assert_eq!(
            skill19_body(
                &row,
                NativeTpCatalog::pinned().unwrap(),
                premium.skill_contract(now)
            )
            .unwrap(),
            bytes(&case["Skill19"]),
            "contract-aware SP/TP/skills {}",
            case["Name"]
        );
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: premium.skill_contract(now),
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        for (key, body) in [
            ("Scene", scene_actor(&row, &context, now).unwrap()),
            (
                "Selected",
                detailed_actor(&row, &context, false, now).unwrap(),
            ),
            ("Town", detailed_actor(&row, &context, true, now).unwrap()),
        ] {
            assert_eq!(
                body,
                bytes(&case[key]),
                "original contract-aware actor {} {key}",
                case["Name"]
            );
        }
        if input.state().unwrap()["sp_spent"].as_i64().unwrap_or(0)
            > row.state().unwrap()["sp_spent"].as_i64().unwrap_or(0)
        {
            refund += 1;
        }
        if case["Variant"].as_i64() == Some(9) {
            let dependent = case["Scenario"]["Dependent"].as_i64().unwrap();
            let before = input.state().unwrap()["skills"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r[0].as_i64() == Some(dependent))
                .map_or(0, |r| r[1].as_i64().unwrap());
            let after = row.state().unwrap()["skills"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r[0].as_i64() == Some(dependent))
                .map_or(0, |r| r[1].as_i64().unwrap());
            assert!(after < before, "real dependent rank was returned");
            cascade += 1;
        }
        if case["Variant"].as_i64() == Some(15) {
            assert_eq!(expected[0].1[0], 252);
            assert_eq!(expected.iter().filter(|p| p.0 == 66).count(), 251);
            all_types = true;
        }
    }
    assert!(refund >= 3);
    assert_eq!(cascade, 1);
    assert!(all_types);
    let receipts = data["ReceiptCases"].as_array().unwrap();
    assert_eq!(receipts.len(), 48);
    for case in receipts {
        let pc = PcClaimView::read(
            &case["Globals"],
            case["Owner"].as_str().unwrap(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(serde_json::to_value(pc.receipt).unwrap(), case["Receipt"]);
    }
    let flags = data["FlagCases"].as_array().unwrap();
    assert_eq!(flags.len(), 576);
    for case in flags {
        let pc = PcClaimView::read(
            &case["Globals"],
            case["Owner"].as_str().unwrap(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        let selected = case["Selected"].as_u64().map(|v| v as u16);
        let (login, rental) = pc.flags(
            selected,
            case["HasRewardGrade"].as_bool().unwrap(),
            case["Epic"].as_bool().unwrap(),
        );
        assert_eq!(login.to_vec(), bytes(&case["Login"]));
        assert_eq!(rental.to_vec(), bytes(&case["Rental"]));
    }
    for case in data["BodyCases"].as_array().unwrap() {
        let entries = case["Entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["Type"].as_u64().unwrap() as u8,
                    e["Remaining"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let actual = premium_list(&entries);
        assert_eq!(actual.is_err(), case["Rejected"].as_bool().unwrap());
        if let Ok(body) = actual {
            assert_eq!(body, bytes(&case["Body"]));
        }
    }
    for case in data["ParseCases"].as_array().unwrap() {
        let actual = PremiumView::read(&case["Globals"], case["Owner"].as_str().unwrap());
        assert_eq!(
            actual.is_err(),
            case["Rejected"].as_bool().unwrap(),
            "original byte/long saved-contract parser {}",
            case["Globals"]
        );
        if let Ok(value) = actual {
            assert_eq!(
                serde_json::to_value(value.expirations).unwrap(),
                case["Expirations"]
            );
        }
    }

    println!(
        "NATIVE_PREMIUM_STATE_CSHARP_PASS profiles=16 receipts=48 flags=576 parsers=13 types=all-byte refunds={refund} cascade=actual reconcile=complete claims=isolated"
    );
}

#[test]
#[ignore = "requires pinned C# complete skill metadata; GitHub Actions only"]
fn actual_csharp_premium_reconcile_metadata() {
    let path =
        std::env::var("CSHARP_ENTRY_METADATA_JSON").expect("actual skill metadata bootstrap");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let metadata: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let metadata = &metadata["Premium"];
    assert_eq!(
        ReconcileCatalog::metadata().unwrap(),
        metadata["Production"]
    );
    let catalog = ReconcileCatalog::pinned().unwrap();
    let definitions = metadata["DefinitionChecks"].as_array().unwrap();
    assert_eq!(definitions.len(), 4096);
    for case in definitions {
        let job = case["Job"].as_u64().unwrap() as u8;
        let grow = case["Grow"].as_u64().unwrap() as u8;
        let mut hash = Sha256::new();
        word(&mut hash, i32::from(job));
        hash.update([grow]);
        for &id in &catalog.skill_ids[&job] {
            word(&mut hash, i32::from(id));
            let def = catalog.definition(job, i32::from(id), grow);
            hash.update([u8::from(def.is_some())]);
            if let Some(def) = def {
                vector(&mut hash, &def.costs);
                word(&mut hash, def.required_level);
                word(&mut hash, def.interval);
                word(&mut hash, def.grow_max0);
                vector(&mut hash, &def.prereq);
                hash.update([u8::from(def.uses_tp), u8::from(def.active)]);
            }
        }
        assert_eq!(
            hex(hash),
            case["Sha256"].as_str().unwrap(),
            "all actual resolved skills job{job} grow{grow}"
        );
    }
    let initial = metadata["InitialChecks"].as_array().unwrap();
    assert_eq!(initial.len(), 385);
    for case in initial {
        let job = case["Job"].as_u64().unwrap() as u8;
        let grow = case["Grow"].as_u64().unwrap() as u8;
        let mut hash = Sha256::new();
        word(&mut hash, i32::from(job));
        hash.update([grow]);
        for level in 1..=100 {
            word(&mut hash, level);
            let rows = catalog.initial(job, grow, level).unwrap();
            word(&mut hash, rows.len() as i32);
            for row in rows {
                for value in [row.id, row.rank, row.slot] {
                    word(&mut hash, value);
                }
            }
        }
        assert_eq!(
            hex(hash),
            case["Sha256"].as_str().unwrap(),
            "actual ordered initial floors/slots job{job} grow{grow}"
        );
    }
    println!("NATIVE_PREMIUM_METADATA_CSHARP_PASS definitions=4096 initial=385 source=actual");
}
