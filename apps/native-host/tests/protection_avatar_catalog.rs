use dof100_native_host::{
    bag_protection::{self, Plan, Request},
    store::CharacterRecord,
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[test]
#[ignore = "actual fd72 five finite directory CategoryRange only; not an acquisition or asset-flow test"]
fn actual_fd72_protection_five_catalog_categories_no_gaps() {
    let file =
        std::fs::File::open(std::env::var("CSHARP_PROTECTION_FULL_CATEGORIES_JSON").unwrap())
            .unwrap();
    assert!(file.metadata().unwrap().len() < 67_108_864);
    let source: Catalog = serde_json::from_reader(std::io::BufReader::new(file)).unwrap();
    assert_eq!(
        source.source_commit,
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source.schema, 1);
    assert_eq!(source.entries.len(), 192274);
    assert_eq!(
        source
            .directories
            .iter()
            .map(|(key, ids)| (key.as_str(), ids.len()))
            .collect::<BTreeMap<_, _>>(),
        BTreeMap::from([
            ("GiftCatalog.Kinds", 167388),
            ("GiftCatalog.Definitions", 23559),
            ("EnchantCards.Items", 1239),
            ("FatiguePotions.Available", 33),
            ("PremiumContracts.Rules", 55)
        ])
    );
    assert!(
        source
            .entries
            .windows(2)
            .all(|rows| rows[0].item < rows[1].item)
    );
    for entry in source.entries {
        assert!(entry.checks.is_empty(), "this is a category-only proof");
        assert_eq!(
            bag_protection::known_category(entry.item).unwrap(),
            Some((entry.start, entry.end)),
            "original Source category {}",
            entry.item
        );
    }
    assert_eq!(bag_protection::known_category(i64::MAX).unwrap(), None);
    println!(
        "\nNATIVE_PROTECTION_ALL_CATEGORIES_PASS directories=5 items=192274 missing=0 mismatched=0 unknown-unmapped=true category-only=true"
    );
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    schema: u8,
    now_unix: i64,
    directories: BTreeMap<String, Vec<i64>>,
    entries: Vec<Entry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    item: i64,
    start: i32,
    end: i32,
    checks: Vec<[i32; 5]>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Check {
    stage: i32,
    slot: u16,
    allowed: bool,
    position_accepted: bool,
    equipment_accepted: bool,
}

#[test]
#[ignore = "fixed fd72 complete GiftCatalog.Kinds eleven avatar types CategoryRange, AllowedBagPosition and actual PlanProtection"]
fn actual_fd72_protection_avatar_catalog_all_source_boundaries() {
    let file = std::fs::File::open(std::env::var("CSHARP_PROTECTION_AVATAR_CATALOG_JSON").unwrap())
        .unwrap();
    assert!(file.metadata().unwrap().len() < 268_435_456);
    let source: Catalog = serde_json::from_reader(std::io::BufReader::new(file)).unwrap();
    assert_eq!(
        source.source_commit,
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source.schema, 1);
    assert_eq!(source.entries.len(), 131790);
    let production: serde_json::Value = serde_json::from_str(include_str!(
        "../resources/native-entry/protection-avatar-kinds.json"
    ))
    .unwrap();
    let resource_rows: Vec<[i64; 3]> =
        serde_json::from_value(production["Entries"].clone()).unwrap();
    assert_eq!(
        resource_rows,
        source
            .entries
            .iter()
            .map(|entry| [entry.item, i64::from(entry.start), i64::from(entry.end)])
            .collect::<Vec<_>>(),
        "exact finite Source directory identities, without additions"
    );
    assert_eq!(
        source
            .directories
            .iter()
            .map(|(k, v)| (k.as_str(), v.len()))
            .collect::<BTreeMap<_, _>>(),
        BTreeMap::from([
            ("GiftCatalog.Kinds/[aurora avatar]", 943),
            ("GiftCatalog.Kinds/[breast avatar]", 14679),
            ("GiftCatalog.Kinds/[coat avatar]", 16275),
            ("GiftCatalog.Kinds/[face avatar]", 13643),
            ("GiftCatalog.Kinds/[hair avatar]", 14894),
            ("GiftCatalog.Kinds/[hat avatar]", 16944),
            ("GiftCatalog.Kinds/[pants avatar]", 15418),
            ("GiftCatalog.Kinds/[shoes avatar]", 15392),
            ("GiftCatalog.Kinds/[skin avatar]", 7708),
            ("GiftCatalog.Kinds/[waist avatar]", 13865),
            ("GiftCatalog.Kinds/[weapon avatar]", 2029),
        ])
    );
    let mut checks = 0;
    let mut position = 0;
    let mut equipment = 0;
    for entry in &source.entries {
        let range = bag_protection::known_category(entry.item)
            .unwrap()
            .expect("finite Source directory");
        assert_eq!(
            range,
            (entry.start, entry.end),
            "Source category {}",
            entry.item
        );
        for raw in &entry.checks {
            assert!(
                raw[2..].iter().all(|value| matches!(value, 0 | 1)),
                "Source compact boolean columns"
            );
            let check = Check {
                stage: raw[0],
                slot: u16::try_from(raw[1]).unwrap(),
                allowed: raw[2] == 1,
                position_accepted: raw[3] == 1,
                equipment_accepted: raw[4] == 1,
            };
            let state = serde_json::json!({"inventory_expansion_stage":check.stage,"inventory":[[check.slot,entry.item,1]]});
            assert_eq!(
                bag_protection::category_position_open(&state, check.slot, range),
                check.allowed,
                "Source Allowed {} {} {}",
                entry.item,
                check.stage,
                check.slot
            );
            let row:CharacterRecord=serde_json::from_value(serde_json::json!({"Id":1,"AccountId":"catalog_pure","Slot":0,"Name":"View","Level":1,"Job":0,"StateJson":state.to_string()})).unwrap();
            for (opcode, accepted) in [
                (705, check.position_accepted),
                (267, check.equipment_accepted),
            ] {
                let result = bag_protection::plan(
                    &row,
                    Request {
                        opcode,
                        slot: check.slot,
                    },
                    source.now_unix,
                    bag_protection::known_category,
                )
                .unwrap();
                assert!(
                    !matches!(result, Plan::Unmapped(_)),
                    "Source catalog {}",
                    entry.item
                );
                assert_eq!(
                    matches!(result, Plan::Save(_) | Plan::Keep),
                    accepted,
                    "Source Plan {} {} {} {opcode}",
                    entry.item,
                    check.stage,
                    check.slot
                );
            }
            position += usize::from(check.position_accepted);
            equipment += usize::from(check.equipment_accepted);
            checks += 1;
        }
    }
    assert_eq!(checks, 8698060);
    assert_eq!(equipment, 160);
    assert!(position > 0);
    assert_eq!(
        bag_protection::known_category(i64::MAX).unwrap(),
        None,
        "unknown remains unclassified"
    );
    println!(
        "\nNATIVE_PROTECTION_AVATAR_CATALOG_PASS items=131790 allowed=8698060 plan=17396120 unknown-unmapped=true"
    );
}
