//! Original fixed awakening title claims. The positive stage is produced by
//! the already supported held-ticket planner, never seeded into a role.
use super::*;
use crate::store::AccountRecord;

const NOW: i64 = 1798300000;
fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: 1,
        account: AccountRecord {
            id: row.account_id.clone(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        },
        globals: json!({"AccountFixedMaterials":{(row.account_id.clone()): {
            "Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]
        }}}),
        characters: vec![row.clone()],
    }
}

fn claim(row: &CharacterRecord, id: u32) -> Option<Candidate> {
    plan(&snapshot(row), row, id, 0, "Town", NOW, &mut 0).unwrap()
}
fn held(row: &CharacterRecord, item: i64) -> i64 {
    crate::tutorial_flags::inventory(&row.state().unwrap(), NOW)
        .iter()
        .filter(|(_, id, _)| *id == item)
        .map(|(_, _, count)| count)
        .sum()
}

#[test]
fn source_fixed_awakenings_require_actual_ticket_stage() {
    let data = catalog().unwrap();
    let quests = NativeQuestCatalog::pinned().unwrap();
    let progress = NativeQuestProgressCatalog::pinned().unwrap();
    for (id, level, _, item) in AWAKENING_TITLES {
        let rule = data.quests[&id].as_ref().unwrap();
        assert_eq!(rule.lv, level);
        assert_eq!(rule.fix, vec![vec![item, 1, -1, -1]]);
        assert_eq!((rule.exp, rule.gold), (0, -1));
        assert!(rule.sel.is_empty());
        assert_eq!(data.item_cats[&item], 1);
        assert_eq!(progress.reward_equipment(item as u32).0, 17);
        assert!(quests.acceptance_plain_scope(id));
        assert!(progress.ordinary_finish_costs(id).is_empty());
    }

    // Same source ordinary job0/branch1, level100 and held ticket family as
    // #451; no positive awakening, title counter, or title item is seeded.
    let mut row = CharacterRecord {
        id: 1,
        account_id: "fixture-awakening-title".into(),
        slot: 0,
        name: "Fixture".into(),
        level: 100,
        job: 0,
        state_json: json!({
            "level":100,"exp":experience_for_level(100).unwrap(),"grow_type":1,
            "gold":0,"sp_spent":0,
            "inventory":[[65,10318999,1],[66,10319000,1]],
            "accepted_quests":[6761,6762],"completed_quests":[]
        })
        .to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    let mut state = row.state().unwrap();
    state["skills"] = json!(crate::skills::starting_skills(&row).unwrap());
    row.state_json = state.to_string();
    assert!(claim(&row, 6761).is_none() && claim(&row, 6762).is_none());

    for (id, item, ticket, slot, stage) in [
        (6761, 100331608, 10318999, 65, 1),
        (6762, 100331607, 10319000, 66, 2),
    ] {
        assert!(claim(&row, id).is_none());
        assert_eq!(held(&row, ticket), 1);
        row = crate::awakening_ticket::plan(&row, slot, ticket, NOW)
            .unwrap()
            .expect("original qualifying held ticket planner")
            .character;
        assert_eq!(
            crate::completion_projection::grow(&row).unwrap() >> 4,
            stage
        );
        assert_eq!(held(&row, ticket), 0);
        let before = row.clone();
        let pending = claim(&row, id).expect("exact original title after earned stage");
        assert_eq!(pending.exp, 0);
        assert_eq!(pending.next.level, before.level);
        assert_eq!(held(&before, item), 0);
        assert_eq!(held(&pending.next, item), 1);
        for key in ["exp", "gold", "grow_type", "skills", "sp_spent"] {
            assert_eq!(
                pending.next.state().unwrap()[key],
                before.state().unwrap()[key]
            );
        }
        row = pending.next;
        assert!(claim(&row, id).is_none());
    }
    assert_eq!(held(&row, 100331607), 1);
    assert_eq!(held(&row, 100331608), 1);
}
