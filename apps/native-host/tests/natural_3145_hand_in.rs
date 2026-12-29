// Actual current-role continuation after the already verified natural story.
// No new login driver, external target, replay of other roles or synthetic progress.
include!("natural_3145_story.rs");

const HAND_IN_NOTIFICATIONS: &[u16] = &[21, 23, 24, 27, 28, 29, 30, 31, 34, 35, 37, 38, 342, 561];
const HAND_IN_REPLIES: &[u16] = &[
    4, 5, 7, 15, 16, 31, 33, 34, 36, 37, 39, 42, 45, 46, 120, 475,
];

fn hand_in_signals(frames: &[Vec<u8>]) -> Vec<Value> {
    frames
        .iter()
        .filter(|frame| {
            frame.len() > 16
                && (frame[0] == 0 && HAND_IN_NOTIFICATIONS.contains(&op(frame))
                    || frame[0] == 1 && HAND_IN_REPLIES.contains(&op(frame)))
        })
        .map(|frame| {
            json!({"Class":frame[0],"Opcode":op(frame),
                "Success":(frame[0]==1).then_some(frame[16])})
        })
        .collect()
}

fn hand_in_signal_labels(values: &[Value]) -> String {
    if values.is_empty() {
        return "empty".to_owned();
    }
    if values.len() > 32 {
        return "overflow".to_owned();
    }
    values
        .iter()
        .map(|value| {
            let code = value["Opcode"]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .unwrap_or(0);
            match value["Class"].as_u64() {
                Some(0) if HAND_IN_NOTIFICATIONS.contains(&code) => format!("n{code}"),
                Some(1) if HAND_IN_REPLIES.contains(&code) => {
                    let status = match value["Success"].as_u64() {
                        Some(1) => "ok",
                        Some(0) => "fail",
                        _ => "other",
                    };
                    format!("a{code}{status}")
                }
                _ => "other".to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn hand_in_fixture(cases: &[Value], facts: &[Value], hand_in_only: bool) {
    let labels = [
        ("handin-3145", 34, 6, false),
        ("handin-3145-repeat", 34, 6, true),
        ("handin-reselect-list", 7, 0, false),
        ("handin-reselect-role", 4, 2, false),
        ("next-real-npc-area", 36, 10, false),
        ("next-accept-4873", 31, 4, false),
        ("next-early-handin-rejected", 34, 6, true),
        ("next-wrong-npc-area", 36, 10, false),
        ("next-wrong-npc-meeting-rejected", 33, 6, true),
        ("next-return-real-npc-area", 36, 10, false),
        ("next-real-npc-meeting", 33, 6, false),
        ("next-real-npc-meeting-repeat", 33, 6, true),
        ("next-ready-reselect-list", 7, 0, false),
        ("next-ready-reselect-role", 4, 2, false),
    ];
    let labels = if hand_in_only {
        &labels[..4]
    } else {
        &labels[..]
    };
    assert_eq!(cases.len(), labels.len());
    assert_eq!(facts.len(), labels.len());
    for ((step, physical), (name, opcode, length, zero)) in
        cases.iter().zip(facts).zip(labels.iter().copied())
    {
        assert!(step["Name"] == name && physical["Name"] == name);
        assert!(step["Opcode"] == opcode && step["Zero"] == zero);
        assert_eq!(decode(&step["Body"]).len(), length);
        let list = matches!(name, "handin-reselect-list" | "next-ready-reselect-list");
        let select = matches!(name, "handin-reselect-role" | "next-ready-reselect-role");
        assert!(physical["Before"]["Selected"] == !select);
        assert!(physical["After"]["Selected"] == !list);
        assert!(if list {
            step["Runtime"].is_null()
        } else {
            step["Runtime"]["Phase"] == "Town"
        });
    }
}

fn hand_in_bag(projection: &Value) -> std::collections::BTreeMap<u64, i64> {
    let mut items = std::collections::BTreeMap::new();
    if let Some(rows) = projection["Inventory"].as_array() {
        for row in rows {
            let row = row.as_array().unwrap();
            assert_eq!(row.len(), 3);
            let item = row[1].as_u64().unwrap();
            let count = row[2].as_i64().unwrap();
            if item > 0 && count > 0 {
                *items.entry(item).or_default() += count;
            }
        }
    }
    items
}

fn hand_in_delta(before: &Value, after: &Value) -> std::collections::BTreeMap<u64, i64> {
    let old = hand_in_bag(before);
    let new = hand_in_bag(after);
    let mut delta = std::collections::BTreeMap::new();
    for item in old.keys().chain(new.keys()) {
        let change = new.get(item).copied().unwrap_or(0) - old.get(item).copied().unwrap_or(0);
        if change != 0 {
            delta.insert(*item, change);
        }
    }
    delta
}

fn hand_in_preserve_slots(before: &Value, after: &Value) {
    let old = before["Inventory"].as_array().unwrap();
    let new = after["Inventory"].as_array().unwrap();
    assert!(
        old.iter()
            .filter(|row| row[1].as_u64().is_some_and(|item| item > 0)
                && row[2].as_i64().is_some_and(|count| count > 0))
            .all(|row| new.iter().any(|next| {
                row[0] == next[0]
                    && row[1] == next[1]
                    && next[2].as_i64().unwrap() >= row[2].as_i64().unwrap()
            })),
        "original own bag slots remain occupied"
    );
}

// Entry times and card values are naturally distinct between two runs.
// Check the complete archived receipt map independently in each run.
struct HandInArchive {
    entry: i64,
    receipts: Value,
}

impl HandInArchive {
    fn from_state(state: &Value) -> Self {
        let entry = state["story_clear_entry"].as_i64().unwrap();
        let archive = Self {
            entry,
            receipts: state["dungeon_reward_receipts"].clone(),
        };
        archive.check_native(state);
        archive
    }

    fn from_source(facts: &Value) -> Self {
        let archive = Self {
            entry: facts["Entry"].as_i64().unwrap(),
            receipts: facts["Receipts"].clone(),
        };
        archive.check_source(facts);
        archive
    }

    fn has_own_receipt(&self) -> bool {
        self.entry > 0 && self.receipts[format!("card:{}", self.entry)] == true
    }

    fn check_native(&self, state: &Value) {
        let no_pending = |field| {
            state.get(field).is_none_or(|value| {
                value.is_null() || value.as_object().is_some_and(|map| map.is_empty())
            })
        };
        assert!(self.has_own_receipt() && state["story_clear_entry"] == self.entry);
        assert!(state["dungeon_reward_receipts"] == self.receipts);
        assert!(no_pending("pending_story_cards") && no_pending("pending_story_card_mail"));
    }

    fn check_source(&self, facts: &Value) {
        assert!(self.has_own_receipt() && facts["Entry"] == self.entry);
        assert!(facts["Receipts"] == self.receipts && facts["NoPending"] == true);
    }
}

fn hand_in_worn(state: &Value) -> Value {
    let mut worn = serde_json::Map::new();
    if let Some(durability) = state["durability"].as_object() {
        for (key, value) in durability {
            if key.parse::<i64>().is_ok_and(|number| number >= 65536) {
                worn.insert(key.clone(), value.clone());
            }
        }
    }
    Value::Object(worn)
}

fn hand_in_facts(
    row: &CharacterRecord,
    facts: &Value,
    native_archive: &HandInArchive,
    source_archive: &HandInArchive,
    native_worn: &Value,
    source_worn: &Value,
    now: i64,
) {
    use dof100_native_host::{
        quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
        quests::NativeQuestCatalog,
    };
    let state = row.state().unwrap();
    native_archive.check_native(&state);
    source_archive.check_source(facts);
    assert!(facts["Role"].as_u64() == Some(u64::from(row.id)));
    assert!(facts["GrowType"].as_u64() == Some(state["grow_type"].as_u64().unwrap_or(0)));
    assert!(facts["Accepted"] == state["accepted_quests"]);
    assert!(facts["Completed"] == state["completed_quests"]);
    assert!(facts["Wisdom"] == state["wisdom_map_ready"]);
    // The original empty NPC map has no entry. Both missing and empty are
    // valid before the real meeting; afterwards the one exact raw fact is
    // required. No missing or additional true flag is accepted.
    let empty = serde_json::Map::new();
    let want = facts["NpcReady"].as_object().unwrap_or(&empty);
    let actual = state["npc_quest_ready"].as_object().unwrap_or(&empty);
    assert!(facts["NpcReady"].is_null() || facts["NpcReady"].is_object());
    assert!(state["npc_quest_ready"].is_null() || state["npc_quest_ready"].is_object());
    assert!(want == actual);
    assert!(story_ready(row) == facts["StoryReady"].as_bool().unwrap());
    assert!((state["npc_quest_ready"]["4873"] == true) == facts["NextReady"].as_bool().unwrap());
    assert!(&hand_in_worn(&state) == native_worn && &facts["WornDurability"] == source_worn);
    let view = NativeQuestProgressView::new(
        row,
        NativeQuestCatalog::pinned().unwrap(),
        NativeQuestProgressCatalog::pinned().unwrap(),
        now,
    )
    .unwrap();
    let accepted = state["accepted_quests"].as_array().unwrap();
    if accepted.iter().any(|value| value.as_u64() == Some(3145)) {
        assert_eq!(
            u64::from(view.remaining(3145).unwrap()),
            facts["StoryRemaining"].as_u64().unwrap()
        );
    }
    if accepted.iter().any(|value| value.as_u64() == Some(4873)) {
        assert_eq!(
            u64::from(view.remaining(4873).unwrap()),
            facts["NextRemaining"].as_u64().unwrap()
        );
    }
}

fn hand_in_location(frames: &[Vec<u8>], facts: &Value, own_id: u16, expected_signals: &[Value]) {
    let location = &facts["Location"];
    let town = u32::try_from(location["Town"].as_u64().unwrap()).unwrap();
    let area = u8::try_from(location["Area"].as_u64().unwrap()).unwrap();
    let x = u16::try_from(location["X"].as_i64().unwrap()).unwrap();
    let y = u16::try_from(location["Y"].as_i64().unwrap()).unwrap();
    let dir = u8::try_from(location["Dir"].as_u64().unwrap()).unwrap();
    assert!(town == 38 && matches!(area, 0 | 2) && x > 0 && y > 0 && dir <= 7);
    // Compare only the two already established own public position forms.
    let mut area_body = own_id.to_le_bytes().to_vec();
    area_body.extend(town.to_le_bytes());
    area_body.push(area);
    area_body.extend(x.to_le_bytes());
    area_body.extend(y.to_le_bytes());
    area_body.extend([dir, 0]);
    let mut users_body = town.to_le_bytes().to_vec();
    users_body.push(area);
    users_body.extend(1u16.to_le_bytes());
    users_body.extend(own_id.to_le_bytes());
    users_body.extend(x.to_le_bytes());
    users_body.extend(y.to_le_bytes());
    users_body.extend([dir, 0, 1]);
    for (code, body) in [(23, area_body), (24, users_body)] {
        if code == 24
            && !expected_signals
                .iter()
                .any(|signal| signal["Class"] == 0 && signal["Opcode"] == 24)
        {
            continue;
        }
        let mut matching = frames
            .iter()
            .filter(|frame| frame[0] == 0 && op(frame) == code);
        let frame = matching.next().expect("actual own ordinary NPC area");
        assert!(matching.next().is_none());
        assert!(frame.len() == 16 + body.len() && frame[15] == 0 && frame[16..] == body);
    }
}

fn actual_hand_in(client: &mut Client, sql: &mut Conn, clock: &SystemHostClock, source: &Value) {
    assert!(actual_hand_in_mode(client, sql, clock, source, false).is_none());
}

fn actual_hand_in_mode(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
    hand_in_only: bool,
) -> Option<dof100_native_host::town_movement::resume::Position> {
    assert!(source["ArchivePreserved"] == true);
    if hand_in_only {
        assert!(
            source["HandInCaseCount"] == 4
                && source["HandIn"]["NextAccepted"] == 0
                && source["HandIn"]["HandIn"] == 1
                && source["HandIn"]["DuplicateHandIn"] == 1
                && source["HandIn"]["Reselect"] == 1
        );
    } else {
        assert!(
            source["HandInCaseCount"] == 14
                && source["HandIn"]["NextReadyOnly"] == true
                && source["HandIn"]["NextReselect"] == 1
        );
    }
    let cases = source["HandInCases"].as_array().unwrap();
    let all_facts = source["HandInFacts"].as_array().unwrap();
    hand_in_fixture(cases, all_facts, hand_in_only);
    let actual = story_role(&snapshot(sql));
    let own_id = actual.id;
    let own_account = actual.account_id.clone();
    let state = actual.state().unwrap();
    let native_archive = HandInArchive::from_state(&state);
    let source_archive = HandInArchive::from_source(&all_facts[0]["Before"]);
    let native_worn = hand_in_worn(&state);
    let source_worn = all_facts[0]["Before"]["WornDurability"].clone();
    assert!(story_ready(&actual) && state["accepted_quests"] == json!([3145]));
    let mut successful_hand_in = 0;
    let mut successful_meeting = 0;
    let mut checked = 0;
    let mut position = None;
    for (step, facts) in cases.iter().zip(all_facts) {
        let name = step["Name"].as_str().unwrap();
        println!("NATURAL_3145_HAND_IN_CASE {name}");
        let before = snapshot(sql);
        let prior = story_role(&before);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let before_view = progress(&before, now);
        assert!(prior.id == own_id && prior.account_id == own_account);
        println!("NATURAL_3145_HAND_IN_CHECK {name} before");
        story_projection(&before_view, &step["Before"], true);
        hand_in_facts(
            &prior,
            &facts["Before"],
            &native_archive,
            &source_archive,
            &native_worn,
            &source_worn,
            now,
        );
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let frames = client.exchange(opcode, &decode(&step["Body"]));
        let actual_signals = hand_in_signals(&frames);
        let expected_signals = step["Signals"].as_array().unwrap();
        if expected_signals != &actual_signals {
            println!(
                "NATURAL_3145_HAND_IN_SIGNALS source={} native={}",
                hand_in_signal_labels(expected_signals),
                hand_in_signal_labels(&actual_signals)
            );
        }
        println!("NATURAL_3145_HAND_IN_CHECK {name} signals");
        assert!(
            expected_signals == &actual_signals,
            "exact original hand-in continuation signals"
        );
        if matches!(name, "handin-reselect-list" | "next-ready-reselect-list") {
            assert!(frames.iter().any(|frame| frame[0] == 1 && op(frame) == 7));
        }
        if matches!(name, "handin-reselect-role" | "next-ready-reselect-role") {
            assert!(
                frames
                    .iter()
                    .any(|frame| frame[0] == 1 && op(frame) == 4 && frame[16] == 1)
            );
        }
        verify_map(&frames, step);
        if hand_in_only && name == "handin-reselect-role" {
            position = Some(private_quest_isolation::actual_position(&frames, own_id));
        }

        println!("NATURAL_3145_HAND_IN_CHECK {name} after");
        let after = snapshot(sql);
        let role = story_role(&after);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let after_view = progress(&after, now);
        assert!(role.id == own_id && role.account_id == own_account);
        story_projection(&after_view, &step["After"], true);
        hand_in_facts(
            &role,
            &facts["After"],
            &native_archive,
            &source_archive,
            &native_worn,
            &source_worn,
            now,
        );

        println!("NATURAL_3145_HAND_IN_CHECK {name} conservation");
        let source_delta = hand_in_delta(&step["Before"], &step["After"]);
        assert!(
            hand_in_delta(&before_view, &after_view) == source_delta,
            "actual own item delta matches original"
        );
        let source_gold =
            step["After"]["Gold"].as_i64().unwrap() - step["Before"]["Gold"].as_i64().unwrap();
        assert_eq!(
            after_view["Gold"].as_i64().unwrap() - before_view["Gold"].as_i64().unwrap(),
            source_gold
        );
        let source_xp = step["After"]["Exp"]
            .as_u64()
            .unwrap()
            .checked_sub(step["Before"]["Exp"].as_u64().unwrap())
            .unwrap();
        let prior_state = prior.state().unwrap();
        let current_state = role.state().unwrap();
        for key in ["Fatigue", "Cera", "Equipment"] {
            assert!(before_view[key] == after_view[key]);
        }
        if name == "handin-3145" {
            assert!(
                source_xp > 0
                    && !source_delta.is_empty()
                    && source_delta.values().all(|count| *count > 0)
            );
            hand_in_preserve_slots(&before_view, &after_view);
            let ack = frames
                .iter()
                .find(|frame| frame[0] == 1 && op(frame) == 34 && frame[16] == 1)
                .expect("actual original successful hand-in");
            assert!(ack.len() >= 24);
            assert_eq!(u16::from_le_bytes(ack[17..19].try_into().unwrap()), 3145);
            assert_eq!(
                u64::from(u32::from_le_bytes(ack[20..24].try_into().unwrap())),
                source_xp
            );
            assert!(story_ready(&prior) && !story_ready(&role));
            assert!(
                current_state["accepted_quests"] == json!([])
                    && current_state["completed_quests"] == json!([3145])
            );
            assert!(current_state["wisdom_map_ready"] == json!({}));
            successful_hand_in += 1;
        } else {
            assert!(
                source_xp == 0 && source_gold == 0 && source_delta.is_empty(),
                "only 3145 hand-in may reward"
            );
            if step["Before"]["Inventory"] == step["After"]["Inventory"] {
                assert!(before_view["Inventory"] == after_view["Inventory"]);
            }
        }
        if name == "next-real-npc-area"
            || name == "next-wrong-npc-area"
            || name == "next-return-real-npc-area"
        {
            println!("NATURAL_3145_HAND_IN_CHECK {name} location");
            hand_in_location(&frames, &facts["After"], own_id, expected_signals);
        }
        if name == "next-real-npc-meeting" {
            assert!(prior_state["npc_quest_ready"]["4873"] != true);
            let mut expected = prior_state.clone();
            expected["npc_quest_ready"] = json!({"4873":true});
            assert!(
                current_state == expected,
                "actual original NPC readiness fact alone"
            );
            successful_meeting += 1;
        }
        if name == "handin-3145" || name == "next-real-npc-meeting" {
            for key in ["Accounts", "Globals", "Documents"] {
                assert!(
                    before[key] == after[key],
                    "no unrelated source hand-in record mutation"
                );
            }
            assert_eq!(
                after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                1
            );
        }
        println!("NATURAL_3145_HAND_IN_CHECK {name} revision");
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap(),
            "actual original continuation physical revision"
        );
        if step["Zero"] == true {
            println!("NATURAL_3145_HAND_IN_CHECK {name} zero");
            assert!(
                before == after,
                "actual original duplicate/reject zero physical write"
            );
        }
        checked += 1;
    }
    assert_eq!(successful_hand_in, 1);
    if hand_in_only {
        assert_eq!(checked, 4);
        assert_eq!(successful_meeting, 0);
        let last = story_role(&snapshot(sql));
        let state = last.state().unwrap();
        assert!(last.id == own_id && last.account_id == own_account);
        assert!(
            state["accepted_quests"] == json!([])
                && state["completed_quests"] == json!([3145])
                && state["wisdom_map_ready"] == json!({})
        );
        native_archive.check_native(&state);
        println!(
            "NATIVE_PRIVATE_QUEST_PREFIX_PASS cases=4 handin=1 duplicate=1 reselect=1 next-accepted=0"
        );
        return position;
    }
    assert_eq!(checked, 14);
    assert_eq!(successful_meeting, 1);
    let last = story_role(&snapshot(sql));
    let state = last.state().unwrap();
    assert!(last.id == own_id && last.account_id == own_account);
    assert!(state["accepted_quests"] == json!([4873]));
    assert!(state["completed_quests"] == json!([3145]));
    assert!(state["wisdom_map_ready"] == json!({}));
    assert!(state["npc_quest_ready"] == json!({"4873":true}));
    native_archive.check_native(&state);
    println!(
        "NATIVE_NATURAL_3145_HAND_IN_PASS cases=14 handin=1 duplicate=1 reselect=1 archive=1 next-accepted=1 next-ready=1 next-reselect=1 next-completed=0"
    );
    None
}

fn actual_story_and_hand_in(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_story(client, sql, clock, source);
    actual_hand_in(client, sql, clock, source);
}

#[test]
#[ignore = "actual same-run fixed source and own native ordinary continuation only"]
fn actual_source_natural_3145_hand_in_continuation() {
    run_precondition_with(false, Some(actual_story_and_hand_in));
}

#[path = "support/private_quest_isolation.rs"]
mod private_quest_isolation;

fn actual_private_quest_isolation(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_story(client, sql, clock, source);
    let position = actual_hand_in_mode(client, sql, clock, source, true)
        .expect("actual natural private-history location");
    private_quest_isolation::run(client, sql, clock, source, position);
}

#[test]
#[ignore = "actual fixed source and native same-owner private quest isolation only"]
fn actual_source_private_quest_isolation() {
    run_precondition_with(false, Some(actual_private_quest_isolation));
}
