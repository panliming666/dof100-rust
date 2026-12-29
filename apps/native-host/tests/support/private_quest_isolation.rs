//! Actual ordinary private-history isolation after the already verified natural
//! source comparison. All live state comes from the existing isolated client.
use super::*;
use dof100_native_host::{
    arad_catalog::AradCatalog,
    arad_roster::synchronize_owned,
    arad_state::AradAccountState,
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment},
    store::{AccountRecord, NativeAccountSnapshot},
    town_movement::resume::{self as town_resume, Position, TownResumeCatalog},
};
use std::collections::BTreeSet;

fn rows(physical: &Value) -> Vec<CharacterRecord> {
    physical["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|raw| serde_json::from_str(raw.as_str().unwrap()).unwrap())
        .collect()
}

fn row(physical: &Value, id: u16) -> CharacterRecord {
    rows(physical).into_iter().find(|row| row.id == id).unwrap()
}

fn globals(physical: &Value) -> Value {
    serde_json::from_str(physical["Globals"].as_str().unwrap()).unwrap()
}

fn revision(physical: &Value) -> i64 {
    physical["Revision"].as_i64().unwrap()
}

fn own_snapshot(physical: &Value) -> NativeAccountSnapshot {
    let accounts = physical["Accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 1);
    NativeAccountSnapshot {
        revision: revision(physical),
        account: serde_json::from_str::<AccountRecord>(accounts[0].as_str().unwrap()).unwrap(),
        characters: rows(physical),
        globals: globals(physical),
    }
}

fn success(frames: &[Vec<u8>], opcode: u16) {
    assert_eq!(
        frames
            .iter()
            .filter(|f| f.len() > 16 && f[0] == 1 && op(f) == opcode && f[16] == 1)
            .count(),
        1
    );
}

fn notice(frames: &[Vec<u8>], opcode: u16) -> &[u8] {
    let mut found = frames
        .iter()
        .filter(|f| f.len() >= 16 && f[0] == 0 && op(f) == opcode);
    let frame = found.next().expect("actual own notice");
    assert!(found.next().is_none());
    &frame[16..]
}

pub(super) fn actual_position(frames: &[Vec<u8>], id: u16) -> Position {
    // Same actual original UserArea form already verified by the natural
    // hand-in and return comparisons. Never infer a position from a role ID.
    let body = notice(frames, 23);
    assert_eq!(body.len(), 13);
    assert_eq!(u16::from_le_bytes(body[..2].try_into().unwrap()), id);
    let position = Position {
        town: u32::from_le_bytes(body[2..6].try_into().unwrap()),
        area: u32::from(body[6]),
        x: i32::from(u16::from_le_bytes(body[7..9].try_into().unwrap())),
        y: i32::from(u16::from_le_bytes(body[9..11].try_into().unwrap())),
        dir: body[11],
    };
    assert!(position.dir <= 7 && position.x > 0 && position.y > 0 && body[12] == 0);
    position
}

fn guard_history(row: &CharacterRecord, completed: bool) {
    let state = row.state().unwrap();
    let expected = if completed { json!([3145]) } else { json!([]) };
    assert!(state["accepted_quests"] == json!([]) && state["completed_quests"] == expected);
    assert!(state["wisdom_map_ready"]["3145"] != true);
    let catalog = NativeQuestCatalog::pinned().unwrap();
    assert!(
        catalog.effective_completed(row).unwrap() == if completed { vec![3145] } else { vec![] }
    );
    assert!(state.get("story_books").is_none() || state["story_books"] == json!([]));
    assert!(
        !dof100_native_host::selection_sync::shared_quest_ids()
            .unwrap()
            .contains(&3145)
    );
}

fn guard_two(physical: &Value, owner: &str, a: u16, b: u16) {
    let members = rows(physical);
    assert!(members.len() == 2 && members.iter().all(|row| row.account_id == owner));
    assert!(members.iter().map(|row| row.id).collect::<BTreeSet<_>>() == BTreeSet::from([a, b]));
    guard_history(&row(physical, a), true);
    guard_history(&row(physical, b), false);
    let world = globals(physical);
    let account = world["AdventureAccounts"][owner]
        .as_object()
        .expect("actual own warm account");
    for key in ["TreeQuests", "NeoQuests", "SanctuaryQuests"] {
        assert!(account.get(key).is_none_or(|v| v.as_i64() == Some(0)));
    }
}

fn leave(client: &mut Client, sql: &mut Conn, id: u16, position: Position) {
    let before = snapshot(sql);
    let current = row(&before, id);
    let allowed = TownResumeCatalog::pinned()
        .unwrap()
        .allowed(&current, position)
        .unwrap();
    let save_location = allowed && town_resume::read(&current) != Some(position);
    success(&client.exchange(7, &[]), 7);
    let after = snapshot(sql);
    if !save_location {
        assert!(before == after, "unchanged ordinary roster return");
        return;
    }
    assert_eq!(revision(&after), revision(&before).checked_add(1).unwrap());
    for key in ["Globals", "Accounts", "Documents"] {
        assert!(before[key] == after[key], "ordinary location write only");
    }
    let mut wanted = current;
    let mut state = wanted.state().unwrap();
    state["last_public_town"] = serde_json::to_value(position).unwrap();
    wanted.state_json = state.to_string();
    assert!(rows(&before).len() == rows(&after).len());
    for previous in rows(&before) {
        let actual = row(&after, previous.id);
        if previous.id == id {
            assert!(actual == wanted, "exact original current public location");
        } else {
            assert!(actual == previous, "other owned role unchanged");
        }
    }
}

fn first_roster_display(before: &Value, after: &Value, owner: &str, a: u16, b: u16, now: i64) {
    assert_eq!(revision(after), revision(before).checked_add(1).unwrap());
    for key in ["Accounts", "Characters", "Documents"] {
        assert!(
            before[key] == after[key],
            "independent account display save only"
        );
    }
    let snapshot = own_snapshot(before);
    assert!(
        snapshot
            .characters
            .iter()
            .all(|row| row.account_id == owner)
    );
    let mut expected = snapshot.globals.clone();
    let own = &mut expected["AdventureAccounts"][owner];
    let original = own["AradState"]
        .as_str()
        .expect("actual warm own Arad display");
    let old = AradAccountState::read_native(Some(original)).unwrap();
    assert!(old.roster.heroes.len() == 1 && old.roster.heroes[0].id == i32::from(a));
    assert!(
        old.current.is_none() && old.campaign.runs.is_empty() && old.campaign.rest_until.is_empty()
    );
    let arad_catalog = AradCatalog::pinned().unwrap();
    let mut time_only = old.clone();
    dof100_native_host::arad_progress::rollover_gabriel(
        &mut time_only,
        dof100_native_host::journey::service_day(now).unwrap(),
    );
    time_only.campaign =
        dof100_native_host::arad_progress::advance_campaign(&old.campaign, arad_catalog, now, true)
            .unwrap();
    assert!(time_only == old, "no independent rollover or campaign");
    let derived = synchronize_owned(&old, &snapshot.characters, arad_catalog, now).unwrap();
    let mut only_heroes = old.clone();
    only_heroes.roster.heroes = derived.roster.heroes.clone();
    assert!(only_heroes == derived && derived.roster.heroes.len() == 2);
    assert!(
        derived.roster.heroes.iter().find(|h| h.id == i32::from(a)) == old.roster.heroes.first()
    );
    let added = derived
        .roster
        .heroes
        .iter()
        .find(|h| h.id == i32::from(b))
        .unwrap();
    assert!(
        added.job == i32::from(row(before, b).job)
            && added.grow == 1
            && added.grade == 5
            && added.exp == 0
            && added.reward_level == 0
    );
    own["AradState"] = json!(derived.write_native().unwrap());
    assert!(
        expected == globals(after),
        "one exact original derived roster display save"
    );
}

fn select(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    roles: (&str, u16, u16),
    id: u16,
    index: usize,
) -> Position {
    let (owner, a, b) = roles;
    let first = index == 1;
    let before = snapshot(sql);
    let mut ordered = rows(&before);
    ordered.sort_by_key(|role| (role.slot, role.id));
    let roster_index = ordered
        .iter()
        .position(|role| role.id == id && role.account_id == owner)
        .unwrap();
    let frames = client.exchange(4, &u16::try_from(roster_index).unwrap().to_le_bytes());
    success(&frames, 4);
    let position = actual_position(&frames, id);
    let selected = snapshot(sql);
    let now = (clock.unix_millis().unwrap() / 1000) as i64;
    println!(
        "NATIVE_PRIVATE_QUEST_CASE switch-{}-selection-physical",
        index
    );
    if first {
        first_roster_display(&before, &selected, owner, a, b, now);
    } else {
        assert!(
            before == selected,
            "warm ordinary reselect has no extra write"
        );
    }
    guard_two(&selected, owner, a, b);

    println!("NATIVE_PRIVATE_QUEST_CASE switch-{}-ready", index);
    let frames = client.exchange(63, &[]);
    success(&frames, 63);
    let after = snapshot(sql);
    assert!(selected == after, "ordinary readiness snapshot only");
    guard_two(&after, owner, a, b);
    let persisted = row(&after, id);
    let snap = own_snapshot(&after);
    let runtime = dof100_native_host::inventory::runtime_row(&snap, &persisted, now).unwrap();
    let catalog = NativeQuestCatalog::pinned().unwrap();
    let progress = NativeQuestProgressView::new(
        &runtime,
        catalog,
        NativeQuestProgressCatalog::pinned().unwrap(),
        now,
    )
    .unwrap();
    assert!(notice(&frames, 561) == progress.active561().unwrap());
    let mut complete = Vec::new();
    flate2::read::ZlibDecoder::new(notice(&frames, 342))
        .read_to_end(&mut complete)
        .unwrap();
    assert!(complete == catalog.completed342_plain(&persisted).unwrap());
    let events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    assert!(
        notice(&frames, 21)
            == catalog
                .entry_view(&runtime, &environment)
                .unwrap()
                .available_quest21()
    );
    position
}

pub(super) fn run(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
    position: Position,
) {
    let proof = &source["PrivateIsolation"];
    assert!(
        proof["Roles"] == 2
            && proof["NaturalHandIn"] == 1
            && proof["Switches"] == 4
            && proof["PrivateHistory"] == true
            && proof["SyncNoWrite"] == true
            && proof["NextAccepted"] == 0
    );
    let checkpoint = snapshot(sql);
    let a = story_role(&checkpoint);
    guard_history(&a, true);
    let owner = a.account_id.clone();
    println!("NATIVE_PRIVATE_QUEST_CASE return-roster");
    leave(client, sql, a.id, position);
    let before_create = snapshot(sql);
    let mut creation = decode(
        &source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|step| step["Name"] == "fresh-create")
            .unwrap()["Body"],
    );
    // Reuse the original successful legitimate normal creation request with
    // a fresh ordinary test-only name, never a different owner or job.
    let name = b"PrivateQ02";
    let width = usize::try_from(u32::from_le_bytes(creation[1..5].try_into().unwrap())).unwrap();
    assert_eq!(width, name.len());
    creation[5..5 + width].copy_from_slice(name);
    println!("NATIVE_PRIVATE_QUEST_CASE create-second");
    success(&client.exchange(5, &creation), 5);
    let created = snapshot(sql);
    assert!(rows(&created).len() == 2 && row(&created, a.id) == row(&before_create, a.id));
    let b = rows(&created)
        .into_iter()
        .find(|role| role.id != a.id)
        .unwrap();
    assert!(
        b.job == a.job
            && b.level == 1
            && b.state().unwrap()["exp"] == 0
            && b.state().unwrap()["tutorial_finished"] == false
            && b.state().unwrap()["grow_type"] == 0
    );
    guard_two(&created, &owner, a.id, b.id);
    let sequence = [a.id, b.id, a.id, b.id];
    let mut previous = None;
    for (i, id) in sequence.into_iter().enumerate() {
        if let Some((prior, pos)) = previous {
            println!("NATIVE_PRIVATE_QUEST_CASE switch-{}-leave", i + 1);
            leave(client, sql, prior, pos);
        }
        println!("NATIVE_PRIVATE_QUEST_CASE switch-{}-select", i + 1);
        previous = Some((
            id,
            select(client, sql, clock, (&owner, a.id, b.id), id, i + 1),
        ));
    }
    guard_two(&snapshot(sql), &owner, a.id, b.id);
    println!(
        "NATIVE_PRIVATE_QUEST_ISOLATION_PASS roles=2 natural-handin=1 switches=4 private-history=true sync-no-write=true next-accepted=0"
    );
}
