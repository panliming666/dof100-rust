use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_shared_materials::{
        SHARED_MATERIAL_MAX, SharedMaterialBalances, SharedMaterialKind as K, SharedMaterialRow,
        SharedMaterialScope,
    },
    native_starter_equipment::StarterWearSlot,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_job9_starter_disassembly::{
        NativeStarterDisassemblyError as E, STARTER_DISASSEMBLY_C26_BODY,
        TrustedNativeStarterDisassembly, TrustedStarterDisassemblyRoll,
        plan_native_job9_starter_disassembly as plan,
        revalidate_native_job9_starter_disassembly as revalidate,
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

fn terminal() -> (Vec<u8>, ValidatedNativePinnedJob9TutorialPayload) {
    let realm = NativeRealmKey::new(NonZeroU64::MIN);
    let owner = AccountId::new(1).unwrap();
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(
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
    .unwrap();
    let account = store.observe_pinned_account(realm, PROFILE, owner).unwrap();
    let request = NativePinnedRosterRequest {
        realm,
        profile_id: PROFILE.into(),
        owner,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            b"TownMove9",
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
    let p = tutor.decode(&original, role.identity(), 0).unwrap();
    let scope = NativeJob9TutorialScope {
        realm,
        owner,
        character: role.identity().id,
        run: nz(7),
    };
    let start = tutor
        .plan_event(&p, selection(&p), Event::Start(scope))
        .unwrap();
    let mut p = start.after().clone();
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
    (bytes, p)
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

fn moved() -> (Vec<u8>, ValidatedNativePinnedJob9TownMove) {
    let (bytes, historical) = terminal();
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
                _ => 7,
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

#[test]
fn every_original_draw_consumes_one_actual_shoulder_and_prepares_only_two_account_deltas() {
    let (bytes, before) = moved();
    let original = before.clone();
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let balance = pool(&before, 8, 11, 3);
    let original_balance = balance.clone();
    let trusted = gate(&before, &balance);
    for qty in 5..=10 {
        let proposal = plan(
            &codec,
            &bytes,
            &before,
            &balance,
            trusted,
            &STARTER_DISASSEMBLY_C26_BODY,
            roll(qty),
        )
        .unwrap();
        revalidate(
            &codec,
            &bytes,
            &before,
            &balance,
            trusted,
            &STARTER_DISASSEMBLY_C26_BODY,
            &proposal,
        )
        .unwrap();
        assert_eq!(before, original);
        assert_eq!(balance, original_balance);
        let role = proposal.role_after();
        assert_eq!(role.identity(), before.identity());
        assert_eq!((role.revision(), role.asset_revision()), (26, 2));
        assert_eq!(role.historical_move(), &before);
        assert_eq!(role.historical_bytes(), bytes.as_slice());
        assert_eq!(role.next_instance(), before.live_starter().next_instance());
        assert_eq!(role.consumed().item.get(), 400180181);
        assert_eq!(role.consumed().position, Position::Bag(9));
        assert_eq!(role.consumed().current_durability, 32);
        assert_eq!(role.consumed().local_id, before.movement().local_id);
        assert_eq!(
            role.remaining().as_slice(),
            before
                .live_starter()
                .instances()
                .iter()
                .filter(|row| row.local_id != role.consumed().local_id)
                .copied()
                .collect::<Vec<_>>()
                .as_slice()
        );
        assert!(
            role.remaining()
                .iter()
                .all(|row| matches!(row.position, Position::Worn(_)))
        );
        assert_eq!(
            role.historical_move()
                .historical_terminal()
                .live_progression()
                .total_exp(),
            1248
        );
        assert_eq!(proposal.materials_before(), &balance);
        let after = proposal.materials_after();
        assert_eq!(
            after.scope(),
            SharedMaterialScope {
                revision: 9,
                ..balance.scope()
            }
        );
        for kind in K::ALL {
            assert_eq!(
                after.quantity(kind),
                balance.quantity(kind)
                    + match kind {
                        K::ColorlessCube => qty,
                        K::CommonSoul => 1,
                        _ => 0,
                    }
            );
        }
        assert_eq!(
            proposal
                .earned()
                .map(|row| (row.kind.slot(), row.kind.item(), row.quantity)),
            [(367, 3037, qty), (369, 10100115, 1)]
        );
        let required = proposal.required_activity_resolution();
        assert_eq!(
            (
                required.battle_pass_fact_type,
                required.accepted_input_count,
                required.journey_activity
            ),
            (17, 1, 389)
        );
        assert_eq!(
            revalidate(
                &codec,
                &bytes,
                &before,
                after,
                trusted,
                &STARTER_DISASSEMBLY_C26_BODY,
                &proposal
            ),
            Err(E::WrongScope)
        );
    }
}

#[test]
fn complete_checked_caps_and_revision_overflow_never_propose_partial_credit() {
    let (bytes, before) = moved();
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let max = SHARED_MATERIAL_MAX;
    for (rev, cube, soul, expected) in [
        (0, max - 4, 0, E::Overflow),
        (0, 0, max, E::Overflow),
        (u64::MAX, 0, 0, E::RevisionOverflow),
    ] {
        let balance = pool(&before, rev, cube, soul);
        let original = balance.clone();
        assert_eq!(
            plan(
                &codec,
                &bytes,
                &before,
                &balance,
                gate(&before, &balance),
                &STARTER_DISASSEMBLY_C26_BODY,
                roll(5)
            ),
            Err(expected)
        );
        assert_eq!(balance, original);
    }
    let cap = pool(&before, 4, max - 5, max - 1);
    let candidate = plan(
        &codec,
        &bytes,
        &before,
        &cap,
        gate(&before, &cap),
        &STARTER_DISASSEMBLY_C26_BODY,
        roll(5),
    )
    .unwrap();
    assert_eq!(candidate.materials_after().quantity(K::ColorlessCube), max);
    assert_eq!(candidate.materials_after().quantity(K::CommonSoul), max);
}

#[test]
fn wrong_context_source_locks_body_roll_and_account_observations_fail_closed() {
    let (bytes, before) = moved();
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let balance = pool(&before, 8, 0, 0);
    let proof = gate(&before, &balance);
    for bad in [
        TrustedNativeStarterDisassembly { town: 38, ..proof },
        TrustedNativeStarterDisassembly { area: 0, ..proof },
        TrustedNativeStarterDisassembly { npc: 10, ..proof },
        TrustedNativeStarterDisassembly {
            entry_revision: 1,
            ..proof
        },
        TrustedNativeStarterDisassembly {
            ready: false,
            ..proof
        },
        TrustedNativeStarterDisassembly {
            no_active_run: false,
            ..proof
        },
        TrustedNativeStarterDisassembly {
            area_report_confirmed: false,
            ..proof
        },
    ] {
        assert_eq!(
            plan(
                &codec,
                &bytes,
                &before,
                &balance,
                bad,
                &STARTER_DISASSEMBLY_C26_BODY,
                roll(9)
            ),
            Err(E::WrongGate)
        );
    }
    for bad in [
        TrustedNativeStarterDisassembly {
            source_unlocked: false,
            ..proof
        },
        TrustedNativeStarterDisassembly {
            crystal_slot_unlocked: false,
            ..proof
        },
        TrustedNativeStarterDisassembly {
            soul_slot_unlocked: false,
            ..proof
        },
    ] {
        assert_eq!(
            plan(
                &codec,
                &bytes,
                &before,
                &balance,
                bad,
                &STARTER_DISASSEMBLY_C26_BODY,
                roll(9)
            ),
            Err(E::Locked)
        );
    }
    for wrong in [0, 4, 11, u32::MAX] {
        assert_eq!(
            plan(
                &codec,
                &bytes,
                &before,
                &balance,
                proof,
                &STARTER_DISASSEMBLY_C26_BODY,
                roll(wrong)
            ),
            Err(E::InvalidRoll)
        );
    }
    for at in [0, 1, 2, 3, 7, 8, 9] {
        let mut wrong = STARTER_DISASSEMBLY_C26_BODY;
        wrong[at] ^= 1;
        assert_eq!(
            plan(&codec, &bytes, &before, &balance, proof, &wrong, roll(9)),
            Err(E::WrongRequest)
        );
    }
    assert_eq!(
        plan(
            &codec,
            &bytes,
            &before,
            &balance,
            proof,
            &STARTER_DISASSEMBLY_C26_BODY[..9],
            roll(9)
        ),
        Err(E::WrongRequest)
    );
    for wrong in [
        NativePinnedLiveSelection {
            expected_role_revision: 26,
            ..proof.selection
        },
        NativePinnedLiveSelection {
            owner: AccountId::new(2).unwrap(),
            ..proof.selection
        },
        NativePinnedLiveSelection {
            character: CharacterId::new(101).unwrap(),
            ..proof.selection
        },
        NativePinnedLiveSelection {
            realm: NativeRealmKey::new(nz(2)),
            ..proof.selection
        },
    ] {
        assert_eq!(
            plan(
                &codec,
                &bytes,
                &before,
                &balance,
                TrustedNativeStarterDisassembly {
                    selection: wrong,
                    ..proof
                },
                &STARTER_DISASSEMBLY_C26_BODY,
                roll(9)
            ),
            Err(E::WrongScope)
        );
    }
    let foreign = SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            owner: AccountId::new(2).unwrap(),
            ..balance.scope()
        },
        &balance.rows(),
    )
    .unwrap();
    assert_eq!(
        plan(
            &codec,
            &bytes,
            &before,
            &foreign,
            gate(&before, &foreign),
            &STARTER_DISASSEMBLY_C26_BODY,
            roll(9)
        ),
        Err(E::WrongScope)
    );
    let next = pool(&before, 9, 1, 1);
    assert_eq!(
        plan(
            &codec,
            &bytes,
            &before,
            &next,
            proof,
            &STARTER_DISASSEMBLY_C26_BODY,
            roll(9)
        ),
        Err(E::WrongScope)
    );
    let candidate = plan(
        &codec,
        &bytes,
        &before,
        &balance,
        proof,
        &STARTER_DISASSEMBLY_C26_BODY,
        roll(9),
    )
    .unwrap();
    let changed_same_revision = pool(&before, 8, 1, 0);
    assert_eq!(
        revalidate(
            &codec,
            &bytes,
            &before,
            &changed_same_revision,
            proof,
            &STARTER_DISASSEMBLY_C26_BODY,
            &candidate
        ),
        Err(E::StalePlan)
    );
    assert_eq!(
        revalidate(
            &codec,
            &bytes,
            &before,
            &balance,
            TrustedNativeStarterDisassembly {
                selection_generation: nz(7),
                ..proof
            },
            &STARTER_DISASSEMBLY_C26_BODY,
            &candidate
        ),
        Err(E::StalePlan)
    );
    assert!(
        plan(
            &codec,
            before.historical_bytes(),
            &before,
            &balance,
            proof,
            &STARTER_DISASSEMBLY_C26_BODY,
            roll(9)
        )
        .is_err()
    );
}
