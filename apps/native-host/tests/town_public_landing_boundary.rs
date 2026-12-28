//! Synthetic state boundaries for the already-supported ordinary public landing.
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot, StoreError},
    town_movement::resume::{self, Policy, Position, Runtime, TownResumeCatalog},
};
use serde_json::json;

const LANDING: Position = Position {
    town: 14,
    area: 2,
    x: 20,
    y: 342,
    dir: 7,
};
const POLICY: Policy = Policy {
    channel_type: 22,
    special_run_kind: 0,
    blade_restricted: false,
};
const FALLBACK: Position = Position {
    town: 38,
    area: 0,
    x: 622,
    y: 196,
    dir: 5,
};

fn role() -> CharacterRecord {
    CharacterRecord {
        id: 1,
        account_id: "synthetic-owner".into(),
        slot: 2,
        name: "Synthetic".into(),
        level: 81,
        job: 0,
        favorite_slot: 1,
        state_json: json!({"completed_quests":[3697],"test_marker":{"nested":[1,2]}}).to_string(),
        other: Default::default(),
    }
}

fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: 7,
        globals: json!({}),
        account: AccountRecord {
            id: row.account_id.clone(),
            created: 0,
            password_hash: None,
            other: Default::default(),
        },
        characters: vec![row.clone()],
    }
}

#[test]
fn ordinary_public_landing_changes_only_the_remembered_position() {
    let catalog = TownResumeCatalog::pinned().unwrap();
    let original = role();
    let account = snapshot(&original);
    let plan = resume::plan(catalog, &account, &original, LANDING, 0).unwrap();
    assert!(plan.attempted);
    assert_eq!(resume::read(&plan.next), Some(LANDING));
    let mut expected = original.state().unwrap();
    expected["last_public_town"] = json!(LANDING);
    assert_eq!(plan.next.state().unwrap(), expected);
    let mut header = plan.next.clone();
    header.state_json = original.state_json.clone();
    assert_eq!(header, original);
    assert_eq!(account.characters, vec![original]);
    assert_eq!(account.revision, 7);

    let fresh = snapshot(&plan.next);
    let repeated = resume::plan(catalog, &fresh, &plan.next, LANDING, 0).unwrap();
    assert!(!repeated.attempted);
    assert_eq!(repeated.next, plan.next);
}

#[test]
fn outside_public_catalog_or_ineligible_role_never_stages_landing() {
    let catalog = TownResumeCatalog::pinned().unwrap();
    let original = role();
    for target in [
        Position { x: 19, ..LANDING },
        Position { x: 873, ..LANDING },
        Position { y: 199, ..LANDING },
        Position { y: 343, ..LANDING },
        Position { dir: 8, ..LANDING },
        Position {
            town: 38,
            area: 1,
            ..LANDING
        },
        Position {
            area: u32::MAX,
            ..LANDING
        },
    ] {
        let plan = resume::plan(catalog, &snapshot(&original), &original, target, 0).unwrap();
        assert!(!plan.attempted);
        assert_eq!(plan.next, original);
    }
    let low = CharacterRecord {
        level: 80,
        ..original.clone()
    };
    let no_quest = CharacterRecord {
        state_json: json!({"completed_quests":[]}).to_string(),
        ..original
    };
    for row in [low, no_quest] {
        let plan = resume::plan(catalog, &snapshot(&row), &row, LANDING, 0).unwrap();
        assert!(!plan.attempted);
        assert_eq!(plan.next, row);
    }
}

#[test]
fn stale_or_foreign_rows_cannot_stage_a_public_landing() {
    let catalog = TownResumeCatalog::pinned().unwrap();
    let original = role();
    let authority = snapshot(&original);
    let stale = CharacterRecord {
        state_json: format!(" {}", original.state_json),
        ..original.clone()
    };
    assert!(matches!(
        resume::plan(catalog, &authority, &stale, LANDING, 0),
        Err(StoreError::RevisionConflict)
    ));
    let foreign = CharacterRecord {
        account_id: "unrelated-synthetic-owner".into(),
        ..original.clone()
    };
    let mut inconsistent = authority.clone();
    inconsistent.characters.push(foreign.clone());
    assert!(matches!(
        resume::plan(catalog, &inconsistent, &foreign, LANDING, 0),
        Err(StoreError::InvalidRecord)
    ));
    assert_eq!(authority.characters, vec![original]);
}

#[test]
fn remembered_position_requires_current_eligibility_on_room_exit() {
    let catalog = TownResumeCatalog::pinned().unwrap();
    let original = role();
    let row = resume::plan(catalog, &snapshot(&original), &original, LANDING, 0)
        .unwrap()
        .next;
    let runtime = Runtime {
        phase: "Town".into(),
        position: FALLBACK,
        in_login_room: true,
        seria_entry_town: 38,
    };
    let exit = resume::exit_seria(catalog, &row, &runtime, POLICY).unwrap();
    assert_eq!(exit.town, LANDING.town);
    assert!(catalog.allowed(&row, exit).unwrap());

    assert_eq!(
        resume::exit_seria(
            catalog,
            &row,
            &runtime,
            Policy {
                channel_type: 0,
                ..POLICY
            }
        )
        .unwrap(),
        FALLBACK
    );
    let lowered = CharacterRecord {
        level: 80,
        ..row.clone()
    };
    assert_eq!(
        resume::exit_seria(catalog, &lowered, &runtime, POLICY).unwrap(),
        FALLBACK
    );
    let unrelated_room = Runtime {
        in_login_room: false,
        ..runtime
    };
    assert_eq!(
        resume::exit_seria(catalog, &row, &unrelated_room, POLICY).unwrap(),
        FALLBACK
    );
}
