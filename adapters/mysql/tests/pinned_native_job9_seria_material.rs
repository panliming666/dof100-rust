//! Actual disposable schema18 earned-pool C21 and restart. No live host.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath,
    native_shared_materials::SharedMaterialKind,
    native_starter_equipment::StarterWearSlot,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9DisassemblyRepository as StarterRepo,
    MysqlPinnedJob9SeriaMaterialRepository as Repo, MysqlPinnedJob9StageRepository as Stage,
    MysqlPinnedSkillError as E, SyntheticMysqlPinnedSeriaMaterialConfig,
    SyntheticSqlJob9TutorialSession, SyntheticSqlStarterSelection,
    TrustedSyntheticSeriaMaterialExchange,
};
use dof100_server::HostContentStageConfig;
use dof100_storage::{
    native_pinned_job9_starter_disassembly::{
        STARTER_DISASSEMBLY_C26_BODY, TrustedNativeStarterDisassembly,
        TrustedStarterDisassemblyRoll,
    },
    native_pinned_job9_town_move_codec::TrustedNativeJob9TownMove,
    native_pinned_job9_tutorial_codec::TrustedJob9TutorialLoad,
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf, sync::Barrier};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(18001))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config(
    stage: Option<&str>,
    wrong_marker: bool,
) -> Result<SyntheticMysqlPinnedSeriaMaterialConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema18 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    if wrong_marker {
        marker[0] ^= 1;
        if marker == [0; 16] {
            marker[1] = 1;
        }
    }
    SyntheticMysqlPinnedSeriaMaterialConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open(config(None, false).unwrap()).unwrap()
}
fn body(name: &[u8]) -> Vec<u8> {
    let mut b = vec![9];
    b.extend((name.len() as u32).to_le_bytes());
    b.extend(name);
    b.extend([0, 0, 255, 0]);
    b.extend(1u32.to_le_bytes());
    b
}
fn create(repo: &Stage, who: AccountId, name: &[u8], expected: CharacterId, slot: u8) {
    let host = repo.observe_trusted_creation_list(who).unwrap();
    let C5::Committed(done) = repo.create(who, &host, &body(name), NOW).unwrap() else {
        panic!("actual C5");
    };
    assert_eq!(done.current().role().identity().id, expected);
    assert_eq!(done.current().role().identity().name.raw(), name);
    assert_eq!(done.current().role().identity().slot, slot);
    assert_eq!(done.current().role().revision(), 0);
}

fn finish(repo: &Stage, who: u64, run: u64, index: u16) -> SyntheticSqlJob9TutorialSession<'_> {
    let host = repo.observe_trusted_creation_list(owner(who)).unwrap();
    let selected = repo
        .observe_tutorial_selection(owner(who), &host, index)
        .unwrap();
    let (mut session, start) = repo
        .start_synthetic_tutorial(owner(who), &selected, nz(run))
        .unwrap();
    assert_eq!(start.current().role().revision(), 1);
    for room in ordinary_tutorial(9).unwrap().rooms {
        let loaded = TrustedJob9TutorialLoad {
            scope: session.scope(),
            expected_revision: session.local_revision(),
            map: room.map,
            x: room.x,
            y: room.y,
        };
        assert!(
            repo.observe_synthetic_loaded(&mut session, loaded)
                .unwrap()
                .changes_state()
        );
        for &actor in room.enemies {
            let death = TrustedJob9TutorialDeath {
                scope: session.scope(),
                expected_revision: session.local_revision(),
                map: room.map,
                actor,
            };
            let r = repo.observe_synthetic_death(&mut session, death).unwrap();
            assert_eq!(r.progression().unwrap().applied_character_exp, 78);
        }
    }
    assert_eq!(
        repo.observe_c475_after_complete(&session)
            .unwrap()
            .applied_character_exp,
        0
    );
    session
}

fn select(
    repo: &StarterRepo,
    owner: AccountId,
    role: CharacterId,
    revision: u64,
    generation: u64,
) -> SyntheticSqlStarterSelection<'_> {
    let stage = repo.stage_fixture();
    let issued = stage.observe_trusted_creation_list(owner).unwrap();
    repo.observe_selection(
        owner,
        &issued,
        0,
        selection(owner, role, revision),
        nz(generation),
    )
    .unwrap()
}
fn selection(owner: AccountId, character: CharacterId, revision: u64) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: realm(),
        owner,
        character,
        expected_role_revision: revision,
    }
}
fn move_once(repo: &StarterRepo, who: AccountId, role: CharacterId, generation: u64) {
    let start = repo.stage_fixture().load_role(who, role).unwrap();
    assert_eq!(start.role().revision(), 24);
    assert_eq!(start.role().live_progression().total_exp(), 1248);
    let value = start.role().live_starter();
    let source = BirthEquipmentPosition::Worn(StarterWearSlot::Shoulder);
    let gear = value
        .instances()
        .iter()
        .find(|gear| gear.position == source)
        .unwrap();
    assert_eq!(gear.item.get(), 400180181);
    let request = StarterMoveRequest {
        scope: value.scope(),
        local_id: gear.local_id,
        item: gear.item,
        source,
        target: StarterMoveTarget::AutoBag,
    };
    let selected = select(repo, who, role, 24, generation);
    let trusted = TrustedNativeJob9TownMove {
        selection: selection(who, role, 24),
        selection_generation: nz(generation),
        entry_revision: 0,
        town: 38,
        area: 0,
        ready: true,
        no_active_run: true,
    };
    let before = repo.observe_role(who, role).unwrap();
    let account = repo.stage_fixture().observe_account(who).unwrap();
    let moved = repo.move_starter(&selected, trusted, request).unwrap();
    assert_eq!(moved.role_revision(), 25);
    assert_eq!(moved.equipment().len(), 6);
    assert_eq!(moved.materials(), before.materials());
    assert_eq!(
        moved.moved().unwrap().movement().to,
        BirthEquipmentPosition::Bag(9)
    );
    assert_eq!(repo.observe_role(who, role).unwrap(), moved);
    assert!(repo.move_starter(&selected, trusted, request).is_err());
    let after = repo.stage_fixture().observe_account(who).unwrap();
    assert_eq!(after.world_revision, account.world_revision + 1);
    assert_eq!(after.wallet, account.wallet);
}
fn trusted(
    repo: &StarterRepo,
    who: AccountId,
    role: CharacterId,
    generation: u64,
) -> TrustedNativeStarterDisassembly {
    let scope = repo.observe_role(who, role).unwrap().materials().scope();
    TrustedNativeStarterDisassembly {
        selection: selection(who, role, 25),
        selection_generation: nz(generation),
        expected_material_scope: scope,
        entry_revision: 0,
        town: 40,
        area: 1,
        npc: 11,
        ready: true,
        no_active_run: true,
        area_report_confirmed: true,
        source_unlocked: true,
        crystal_slot_unlocked: true,
        soul_slot_unlocked: true,
    }
}

fn exchange_body(item: u32, quantity: u32) -> [u8; 17] {
    let mut body = [0; 17];
    body[0..4].copy_from_slice(&item.to_le_bytes());
    body[4..8].copy_from_slice(&quantity.to_le_bytes());
    body[8..12].copy_from_slice(&15u32.to_le_bytes());
    body[12..16].copy_from_slice(&2u32.to_le_bytes());
    body
}

fn seria_selection(
    repo: &Repo,
    who: AccountId,
    role: CharacterId,
    revision: u64,
    index: u16,
    generation: u64,
) -> SyntheticSqlStarterSelection<'_> {
    let host = repo
        .starter_fixture()
        .stage_fixture()
        .observe_trusted_creation_list(who)
        .unwrap();
    repo.observe_seria_selection(
        who,
        &host,
        index,
        selection(who, role, revision),
        nz(generation),
    )
    .unwrap()
}

fn seria_gate(
    repo: &Repo,
    who: AccountId,
    role: CharacterId,
    revision: u64,
    generation: u64,
) -> TrustedSyntheticSeriaMaterialExchange {
    TrustedSyntheticSeriaMaterialExchange {
        selection: selection(who, role, revision),
        selection_generation: nz(generation),
        material_scope: repo
            .starter_fixture()
            .observe_role(who, role)
            .unwrap()
            .materials()
            .scope(),
        town: 38,
        area: 1,
        ready: true,
        no_active_run: true,
        area_report_confirmed: true,
        normal_channel: true,
        no_special_party: true,
        source_unlocked: true,
        target_unlocked: true,
    }
}

#[test]
#[ignore = "requires dedicated schema18 ordinary shared material fixture"]
fn mysql_pinned_job9_seria_material_contract() {
    assert_eq!(
        config(Some("86"), false).err(),
        Some(E::StageUnsupportedScope)
    );
    assert!(Repo::open(config(None, true).unwrap()).is_err());
    let repo = open();
    let starter = repo.starter_fixture();
    let stage = starter.stage_fixture();
    let a = owner(1);
    let b = owner(5);
    let genesis = stage.observe_shared_document().unwrap();
    stage.commit_shared_genesis(&genesis).unwrap();
    create(stage, a, b"First", id(100), 0);
    create(stage, b, b"Other", id(101), 0);
    let _completed = finish(stage, 1, 7, 0);
    move_once(starter, a, id(100), 1);
    let selected = select(starter, a, id(100), 25, 2);
    let earned = starter
        .disassemble_starter(
            &selected,
            trusted(starter, a, id(100), 2),
            &STARTER_DISASSEMBLY_C26_BODY,
            TrustedStarterDisassemblyRoll {
                colorless_quantity: 10,
            },
        )
        .unwrap();
    let origin = earned.current();
    assert_eq!(
        origin
            .materials()
            .quantity(SharedMaterialKind::ColorlessCube),
        10
    );
    assert_eq!(
        origin.materials().quantity(SharedMaterialKind::CommonSoul),
        1
    );
    assert_eq!(origin.materials().scope().revision, 1);

    let first = seria_selection(&repo, a, id(100), 26, 0, 3);
    let gate = seria_gate(&repo, a, id(100), 26, 3);
    let before = starter.observe_role(a, id(100)).unwrap();
    let account = stage.observe_account(a).unwrap();
    // Wrong scope, unsupported request and locked target cannot write.
    let mut wrong = gate;
    wrong.area = 0;
    assert!(
        repo.exchange_c21(&first, wrong, &exchange_body(3033, 1))
            .is_err()
    );
    wrong = gate;
    wrong.source_unlocked = false;
    assert!(
        repo.exchange_c21(&first, wrong, &exchange_body(3033, 1))
            .is_err()
    );
    wrong = gate;
    wrong.target_unlocked = false;
    assert!(
        repo.exchange_c21(&first, wrong, &exchange_body(3033, 1))
            .is_err()
    );
    wrong = gate;
    wrong.selection.owner = b;
    assert!(
        repo.exchange_c21(&first, wrong, &exchange_body(3033, 1))
            .is_err()
    );
    wrong = gate;
    wrong.material_scope.owner = b;
    assert!(
        repo.exchange_c21(&first, wrong, &exchange_body(3033, 1))
            .is_err()
    );
    assert!(
        repo.exchange_c21(&first, gate, &exchange_body(3037, 1))
            .is_err()
    );
    assert!(
        repo.exchange_c21(&first, gate, &exchange_body(3033, 0))
            .is_err()
    );
    assert!(repo.exchange_c21(&first, gate, &[0]).is_err());
    assert_eq!(starter.observe_role(a, id(100)).unwrap(), before);
    assert_eq!(stage.observe_account(a).unwrap(), account);

    // The fixture-only world write fault happens AFTER the account update.
    assert_eq!(
        repo.exchange_c21(&first, gate, &exchange_body(3036, 1))
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(starter.observe_role(a, id(100)).unwrap(), before);
    assert_eq!(stage.observe_account(a).unwrap(), account);

    // Same stale selected-role snapshot used in two calls, deliberately not
    // two simultaneously valid live roles. Real realm lock/CAS allows one.
    let barrier = Barrier::new(2);
    let (one, two) = std::thread::scope(|s| {
        let left = s.spawn(|| {
            barrier.wait();
            repo.exchange_c21(&first, gate, &exchange_body(3033, 1))
        });
        let right = s.spawn(|| {
            barrier.wait();
            repo.exchange_c21(&first, gate, &exchange_body(3034, 1))
        });
        (left.join().unwrap(), right.join().unwrap())
    });
    assert_eq!(usize::from(one.is_ok()) + usize::from(two.is_ok()), 1);
    let stored = starter.observe_role(a, id(100)).unwrap();
    assert_eq!(stored.role_revision(), 26);
    assert_eq!(stored.equipment(), before.equipment());
    assert_eq!(stored.consumed(), before.consumed());
    assert_eq!(stored.materials().scope().revision, 2);
    assert_eq!(
        stored
            .materials()
            .quantity(SharedMaterialKind::ColorlessCube),
        5
    );
    assert_eq!(
        stored.materials().quantity(SharedMaterialKind::Cube3033)
            + stored.materials().quantity(SharedMaterialKind::Cube3034),
        1
    );
    assert_eq!(
        stage.observe_account(a).unwrap().world_revision,
        account.world_revision + 1
    );
    assert_eq!(stage.observe_account(a).unwrap().wallet, account.wallet);
    assert!(
        repo.exchange_c21(&first, gate, &exchange_body(3033, 1))
            .is_err()
    );
    assert_eq!(starter.observe_role(a, id(100)).unwrap(), stored);

    // Sequential sibling has its own full tutorial and actual scoped role.
    // No copied material balances or fabricated wallet.
    create(stage, a, b"Second", id(102), 1);
    let _second_completed = finish(stage, 1, 8, 1);
    let sibling_before = starter.observe_role(a, id(102)).unwrap();
    assert_eq!(sibling_before.role_revision(), 24);
    assert_eq!(sibling_before.materials(), stored.materials());
    assert_eq!(sibling_before.equipment().len(), 6);
    let second = seria_selection(&repo, a, id(102), 24, 1, 4);
    let gate_b = seria_gate(&repo, a, id(102), 24, 4);
    let b_before = stage.observe_account(a).unwrap();
    let exhausted = repo
        .exchange_c21(&second, gate_b, &exchange_body(3035, 1))
        .unwrap();
    assert_eq!(exhausted.role_revision(), 24);
    assert_eq!(exhausted.equipment(), sibling_before.equipment());
    assert_eq!(exhausted.materials().scope().revision, 3);
    assert_eq!(
        exhausted
            .materials()
            .quantity(SharedMaterialKind::ColorlessCube),
        0
    );
    assert_eq!(
        exhausted.materials().quantity(SharedMaterialKind::Cube3035),
        1
    );
    assert_eq!(
        exhausted
            .materials()
            .quantity(SharedMaterialKind::CommonSoul),
        1
    );
    assert_eq!(
        starter.observe_role(a, id(100)).unwrap().materials(),
        exhausted.materials()
    );
    assert_eq!(
        stage.observe_account(a).unwrap().world_revision,
        b_before.world_revision + 1
    );
    assert_eq!(stage.observe_account(a).unwrap().wallet, b_before.wallet);
    // Fresh selection cannot consume empty actual pool; old snapshot fails too.
    let empty = seria_selection(&repo, a, id(102), 24, 1, 5);
    let empty_gate = seria_gate(&repo, a, id(102), 24, 5);
    assert!(
        repo.exchange_c21(&empty, empty_gate, &exchange_body(3033, 1))
            .is_err()
    );
    assert!(
        repo.exchange_c21(&second, gate_b, &exchange_body(3035, 1))
            .is_err()
    );
    assert_eq!(starter.observe_role(a, id(102)).unwrap(), exhausted);
    let outsider = starter.observe_role(b, id(101)).unwrap();
    assert!(outsider.materials().rows().iter().all(|r| r.quantity == 0));
    assert!(starter.observe_role(b, id(100)).is_err());
    println!("MYSQL84_V18_SHARED_SERIA_EXCHANGE_PASS");
}

#[test]
#[ignore = "requires completed schema18 fixture and real isolated mysqld restart"]
fn mysql_pinned_job9_seria_material_restart() {
    let repo = open();
    let starter = repo.starter_fixture();
    let a = owner(1);
    let b = owner(5);
    let first = starter.observe_role(a, id(100)).unwrap();
    let sibling = starter.observe_role(a, id(102)).unwrap();
    let outsider = starter.observe_role(b, id(101)).unwrap();
    assert_eq!((first.role_revision(), first.equipment().len()), (26, 5));
    assert_eq!(
        (sibling.role_revision(), sibling.equipment().len()),
        (24, 6)
    );
    assert_eq!(first.materials(), sibling.materials());
    let pool = first.materials();
    assert_eq!(pool.scope().revision, 3);
    assert_eq!(pool.quantity(SharedMaterialKind::ColorlessCube), 0);
    assert_eq!(
        pool.quantity(SharedMaterialKind::Cube3033) + pool.quantity(SharedMaterialKind::Cube3034),
        1
    );
    assert_eq!(pool.quantity(SharedMaterialKind::Cube3035), 1);
    assert_eq!(pool.quantity(SharedMaterialKind::Cube3036), 0);
    assert_eq!(pool.quantity(SharedMaterialKind::CommonSoul), 1);
    assert!(outsider.materials().rows().iter().all(|r| r.quantity == 0));
    let empty = seria_selection(&repo, a, id(102), 24, 1, 6);
    let gate = seria_gate(&repo, a, id(102), 24, 6);
    assert!(
        repo.exchange_c21(&empty, gate, &exchange_body(3033, 1))
            .is_err()
    );
    assert_eq!(starter.observe_role(a, id(102)).unwrap(), sibling);
    println!("MYSQL84_V18_SHARED_SERIA_RESTART_PASS");
}
