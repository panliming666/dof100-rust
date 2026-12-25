//! Pure canonical role observations; not actual MySQL/live delivery.
use dof100_domain::{
    AccountId, NativeRealmKey,
    content_stage::ContentStage,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_disassembly_activity::{
        ActivitySnapshotCompleteness, ClosedDisassemblyActivityWitness,
        DisassemblyActivityObservation, DisassemblyActivityStamp, OriginalActivitySwitch,
        prove_closed_disassembly_activities,
    },
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind as K,
        SharedMaterialRow, SharedMaterialScope, VerifiedSeriaCubeExchange,
        plan_seria_cube_exchange,
    },
    native_starter_equipment::StarterWearSlot,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_job9_consumed_codec::{
        NativePinnedJob9ConsumedCodec, ValidatedNativePinnedJob9Consumed,
    },
    native_pinned_job9_starter_disassembly::{
        STARTER_DISASSEMBLY_C26_BODY, TrustedNativeStarterDisassembly,
        TrustedStarterDisassemblyRoll, plan_native_job9_starter_disassembly as plan,
    },
    native_pinned_job9_town_move_codec::{
        NativePinnedJob9TownMoveCodec, TrustedNativeJob9TownMove, ValidatedNativePinnedJob9TownMove,
    },
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn selection(p: &ValidatedNativePinnedJob9TutorialPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: p.identity().realm,
        owner: p.identity().owner,
        character: p.identity().id,
        expected_role_revision: p.revision(),
    }
}

use dof100_server::native_closed_starter_bag::{
    ClosedStarterMainBagError as BagError, ClosedStarterMainBagRole as Role,
    prepare_closed_starter_main_bag,
};
use dof100_wire::{InventoryNotification, MainBag13, MessageKey};

fn repo() -> MemoryNativeBirthRepository {
    let realm = NativeRealmKey::new(NonZeroU64::MIN);
    let owner = AccountId::new(1).unwrap();
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm,
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner,
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 0,
                    revision: 4,
                }),
            }],
        },
        PROFILE,
    )
    .unwrap()
}
fn fresh(
    store: &MemoryNativeBirthRepository,
    name: &[u8],
) -> ValidatedNativePinnedJob9TutorialPayload {
    let realm = NativeRealmKey::new(NonZeroU64::MIN);
    let owner = AccountId::new(1).unwrap();
    let account = store.observe_pinned_account(realm, PROFILE, owner).unwrap();
    let request = NativePinnedRosterRequest {
        realm,
        profile_id: PROFILE.into(),
        owner,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            name,
        )
        .unwrap(),
        job: 9,
        raw_branch: 0,
    };
    let proposal = store
        .plan_pinned_birth(owner, &request, 1766613600)
        .unwrap();
    let role = store
        .commit_pinned_birth(owner, &proposal, account.wallet())
        .unwrap()
        .role()
        .clone();
    let tutor = NativePinnedJob9TutorialCodec::new(nz(1), PROFILE).unwrap();
    let original = tutor.encode_fresh(&role).unwrap();
    tutor.decode(&original, role.identity(), 0).unwrap()
}
fn terminal(
    fresh: &ValidatedNativePinnedJob9TutorialPayload,
) -> (
    Vec<u8>,
    ValidatedNativePinnedJob9TutorialPayload,
    ValidatedNativePinnedJob9TutorialPayload,
) {
    let tutor = NativePinnedJob9TutorialCodec::new(nz(1), PROFILE).unwrap();
    let scope = NativeJob9TutorialScope {
        realm: fresh.identity().realm,
        owner: fresh.identity().owner,
        character: fresh.identity().id,
        run: nz(7),
    };
    let start = tutor
        .plan_event(fresh, selection(fresh), Event::Start(scope))
        .unwrap();
    let active = start.after().clone();
    let mut p = active.clone();
    let mut bytes = start.after_bytes().to_vec();
    for room in ordinary_tutorial(9).unwrap().rooms {
        let next = tutor
            .plan_event(
                &p,
                selection(&p),
                Event::Loaded(TrustedJob9TutorialLoad {
                    scope,
                    expected_revision: p.ledger().unwrap().revision(),
                    map: room.map,
                    x: room.x,
                    y: room.y,
                }),
            )
            .unwrap();
        p = next.after().clone();
        bytes = next.after_bytes().to_vec();
        for &actor in room.enemies {
            let next = tutor
                .plan_event(
                    &p,
                    selection(&p),
                    Event::Death(TrustedJob9TutorialDeath {
                        scope,
                        expected_revision: p.ledger().unwrap().revision(),
                        map: room.map,
                        actor,
                    }),
                )
                .unwrap();
            p = next.after().clone();
            bytes = next.after_bytes().to_vec();
        }
    }
    assert_eq!(p.revision(), 24);
    assert_eq!(p.live_progression().total_exp(), 1248);
    assert!(p.tutorial_finished());
    let terminal = tutor.decode(&bytes, p.identity(), p.revision()).unwrap();
    (bytes, terminal, active)
}

fn trusted(p: &ValidatedNativePinnedJob9TutorialPayload) -> TrustedNativeJob9TownMove {
    TrustedNativeJob9TownMove {
        selection: selection(p),
        selection_generation: nz(4),
        entry_revision: 0,
        town: 38,
        area: 0,
        ready: true,
        no_active_run: true,
    }
}

fn request(p: &ValidatedNativePinnedJob9TutorialPayload) -> StarterMoveRequest {
    let source = Position::Worn(StarterWearSlot::Shoulder);
    let shoulder = p
        .live_starter()
        .instances()
        .iter()
        .find(|row| row.position == source)
        .unwrap();
    StarterMoveRequest {
        scope: p.live_starter().scope(),
        local_id: shoulder.local_id,
        item: shoulder.item,
        source,
        target: StarterMoveTarget::AutoBag,
    }
}

fn moved(
    fresh: &ValidatedNativePinnedJob9TutorialPayload,
) -> (Vec<u8>, ValidatedNativePinnedJob9TownMove) {
    let (bytes, historical, _) = terminal(fresh);
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let proposal = codec
        .plan(
            &bytes,
            &historical,
            trusted(&historical),
            request(&historical),
        )
        .unwrap();
    (proposal.after_bytes().to_vec(), proposal.after().clone())
}

fn pool(
    before: &ValidatedNativePinnedJob9TownMove,
    revision: u64,
    cube: u32,
    soul: u32,
) -> SharedMaterialBalances {
    SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            realm: before.identity().realm,
            owner: before.identity().owner,
            revision,
        },
        &K::ALL.map(|kind| SharedMaterialRow {
            item: kind.item(),
            quantity: u64::from(match kind {
                K::ColorlessCube => cube,
                K::CommonSoul => soul,
                _ => 0,
            }),
        }),
    )
    .unwrap()
}

fn gate(
    before: &ValidatedNativePinnedJob9TownMove,
    materials: &SharedMaterialBalances,
) -> TrustedNativeStarterDisassembly {
    TrustedNativeStarterDisassembly {
        selection: NativePinnedLiveSelection {
            realm: before.identity().realm,
            owner: before.identity().owner,
            character: before.identity().id,
            expected_role_revision: before.revision(),
        },
        selection_generation: nz(6),
        expected_material_scope: materials.scope(),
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

fn roll(qty: u32) -> TrustedStarterDisassemblyRoll {
    TrustedStarterDisassemblyRoll {
        colorless_quantity: qty,
    }
}

fn closed(
    realm: NativeRealmKey,
    revision: u64,
) -> (ClosedDisassemblyActivityWitness, DisassemblyActivityStamp) {
    let stamp = DisassemblyActivityStamp {
        realm,
        stage: ContentStage::Level100,
        revision,
    };
    let switches = [
        OriginalActivitySwitch {
            id: 2520,
            enabled: false,
        },
        OriginalActivitySwitch {
            id: 389,
            enabled: false,
        },
    ];
    let actual = DisassemblyActivityObservation {
        stamp,
        completeness: ActivitySnapshotCompleteness::VerifiedComplete,
        master_enabled: true,
        switches: &switches,
    };
    (
        prove_closed_disassembly_activities(actual, stamp).unwrap(),
        stamp,
    )
}

fn actor(
    identity: &dof100_domain::native_pinned_roster::NativePinnedRosterMember,
    version: u64,
    balances: &SharedMaterialBalances,
    generation: u64,
) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: balances.scope(),
        role: identity.id,
        role_revision: version,
        selection_generation: nz(generation),
    }
}

fn projection(
    role: Role<'_>,
    balances: &SharedMaterialBalances,
    actor: SharedMaterialActorScope,
) -> MainBag13 {
    let result = prepare_closed_starter_main_bag(role, balances, actor, Some(actor), true).unwrap();
    assert_eq!(
        result.key(),
        MessageKey {
            class: 0,
            opcode: 13
        }
    );
    let encoded = result.encode().unwrap();
    assert_eq!(
        InventoryNotification::decode(result.key(), &encoded).unwrap(),
        result
    );
    let InventoryNotification::MainBag(bag) = result else {
        panic!("main bag");
    };
    bag
}

fn consumed(
    fresh: &ValidatedNativePinnedJob9TutorialPayload,
    quantity: u32,
) -> (ValidatedNativePinnedJob9Consumed, SharedMaterialBalances) {
    let (bytes, before) = moved(fresh);
    let moved_codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let codec = NativePinnedJob9ConsumedCodec::new(nz(1), PROFILE).unwrap();
    let before_pool = pool(&before, 0, 0, 0);
    let plan = plan(
        &moved_codec,
        &bytes,
        &before,
        &before_pool,
        gate(&before, &before_pool),
        &STARTER_DISASSEMBLY_C26_BODY,
        roll(quantity),
    )
    .unwrap();
    let (activity, stamp) = closed(before.identity().realm, 1);
    let prepared = codec.prepare(&plan, &activity, stamp).unwrap();
    let current = codec
        .decode(prepared.bytes(), before.identity(), 26)
        .unwrap();
    (current, plan.materials_after().clone())
}

fn assert_plain_rows(bag: &MainBag13, expected: &[(u16, u32, u32)]) {
    assert_eq!(bag.extra_slots(), 0);
    let rows: Vec<_> = bag
        .rows()
        .iter()
        .map(|r| (r.slot, r.template, r.quantity))
        .collect();
    assert_eq!(rows, expected);
    assert!(bag.rows().iter().all(|r| r.attributes == [0; 143]));
}

#[test]
fn actual_canonical_fresh_terminal_consumed_role_shapes_prepare_one_pool() {
    let store = repo();
    let first = fresh(&store, b"StarterA");
    let sibling = fresh(&store, b"StarterB");
    assert_ne!(first.identity().id, sibling.identity().id);
    let (current, balances) = consumed(&first, 6);
    let expected = [(0, 0, 0), (1, 1, 0), (367, 3037, 6), (369, 10100115, 1)];
    let prepared = projection(
        Role::Consumed(&current),
        &balances,
        actor(current.identity(), 26, &balances, 1),
    );
    assert_plain_rows(&prepared, &expected);
    // Independent closed sibling's current role is genuinely different.
    // Only account material rows necessarily match; the ordinary rows
    // are empty in these two particular closed prequest state types.
    let prepared_sibling = projection(
        Role::Tutorial(&sibling),
        &balances,
        actor(sibling.identity(), 0, &balances, 2),
    );
    assert_plain_rows(&prepared_sibling, &expected);
    assert_eq!(&prepared.rows()[2..], &prepared_sibling.rows()[2..]);
    // Separately use terminal type as current observation, not the formerly
    // consumed role's historical predecessor masquerading as current.
    let (_, sibling_terminal, _) = terminal(&sibling);
    assert_eq!(sibling_terminal.revision(), 24);
    assert_plain_rows(
        &projection(
            Role::Tutorial(&sibling_terminal),
            &balances,
            actor(sibling_terminal.identity(), 24, &balances, 3),
        ),
        &expected,
    );
}

#[test]
fn later_account_exchange_uses_current_balances_not_historical_earned_receipt() {
    let store = repo();
    let fresh = fresh(&store, b"StarterA");
    let (current, earned) = consumed(&fresh, 5);
    let initial = actor(current.identity(), 26, &earned, 1);
    let exchange = plan_seria_cube_exchange(
        &earned,
        initial,
        VerifiedSeriaCubeExchange {
            scope: initial,
            target: K::Cube3033,
            quantity: 1,
            original_shop_validated: true,
            current_owner_role_verified: true,
            source_unlocked: true,
            target_unlocked: true,
        },
    )
    .unwrap();
    let later = exchange.after();
    let current_actor = actor(current.identity(), 26, later, 2);
    let bag = projection(Role::Consumed(&current), later, current_actor);
    assert_plain_rows(
        &bag,
        &[(0, 0, 0), (1, 1, 0), (363, 3033, 1), (369, 10100115, 1)],
    );
    assert_eq!(earned.quantity(K::ColorlessCube), 5);
    assert_eq!(later.quantity(K::ColorlessCube), 0);
    assert_eq!(later.scope().revision, 2);
}

#[test]
fn unsupported_active_role_stale_scope_and_incomplete_material_observation_reject() {
    let store = repo();
    let fresh = fresh(&store, b"StarterA");
    let (_, _, active) = terminal(&fresh);
    let (current, balances) = consumed(&fresh, 7);
    let exact = actor(current.identity(), 26, &balances, 3);
    assert_eq!(
        prepare_closed_starter_main_bag(Role::Unsupported, &balances, exact, Some(exact), true),
        Err(BagError::UnsupportedCurrentRole)
    );
    let active_actor = actor(active.identity(), active.revision(), &balances, 3);
    assert_eq!(
        prepare_closed_starter_main_bag(
            Role::Tutorial(&active),
            &balances,
            active_actor,
            Some(active_actor),
            true
        ),
        Err(BagError::UnsupportedCurrentRole)
    );
    let mut wrong = exact;
    wrong.role_revision = 25;
    assert_eq!(
        prepare_closed_starter_main_bag(
            Role::Consumed(&current),
            &balances,
            wrong,
            Some(wrong),
            true
        ),
        Err(BagError::WrongCurrentScope)
    );
    wrong = exact;
    wrong.selection_generation = nz(4);
    assert!(
        prepare_closed_starter_main_bag(
            Role::Consumed(&current),
            &balances,
            exact,
            Some(wrong),
            true
        )
        .is_err()
    );
    assert!(
        prepare_closed_starter_main_bag(Role::Consumed(&current), &balances, exact, None, true)
            .is_err()
    );
    assert!(
        prepare_closed_starter_main_bag(
            Role::Consumed(&current),
            &balances,
            exact,
            Some(exact),
            false
        )
        .is_err()
    );
    let (_, moved) = moved(&fresh);
    let before = pool(&moved, 0, 0, 0);
    let stale_actor = actor(current.identity(), 26, &before, 4);
    assert_eq!(
        prepare_closed_starter_main_bag(
            Role::Consumed(&current),
            &before,
            stale_actor,
            Some(stale_actor),
            true
        ),
        Err(BagError::InconsistentMaterialObservation)
    );
    let inconsistent = pool(&moved, 1, 6, 1);
    let bad_actor = actor(current.identity(), 26, &inconsistent, 4);
    assert_eq!(
        prepare_closed_starter_main_bag(
            Role::Consumed(&current),
            &inconsistent,
            bad_actor,
            Some(bad_actor),
            true
        ),
        Err(BagError::InconsistentMaterialObservation)
    );
}
