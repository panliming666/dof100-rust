use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
};
use dof100_server::{NativeCreation5Outcome, NativeCreation5Service};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthRepository, MemoryPinnedTutorialStart, PinnedFreshRoleDeletionRequest,
    SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn owner() -> AccountId {
    AccountId::new(1).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::MIN)
}

fn create(
    repo: &MemoryNativeBirthRepository,
    name: &[u8],
    job: u8,
) -> Box<dof100_server::CommittedNativeCreation5> {
    let service = NativeCreation5Service::new(repo);
    let selection = service
        .observe_trusted_character_list(realm(), PROFILE, owner())
        .unwrap();
    let mut body = vec![job];
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    body.extend([0, 0, 255, 0, 0, 0, 0, 0]);
    let NativeCreation5Outcome::Committed(created) =
        service.create(owner(), &selection, &body, NOW).unwrap()
    else {
        panic!("actual commit required");
    };
    created
}

fn expected_row(index: u16, name: &[u8], job: u8, level: u8, worn: &[(u8, u32)]) -> Vec<u8> {
    let mut bytes = index.to_le_bytes().to_vec();
    bytes.extend((name.len() as u32).to_le_bytes());
    bytes.extend(name);
    bytes.extend([0, 0, job, 0, level, 0, 0, worn.len() as u8]);
    for &(actor, template) in worn {
        bytes.push(actor);
        bytes.extend(template.to_le_bytes());
        bytes.extend([0; 20]);
    }
    let mut footer = [0; 68];
    footer[36] = 4;
    footer[63] = 1;
    bytes.extend(footer);
    bytes
}

#[test]
fn same_publication_ack_and_full_live_roster_preserve_orders_names_level_and_moved_wear() {
    let repo = MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(),
            world_revision: 8,
            next_id: 100,
            configured_max: 5,
            accounts: vec![SyntheticBirthAccount {
                owner: owner(),
                roster_revision: 10,
                wallet: Some(SyntheticCeraSeed {
                    amount: 1200,
                    revision: 7,
                }),
            }],
        },
        PROFILE,
    )
    .unwrap();
    let first = create(&repo, b"Gap", 1);
    let older = create(&repo, CJK, 1);
    let old_id = older.receipt().role().identity().id;
    let mut tutorial = repo
        .start_pinned_tutorial(
            owner(),
            MemoryPinnedTutorialStart {
                realm: realm(),
                profile_id: PROFILE.to_owned(),
                character: old_id,
                expected_role_revision: 0,
                run: NonZeroU64::MIN,
                dungeon: 7114,
            },
        )
        .unwrap();
    let first_room = tutorial.route().rooms[0];
    tutorial
        .observe_loaded(tutorial.scope(), first_room.map, first_room.x, first_room.y)
        .unwrap();
    let boss = tutorial
        .route()
        .rooms
        .iter()
        .find(|room| room.map == tutorial.route().boss_map)
        .unwrap();
    tutorial
        .observe_loaded(tutorial.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    tutorial
        .observe_settlement(tutorial.scope(), boss.map, boss.enemies)
        .unwrap();
    let settled = repo
        .commit_pinned_tutorial(realm(), PROFILE, owner(), &tutorial)
        .unwrap();
    repo.commit_pinned_tutorial_level2(realm(), PROFILE, owner(), &tutorial, &settled)
        .unwrap();
    tutorial.plan_memory_return(&settled).unwrap();
    let selected = repo
        .select_pinned_starter_role(realm(), PROFILE, owner(), old_id, 2)
        .unwrap();
    let assets = selected.role().live_starter();
    let weapon = assets.instances()[0];
    repo.commit_pinned_starter_move(
        realm(),
        PROFILE,
        owner(),
        &selected,
        StarterMoveRequest {
            scope: assets.scope(),
            local_id: weapon.local_id,
            item: weapon.item,
            source: weapon.position,
            target: StarterMoveTarget::AutoBag,
        },
    )
    .unwrap();

    let account = repo
        .observe_pinned_account(realm(), PROFILE, owner())
        .unwrap();
    let identity = first.receipt().role().identity();
    let deletion = repo
        .select_pinned_fresh_deletion(
            owner(),
            &PinnedFreshRoleDeletionRequest {
                realm: realm(),
                profile_id: PROFILE.to_owned(),
                character: identity.id,
                exact_name: identity.name.clone(),
                expected_world_revision: account.world_revision(),
                expected_roster_revision: account.roster_revision(),
                expected_role_revision: 0,
            },
        )
        .unwrap();
    repo.commit_pinned_fresh_deletion(realm(), PROFILE, owner(), &deletion)
        .unwrap();
    let new = create(&repo, NON_BMP, 1);
    let receipt = new.receipt();
    assert_eq!(receipt.role().identity().id, CharacterId::new(102).unwrap());
    assert_eq!(receipt.roster_index(), 0);
    let mut ack = vec![1, 0, 0, 4, 0, 0, 0];
    ack.extend(NON_BMP);
    assert_eq!(new.ack().encode(), ack);
    let snapshot = receipt.live_roster();
    snapshot.validate().unwrap();
    assert_eq!(snapshot.configured_slots, 5);
    assert_eq!(snapshot.world_revision, receipt.account().world_revision());
    assert_eq!(
        snapshot.roster_revision,
        receipt.account().roster_revision()
    );
    assert_eq!(snapshot.rows.len(), 2);
    assert_eq!(snapshot.rows[0].identity.name.raw(), NON_BMP);
    assert_eq!(snapshot.rows[1].identity.name.raw(), CJK);
    assert_eq!(snapshot.rows[0].level, 1);
    assert_eq!(snapshot.rows[1].level, 2);
    assert_eq!(snapshot.rows[1].role_revision, 3);
    assert_eq!(snapshot.rows[1].identity.id, old_id);
    // Same original job1 branch0 plan for both, but the older player's actual weapon is in bag.
    let expected_full = [
        (12, 102040571),
        (14, 10400),
        (15, 14400),
        (16, 12400),
        (17, 18400),
        (18, 16400),
    ];
    assert_eq!(snapshot.rows[0].worn, expected_full);
    assert_eq!(snapshot.rows[1].worn, expected_full[1..]);
    let mut expected = vec![2, 2, 5, 5, 0, 5, 0, 2, 0, 0, 0, 0, 0, 2, 0];
    expected.extend(expected_row(0, NON_BMP, 1, 1, &expected_full));
    expected.extend(expected_row(1, CJK, 1, 2, &expected_full[1..]));
    expected.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(new.roster().encode_body(), expected);
    assert_eq!(receipt.account().wallet(), account.wallet());
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner())
            .unwrap(),
        *receipt.account()
    );
    // A later successful mutation cannot change an earlier sealed response snapshot.
    assert_eq!(older.receipt().live_roster().rows[1].level, 1);
    assert_eq!(older.receipt().live_roster().rows[1].worn, expected_full);
    assert_eq!(first.receipt().live_roster().rows.len(), 1);
}
