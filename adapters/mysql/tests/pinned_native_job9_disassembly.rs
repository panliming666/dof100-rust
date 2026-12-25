//! Actual isolated C19/C26 role-account-world atomicity. Synthetic host only.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath,
    native_shared_materials::{SharedMaterialKind, SharedMaterialScope},
    native_starter_equipment::StarterWearSlot,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9DisassemblyRepository as Repo,
    MysqlPinnedJob9StageRepository as Stage, MysqlPinnedSkillError as E,
    SyntheticMysqlPinnedDisassemblyConfig, SyntheticSqlJob9TutorialSession,
    SyntheticSqlStarterSelection,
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
use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(16001))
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
) -> Result<SyntheticMysqlPinnedDisassemblyConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema16 disposable marker");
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
    SyntheticMysqlPinnedDisassemblyConfig::new(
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

fn finish(repo: &Stage, who: u64, run: u64) -> SyntheticSqlJob9TutorialSession<'_> {
    let host = repo.observe_trusted_creation_list(owner(who)).unwrap();
    let selected = repo
        .observe_tutorial_selection(owner(who), &host, 0)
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
    repo: &Repo,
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
fn move_once(repo: &Repo, who: AccountId, role: CharacterId, generation: u64) {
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
    repo: &Repo,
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
fn seed(repo: &Repo) {
    let stage = repo.stage_fixture();
    let genesis = stage.observe_shared_document().unwrap();
    stage.commit_shared_genesis(&genesis).unwrap();
    create(stage, owner(1), b"First", id(100), 0);
    create(stage, owner(5), b"Other", id(101), 0);
    let _session = finish(stage, 1, 7);
    move_once(repo, owner(1), id(100), 1);
}

#[test]
#[ignore = "requires disposable schema16 both activity flags disabled"]
fn mysql_pinned_job9_disassembly_contract() {
    assert_eq!(
        config(Some("86"), false).err(),
        Some(E::StageUnsupportedScope)
    );
    assert!(Repo::open(config(None, true).unwrap()).is_err());
    let repo = open();
    seed(&repo);
    let a = owner(1);
    let b = owner(5);
    let stage = repo.stage_fixture();
    let selected = select(&repo, a, id(100), 25, 2);
    let gate = trusted(&repo, a, id(100), 2);
    let before = repo.observe_role(a, id(100)).unwrap();
    let wallet_a = stage.observe_account(a).unwrap();
    let roll = TrustedStarterDisassemblyRoll {
        colorless_quantity: 6,
    };
    assert!(
        repo.disassemble_starter(&selected, gate, &[0], roll)
            .is_err()
    );
    assert!(
        repo.disassemble_starter(
            &selected,
            gate,
            &STARTER_DISASSEMBLY_C26_BODY,
            TrustedStarterDisassemblyRoll {
                colorless_quantity: 11
            }
        )
        .is_err()
    );
    let mut invalid = gate;
    invalid.selection.owner = b;
    assert!(
        repo.disassemble_starter(&selected, invalid, &STARTER_DISASSEMBLY_C26_BODY, roll)
            .is_err()
    );
    invalid = gate;
    invalid.source_unlocked = false;
    assert!(
        repo.disassemble_starter(&selected, invalid, &STARTER_DISASSEMBLY_C26_BODY, roll)
            .is_err()
    );
    assert_eq!(repo.observe_role(a, id(100)).unwrap(), before);
    assert_eq!(stage.observe_account(a).unwrap(), wallet_a);
    let receipt = repo
        .disassemble_starter(&selected, gate, &STARTER_DISASSEMBLY_C26_BODY, roll)
        .unwrap();
    // Trusted synthetic server draw6, deliberately different from the
    // C# observation9. The original ACK reports each grant, not the pool.
    assert_eq!(
        receipt.ack_body(),
        &[
            1, 1, 9, 0, 0, 255, 255, 2, 0x6f, 1, 0xdd, 0x0b, 0, 0, 6, 0, 0, 0, 0x71, 1, 0x93, 0x1d,
            0x9a, 0, 1, 0, 0, 0,
        ]
    );
    let done = receipt.current();
    assert_eq!(done.role_revision(), 26);
    assert_eq!(done.equipment().len(), 5);
    assert_eq!(
        done.materials().scope(),
        SharedMaterialScope {
            realm: realm(),
            owner: a,
            revision: 1
        }
    );
    assert_eq!(
        done.materials().quantity(SharedMaterialKind::ColorlessCube),
        6
    );
    assert_eq!(done.materials().quantity(SharedMaterialKind::CommonSoul), 1);
    assert_eq!(
        done.materials()
            .rows()
            .iter()
            .filter(|r| r.quantity > 0)
            .count(),
        2
    );
    let consumed = done.consumed().unwrap();
    assert_eq!(consumed.consumed().item.get(), 400180181);
    assert_eq!(
        consumed.next_instance(),
        before.moved().unwrap().live_starter().next_instance()
    );
    assert_eq!(&repo.observe_role(a, id(100)).unwrap(), done);
    assert!(
        repo.disassemble_starter(&selected, gate, &STARTER_DISASSEMBLY_C26_BODY, roll)
            .is_err()
    );
    assert_eq!(&repo.observe_role(a, id(100)).unwrap(), done);
    let after = stage.observe_account(a).unwrap();
    assert_eq!(after.world_revision, wallet_a.world_revision + 1);
    assert_eq!(after.wallet, wallet_a.wallet);
    assert_eq!(
        stage.observe_native_roster(a).unwrap().rows[0].worn.len(),
        5
    );
    assert!(repo.observe_role(b, id(100)).is_err());

    // Sequential sibling birth after consumed state is decoded by full scan.
    create(stage, a, b"Second", id(102), 1);
    let sibling = repo.observe_role(a, id(102)).unwrap();
    assert_eq!(sibling.materials(), done.materials());
    assert_eq!(sibling.equipment().len(), 6);
    assert_eq!(
        repo.observe_role(b, id(101))
            .unwrap()
            .materials()
            .scope()
            .revision,
        0
    );
    // Second owner's actual valid move, then test-only SQL trigger rejects
    // the role publication AFTER account material UPDATE. No partial credit.
    let _session = finish(stage, 5, 8);
    move_once(&repo, b, id(101), 3);
    let reject = select(&repo, b, id(101), 25, 4);
    let gate_b = trusted(&repo, b, id(101), 4);
    let before_b = repo.observe_role(b, id(101)).unwrap();
    let account_b = stage.observe_account(b).unwrap();
    assert!(
        repo.disassemble_starter(
            &reject,
            gate_b,
            &STARTER_DISASSEMBLY_C26_BODY,
            TrustedStarterDisassemblyRoll {
                colorless_quantity: 5
            }
        )
        .is_err()
    );
    assert_eq!(repo.observe_role(b, id(101)).unwrap(), before_b);
    assert_eq!(stage.observe_account(b).unwrap(), account_b);
    assert_eq!(
        repo.observe_role(a, id(102)).unwrap().materials(),
        done.materials()
    );
    println!("MYSQL84_V16_STARTER_MATERIAL_ATOMIC_PASS");
    println!("MYSQL84_V16_STARTER_C26_COMMITTED_ACK_PASS");
}

#[test]
#[ignore = "requires completed contract and actual isolated mysqld restart"]
fn mysql_pinned_job9_disassembly_restart() {
    let repo = open();
    let a = owner(1);
    let b = owner(5);
    let done = repo.observe_role(a, id(100)).unwrap();
    let sibling = repo.observe_role(a, id(102)).unwrap();
    let failed = repo.observe_role(b, id(101)).unwrap();
    assert_eq!(done.role_revision(), 26);
    assert_eq!(done.equipment().len(), 5);
    assert_eq!(done.materials(), sibling.materials());
    assert_eq!(
        done.materials().quantity(SharedMaterialKind::ColorlessCube),
        6
    );
    assert_eq!(done.materials().quantity(SharedMaterialKind::CommonSoul), 1);
    assert_eq!(failed.role_revision(), 25);
    assert_eq!(failed.materials().scope().revision, 0);
    assert!(failed.materials().rows().iter().all(|r| r.quantity == 0));
    assert_eq!(failed.equipment().len(), 6);
    assert_eq!(
        repo.stage_fixture()
            .observe_account(a)
            .unwrap()
            .wallet
            .unwrap()
            .amount(),
        0
    );
    assert_eq!(
        repo.stage_fixture()
            .observe_account(b)
            .unwrap()
            .wallet
            .unwrap()
            .amount(),
        i32::MAX
    );
    println!("MYSQL84_V16_STARTER_MATERIAL_RESTART_PASS");
}

#[test]
#[ignore = "requires independent fresh schema16 fixture with activity2520 enabled"]
fn mysql_pinned_job9_disassembly_active_reject() {
    let repo = open();
    seed(&repo);
    let a = owner(1);
    let before = repo.observe_role(a, id(100)).unwrap();
    let account = repo.stage_fixture().observe_account(a).unwrap();
    let selected = select(&repo, a, id(100), 25, 2);
    assert_eq!(
        repo.disassemble_starter(
            &selected,
            trusted(&repo, a, id(100), 2),
            &STARTER_DISASSEMBLY_C26_BODY,
            TrustedStarterDisassemblyRoll {
                colorless_quantity: 5
            }
        )
        .err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(repo.observe_role(a, id(100)).unwrap(), before);
    assert_eq!(repo.stage_fixture().observe_account(a).unwrap(), account);
    println!("MYSQL84_V16_STARTER_MATERIAL_ACTIVE_REJECT_PASS");
}
