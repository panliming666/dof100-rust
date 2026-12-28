//! Local source-alignment preflight. No store, activity or game transport.
use dof100_native_host::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment},
    store::CharacterRecord,
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn row(accepted: &[u32]) -> CharacterRecord {
    CharacterRecord {
        id: 1,
        account_id: "synthetic".into(),
        slot: 0,
        favorite_slot: 0,
        name: "Local".into(),
        level: 1,
        job: 0,
        state_json: json!({
            "level": 1,
            "grow_type": 0,
            "accepted_quests": accepted,
            "completed_quests": []
        })
        .to_string(),
        other: BTreeMap::new(),
    }
}

#[test]
fn ordinary_quest_pure_preflight() {
    let quests = NativeQuestCatalog::pinned().unwrap();
    let progress = NativeQuestProgressCatalog::pinned().unwrap();
    let events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    let empty = row(&[]);
    let before = empty.state_json.clone();
    let available = quests.available(&empty, &environment).unwrap();
    let now = 1_800_000_000;
    let remaining = |row: &CharacterRecord, id| {
        NativeQuestProgressView::new(row, quests, progress, now)
            .unwrap()
            .remaining(id)
            .unwrap()
    };
    let mut ordinary = 0;
    for id in 3105..=3112 {
        assert!(available.contains(&id), "ordinary source offer");
        assert_eq!(remaining(&empty, id), 1, "unaccepted objective");
        // This is only a temporary read-only view of an offered task.
        let accepted = row(&[id]);
        let raw = accepted.state_json.clone();
        assert_eq!(quests.effective_accepted(&accepted, false).unwrap(), [id]);
        assert_eq!(remaining(&accepted, id), 0, "accepted objective");
        assert!(quests.effective_completed(&accepted).unwrap().is_empty());
        assert_eq!(accepted.state_json, raw);
        ordinary += 1;
    }
    let mut blocked = 0;
    for id in [4873, 3182] {
        assert!(!available.contains(&id), "missing prerequisite");
        assert!(remaining(&empty, id) > 0, "blocked objective");
        blocked += 1;
    }
    assert!(quests.effective_completed(&empty).unwrap().is_empty());
    assert_eq!(empty.state_json, before);
    println!(
        "NATIVE_QUEST_PURE_PREFLIGHT_PASS ordinary={ordinary} blocked={blocked} read-only=true no-db=true"
    );
}
