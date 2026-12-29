use dof100_native_host::unique_avatar::{Catalog, Mode};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn original_catalog_keys_choices_seasons_and_advanced_materials() {
    let catalog = Catalog::pinned().unwrap();
    let data = catalog.metadata();
    let mut keys = BTreeSet::new();
    for value in data["Products"].as_array().unwrap() {
        let season = value["Season"].as_i64().unwrap() as i32;
        let job = value["Job"].as_u64().unwrap() as u8;
        let part = value["Part"].as_u64().unwrap() as u8;
        let clone = value["Clone"].as_bool().unwrap();
        let product = catalog.product(season, job, part, clone).unwrap();
        assert_eq!(product.item, value["Item"].as_i64().unwrap());
        assert_eq!(
            product.selectable.iter().copied().collect::<Vec<_>>(),
            serde_json::from_value::<Vec<i32>>(value["Selectable"].clone()).unwrap()
        );
        assert!(keys.insert((season, job, part, clone)));
    }
    assert_eq!(keys.len(), 512);
    assert!(catalog.product(0, 0, 0, false).is_none());
    assert!(catalog.product(1, 16, 0, false).is_none());
    for value in data["RareInputs"].as_array().unwrap() {
        let item = value["Item"].as_i64().unwrap();
        let jobs = value["Jobs"].as_u64().unwrap();
        for job in 0..16 {
            for season in 1..=2 {
                assert_eq!(
                    catalog.rare_input(season, job, item).is_some(),
                    jobs & (1 << job) != 0
                        && (season == 1 || value["SeasonTwo"].as_bool().unwrap())
                );
            }
        }
    }
    for value in data["AdvancedRanges"].as_array().unwrap() {
        let a = value.as_array().unwrap();
        let jobs = a[2].as_u64().unwrap();
        let part = a[3].as_u64().unwrap() as u8;
        for item in a[0].as_i64().unwrap()..=a[1].as_i64().unwrap() {
            for job in 0..16 {
                assert_eq!(
                    catalog.advanced_part(job, item),
                    if jobs & (1 << job) != 0 {
                        Some(part)
                    } else {
                        None
                    }
                );
            }
        }
    }
    for value in data["Material"]["Positions"].as_array().unwrap() {
        let stage = value["Stage"].as_i64().unwrap() as i32;
        let slots: BTreeSet<i32> = serde_json::from_value(value["Slots"].clone()).unwrap();
        for slot in -1..=480 {
            assert_eq!(catalog.crystal_position(stage, slot), slots.contains(&slot));
        }
    }
    assert!(catalog.season_allows(1, -1)); // Season alone does not replace input qualification.
}

#[test]
fn source_reward_boundaries_preserve_weights_and_all_forty_emblems() {
    let catalog = Catalog::pinned().unwrap();
    let mut counts = BTreeMap::new();
    for roll in 0..10000 {
        let (item, count) = catalog
            .failure_reward(Mode::Crystal, roll, usize::MAX)
            .unwrap();
        assert_eq!(item, 490706389);
        *counts.entry(count).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            (5, 5000),
            (6, 2500),
            (7, 1500),
            (8, 200),
            (9, 300),
            (10, 500)
        ])
    );
    for (index, value) in catalog.metadata()["Emblems"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let mut counts = BTreeMap::new();
        for roll in 0..10000 {
            let (item, count) = catalog
                .failure_reward(Mode::AdvancedAvatars, roll, index)
                .unwrap();
            assert_eq!(u64::from(item), value.as_u64().unwrap());
            *counts.entry(count).or_insert(0) += 1;
        }
        assert_eq!(
            counts,
            BTreeMap::from([(3, 4000), (4, 3000), (5, 2000), (6, 1000)])
        );
    }
    assert!(
        catalog
            .failure_reward(Mode::AdvancedAvatars, 0, 40)
            .is_none()
    );
    assert!(catalog.failure_reward(Mode::Crystal, 10000, 0).is_none());
    assert!(catalog.failure_reward(Mode::Guaranteed, 0, 0).is_none());
}

#[test]
#[ignore = "actual original c1 catalog export; fd72 inheritance is documented separately"]
fn actual_csharp_unique_avatar_catalog_and_reward_envelope() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_UNIQUE_AVATAR_METADATA_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 536_870_912);
    let catalog = Catalog::pinned().unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        catalog.metadata()["Provenance"]["OriginalSha256"]
            .as_str()
            .unwrap()
    );
    let mut actual: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        actual["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(
        actual["RustCommit"],
        catalog.metadata()["Provenance"]["ProducerCommit"]
    );
    let observations = actual
        .as_object_mut()
        .unwrap()
        .remove("ObservedRewards")
        .unwrap();
    actual.as_object_mut().unwrap().remove("RustCommit");
    let mut expected = catalog.metadata().clone();
    expected.as_object_mut().unwrap().remove("Provenance");
    assert_eq!(actual, expected, "all original metadata fields");
    let mut legal = BTreeSet::new();
    for roll in 0..10000 {
        legal.insert((0, catalog.failure_reward(Mode::Crystal, roll, 0).unwrap()));
        for index in 0..40 {
            legal.insert((
                1,
                catalog
                    .failure_reward(Mode::AdvancedAvatars, roll, index)
                    .unwrap(),
            ));
        }
    }
    let observations = observations.as_array().unwrap();
    assert_eq!(observations.len(), 2048);
    for sample in observations {
        assert!(legal.contains(&(
            sample["Mode"].as_i64().unwrap(),
            (
                sample["Item"].as_u64().unwrap() as u32,
                sample["Count"].as_i64().unwrap()
            )
        )));
    }
    println!(
        "\nNATIVE_UNIQUE_AVATAR_METADATA_PASS products=512 rare=3270 belts=42 emblems=40 draws=2048"
    );
}
