//! Static fixed-source directory integrity only. No character, entry,
//! gameplay event, eligibility, or reward is created by these tests.
use serde_json::{Value, json};
use std::collections::BTreeSet;

const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";

#[test]
fn sky_castle_ordinary_directory_retains_distinct_base_and_story_layouts() {
    let directory: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/ordinary-source-directory.json"
    ))
    .unwrap();
    assert_eq!(directory["Schema"], 1);
    assert_eq!(directory["SourceCommit"], SOURCE);

    let rows = directory["Entries"].as_array().unwrap();
    let by_dungeon = |id| {
        let mut matching = rows.iter().filter(|row| row["Dungeon"] == id);
        let row = matching.next().unwrap();
        assert!(matching.next().is_none());
        row
    };
    let normal = by_dungeon(10);
    let story = by_dungeon(11);

    for key in [
        "Special",
        "Tutorial",
        "FreeEntry",
        "NoCombatExp",
        "NoResultCard",
    ] {
        assert_eq!(normal[key], false);
    }
    assert_eq!(normal["StoryLayoutAuthority"], true);
    assert_eq!(normal["ExperienceLevel"], 20);
    assert_eq!(normal["ClearExperience"].as_array().unwrap().len(), 5);
    let cells = normal["BaseCells"].as_array().unwrap();
    assert_eq!(cells.len(), 8);
    for key in ["Id", "Index", "ResolvedMap"] {
        assert_eq!(
            cells
                .iter()
                .map(|cell| cell[key].as_u64().unwrap())
                .collect::<BTreeSet<_>>()
                .len(),
            cells.len()
        );
    }
    assert!(cells.iter().all(|cell| cell["KnownCoordinates"] == true));
    assert_eq!(cells.iter().filter(|cell| cell["Boss"] == true).count(), 1);
    assert_eq!(
        cells
            .iter()
            .filter(|cell| cell["ResolvedMap"] == normal["FirstMap"])
            .count(),
        1
    );

    // The ordinary base is not the secondary quest layout or the two
    // separate story layouts of dungeon 11.
    let normal_layouts = normal["Layouts"].as_array().unwrap();
    assert_eq!(normal_layouts.len(), 1);
    assert_eq!(normal_layouts[0]["Quest"], 7984);
    assert_eq!(normal_layouts[0]["Secondary"], true);
    let story_layouts = story["Layouts"].as_array().unwrap();
    assert_eq!(story_layouts.len(), 2);
    assert_eq!(
        story_layouts
            .iter()
            .map(|layout| layout["Quest"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![3163, 3164]
    );
    assert!(
        story_layouts
            .iter()
            .all(|layout| layout["Secondary"] == false)
    );

    let mut gates = directory["Gates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|gate| gate["Town"] == 40 && gate["Area"] == 7);
    assert_eq!(
        gates.next().unwrap()["Gate"],
        json!({"Id":185,"Level":17,"Finished":3161,"Alternative":0})
    );
    assert!(gates.next().is_none());
}

#[test]
fn sky_castle_source_predecessors_are_ordinary_character_quests() {
    let catalog: Value =
        serde_json::from_str(include_str!("../resources/native-entry/quest-catalog.json")).unwrap();
    assert_eq!(catalog["Schema"], 1);
    assert_eq!(catalog["Commit"], SOURCE);
    let rows = catalog["Rows"].as_array().unwrap();
    for id in 3160..=3167 {
        let mut matching = rows.iter().filter(|row| row["Id"] == id);
        let row = matching.next().unwrap();
        assert!(matching.next().is_none());
        assert_eq!(row["Previous"], json!([id - 1]));
        assert_eq!(row["Min"], 17);
        assert_eq!(row["Job"], "`[all]`");
        assert_eq!(row["Grade"], "`[epic]`");
        assert_eq!(row["Event"], 0);
        assert_eq!(row["EventOnly"], false);
        assert_eq!(row["AccountWide"], false);
        assert_eq!(row["OnAccept"], false);
    }
}
