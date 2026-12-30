//! Detached and explicitly isolated service tests for the ordinary 6577
//! title hand-in. Neither test seeds an earned title counter or a reward.
use super::*;
use crate::store::AccountRecord;

const ID: u32 = 6577;
const TITLE: i64 = 26685;
const NOW: i64 = 1798300000;
// Original ordinary paid 179 rank training, as used by SkillTrainingOracle.
const TRAIN: [u8; 7] = [0, 1, 179, 0, 0, 1, 0];
const RESET: [u8; 2] = [0, 0];
const QUEST: [u8; 6] = [0, 0, 177, 25, 0, 0];

fn row(level: u8) -> CharacterRecord {
    let mut row = CharacterRecord {
        id: 1,
        account_id: "fixture-title-reset".into(),
        slot: 0,
        name: "Fixture".into(),
        level,
        job: 0,
        state_json: json!({
            "level":level,"exp":experience_for_level(level).unwrap(),
            "grow_type":0,"inventory":[],"gold":0,"sp_spent":0,
            "accepted_quests":[],"completed_quests":[]
        })
        .to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    let mut state = row.state().unwrap();
    state["skills"] = json!(crate::skills::starting_skills(&row).unwrap());
    row.state_json = state.to_string();
    row
}
fn account(row: &CharacterRecord) -> AccountRecord {
    AccountRecord {
        id: row.account_id.clone(),
        created: 0,
        password_hash: None,
        other: BTreeMap::new(),
    }
}
fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: 1,
        account: account(row),
        globals: json!({"AccountFixedMaterials":{(row.account_id.clone()): {
            "Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]
        }}}),
        characters: vec![row.clone()],
    }
}
fn fact(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["title_actions"][ID.to_string()]
        .as_i64()
        .unwrap_or(0)
}
fn held(row: &CharacterRecord) -> i64 {
    crate::tutorial_flags::inventory(&row.state().unwrap(), NOW)
        .iter()
        .filter(|(_, item, _)| *item == TITLE)
        .map(|(_, _, count)| count)
        .sum()
}
fn claim_plan(row: &CharacterRecord) -> Option<Candidate> {
    let snap = snapshot(row);
    let mut missing = 0;
    plan(&snap, row, ID, 0, "Town", NOW, &mut missing).unwrap()
}

#[test]
fn exact_source_title_6577_metadata_and_ordinary_acceptance() {
    // C# 68 and fd72 use identical quest-rewards.json.gz (4dedd812),
    // TitleBook.cs (a166518f) and CharStore.SkillReset.cs (024dbe17).
    let row = row(10);
    let quests = NativeQuestCatalog::pinned().unwrap();
    let progress = NativeQuestProgressCatalog::pinned().unwrap();
    assert!(quests.acceptance_plain_scope(ID));
    assert!(quests.acceptance_character_eligible(&row, ID).unwrap());
    assert!(
        quests
            .accept_conditions(
                &row,
                ID,
                &crate::quests::QuestEnvironment {
                    visible_events: &BTreeSet::new(),
                    sanctuary_week: -1,
                }
            )
            .unwrap()
    );
    let data = catalog().unwrap();
    let award = resolve(data, &row, ID, 0).unwrap().unwrap();
    assert_eq!(award.items, vec![(TITLE, 1)]);
    assert_eq!((award.exp, award.gold), (0, 0));
    assert_eq!(data.item_cats.get(&TITLE), Some(&1));
    assert_eq!(progress.reward_equipment(TITLE as u32), (17, 2));
    assert!(progress.ordinary_finish_costs(ID).is_empty());
    assert!(claim_plan(&row).is_none());
}

#[test]
fn actual_planners_earn_five_resets_before_one_claim() {
    let mut row = row(10);
    // Detached ordinary active-task fixture, admitted by the same catalog
    // acceptance check tested above. Progress below comes only from the
    // existing ordinary training/reset planners, never injected into JSON.
    let mut state = row.state().unwrap();
    state["accepted_quests"] = json!([ID]);
    row.state_json = state.to_string();
    assert!(claim_plan(&row).is_none());
    for earned in 1..=5 {
        row = crate::skill_training::plan(&row, &TRAIN, false)
            .unwrap()
            .expect("source ordinary paid skill rank")
            .next;
        row = crate::skill_training::plan_reset(&row).unwrap().unwrap();
        assert_eq!(fact(&row), earned);
        let empty = crate::skill_training::plan_reset(&row).unwrap().unwrap();
        assert_eq!(fact(&empty), earned, "empty repeat must not advance title");
        assert_eq!(held(&row), 0);
        if earned < 5 {
            assert!(claim_plan(&row).is_none());
        }
    }
    let before = row.clone();
    let candidate = claim_plan(&row).expect("earned ordinary title hand-in plan");
    assert_eq!(row, before, "planning did not mutate the prior row");
    assert_eq!(candidate.exp, 0);
    assert_eq!(candidate.next.state().unwrap()["gold"], 0);
    assert_eq!(held(&candidate.next), 1);
    assert_eq!(fact(&candidate.next), 5);
    let state = candidate.next.state().unwrap();
    assert!(ids(&state, "completed_quests").unwrap().contains(&ID));
    assert!(!accepted_ids(&state).unwrap().contains(&ID));
    assert!(
        claim_plan(&candidate.next).is_none(),
        "completed title cannot repeat"
    );
    let mut full = before.clone();
    let mut state = full.state().unwrap();
    // Occupied ordinary equipment slots, not title stock; a full bag must
    // preserve both the achieved objective and the accepted task for retry.
    state["inventory"] = json!((9..=40).map(|slot| (slot, 26704i64, 1)).collect::<Vec<_>>());
    full.state_json = state.to_string();
    assert!(claim_plan(&full).is_none());
    assert_eq!(fact(&full), 5);
    assert_eq!(held(&full), 0);
}

#[test]
fn capped_title_uses_no_exp_gold_or_account_mastery_and_cannot_repeat() {
    let mut row = row(100);
    let mut state = row.state().unwrap();
    state["accepted_quests"] = json!([ID]);
    row.state_json = state.to_string();
    for earned in 1..=5 {
        row = crate::skill_training::plan(&row, &TRAIN, false)
            .unwrap()
            .expect("ordinary paid rank at level cap")
            .next;
        row = crate::skill_training::plan_reset(&row).unwrap().unwrap();
        assert_eq!(fact(&row), earned);
    }
    let exp = row.effective_experience().unwrap();
    let gold = row.state().unwrap()["gold"].clone();
    let candidate = claim_plan(&row).expect("ordinary title at original level cap");
    assert_eq!(candidate.next.level, 100);
    assert_eq!(candidate.exp, 0);
    assert_eq!(candidate.next.effective_experience().unwrap(), exp);
    assert_eq!(candidate.next.state().unwrap()["gold"], gold);
    assert!(candidate.capped_adventure.is_none());
    assert_eq!(held(&candidate.next), 1);
    assert!(claim_plan(&candidate.next).is_none());
}

#[test]
fn source_typed_counter_rejects_malformed_or_overflow_without_reward() {
    let quests = NativeQuestCatalog::pinned().unwrap();
    let progress = NativeQuestProgressCatalog::pinned().unwrap();
    for malformed in [
        json!(null),
        json!("5"),
        json!(false),
        json!(5.0),
        json!(-1),
        json!(i64::from(i32::MAX) + 1),
        json!(i64::MAX),
        json!({}),
    ] {
        let mut row = row(10);
        let mut state = row.state().unwrap();
        state["accepted_quests"] = json!([ID]);
        state["title_actions"] = json!({"6577":malformed});
        row.state_json = state.to_string();
        let view = NativeQuestProgressView::new(&row, quests, progress, NOW).unwrap();
        // C# TitleBook.Recorded accepts only JsonValue.TryGetValue<int>.
        assert_eq!(view.remaining(ID).unwrap(), 5);
        assert!(claim_plan(&row).is_none());
        assert_eq!(held(&row), 0);
    }
}

#[test]
#[ignore = "requires a new dedicated isolated loopback MySQL title-reset test database"]
fn actual_isolated_training_reset_accept_and_claim_storage() {
    use crate::store::NativeMysqlConfig;
    use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
    let database = std::env::var("RUST_TITLE_RESET_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_title_reset_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let mut row = row(10);
    let owner = row.account_id.clone();
    assert_eq!(
        sql.query_first::<u64, _>("SELECT COUNT(*) FROM cn100_accounts")
            .unwrap(),
        Some(0)
    );
    assert_eq!(
        sql.query_first::<u64, _>("SELECT COUNT(*) FROM cn100_characters")
            .unwrap(),
        Some(0)
    );
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&owner,"row"=>serde_json::to_string(&account(&row)).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,0,:name,0,:row)",
        params!{"id"=>row.id,"owner"=>&owner,"name"=>&row.name,"row"=>serde_json::to_string(&row).unwrap()}).unwrap();
    // Initialize only the canonical, empty account material view required by
    // the ordinary inventory projection. No skill-reset fact or title is seeded.
    sql.exec_drop(
        "UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
        params! {"globals"=>snapshot(&row).globals.to_string()},
    )
    .unwrap();
    let accepted =
        crate::quest_accept::execute(&store, Some(&row), Some(&owner), true, "Town", &QUEST, NOW)
            .unwrap();
    assert_eq!(accepted.ack[0], 1);
    row = accepted.saved.expect("actual ordinary C31 save").character;
    for earned in 1..=5 {
        let premature =
            execute(&store, Some(&row), Some(&owner), true, "Town", &QUEST, NOW).unwrap();
        assert!(premature.saved.is_none());
        let trained =
            crate::skill_training::execute(&store, Some(&row), Some(&owner), "Town", &TRAIN, NOW)
                .unwrap();
        assert_eq!(trained.ack[0], 1);
        row = trained.saved.unwrap().character;
        let reset = crate::skill_training::execute_reset(
            &store,
            Some(&row),
            Some(&owner),
            "Town",
            &RESET,
            NOW,
        )
        .unwrap();
        assert_eq!(reset.ack[0], 1);
        row = reset.saved.unwrap().character;
        assert_eq!(fact(&row), earned);
        assert_eq!(held(&row), 0);
    }
    let before = store.account_snapshot(&owner).unwrap();
    let other = execute(&store, Some(&row), Some(&owner), false, "Town", &QUEST, NOW).unwrap();
    assert_eq!(other.failure_code, 20);
    assert!(other.saved.is_none());
    let foreign = execute(
        &store,
        Some(&row),
        Some("fixture-not-the-owner"),
        true,
        "Town",
        &QUEST,
        NOW,
    )
    .unwrap();
    assert_eq!(foreign.failure_code, 20);
    assert!(foreign.saved.is_none());
    // Dedicated disposable schema only. A real SQL fault must keep the
    // accepted/earned row intact and leave exactly one retry opportunity.
    sql.query_drop("CREATE TRIGGER title_reset_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated title reset fault'").unwrap();
    let failure = execute(&store, Some(&row), Some(&owner), true, "Town", &QUEST, NOW);
    sql.query_drop("DROP TRIGGER title_reset_fault").unwrap();
    assert!(failure.unwrap().saved.is_none());
    let retained = store.account_snapshot(&owner).unwrap();
    assert_eq!(retained.revision, before.revision);
    assert_eq!(retained.characters, before.characters);
    let mut saved = execute(&store, Some(&row), Some(&owner), true, "Town", &QUEST, NOW).unwrap();
    assert_eq!(saved.exp, 0);
    let saved = saved.saved.take().expect("earned title C34 save");
    assert_eq!(held(&saved.character), 1);
    let reread = store.account_snapshot(&owner).unwrap();
    assert_eq!(reread.characters, vec![saved.character.clone()]);
    assert_eq!(fact(&saved.character), 5);
    let completed = saved.character.state().unwrap();
    assert!(ids(&completed, "completed_quests").unwrap().contains(&ID));
    assert!(!accepted_ids(&completed).unwrap().contains(&ID));
    let repeat = execute(
        &store,
        Some(&saved.character),
        Some(&owner),
        true,
        "Town",
        &QUEST,
        NOW,
    )
    .unwrap();
    assert!(repeat.saved.is_none());
    let stale = execute(&store, Some(&row), Some(&owner), true, "Town", &QUEST, NOW).unwrap();
    assert!(stale.saved.is_none());
    let after = store.account_snapshot(&owner).unwrap();
    assert_eq!(after.revision, reread.revision);
    assert_eq!(after.characters, reread.characters);
}
