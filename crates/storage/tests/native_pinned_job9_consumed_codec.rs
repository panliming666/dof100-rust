use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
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
        SharedMaterialBalances, SharedMaterialKind as K, SharedMaterialRow, SharedMaterialScope,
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
        NativePinnedJob9ConsumedCodec, NativePinnedJob9ConsumedError as E,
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

fn repair_crc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = !bytes[..end].iter().fold(!0u32, |acc, &byte| {
        let mut v = acc ^ u32::from(byte);
        for _ in 0..8 {
            v = (v >> 1) ^ if v & 1 != 0 { 0xedb88320 } else { 0 };
        }
        v
    });
    bytes[end..].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn canonical_five_current_items_and_historical_receipt_without_pool_mirror() {
    let (bytes, before) = moved();
    let move_codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let codec = NativePinnedJob9ConsumedCodec::new(nz(1), PROFILE).unwrap();
    let (activity, stamp) = closed(before.identity().realm, 18);
    for qty in 5..=10 {
        let balance = pool(&before, 8, 10, 3);
        let proposal = plan(
            &move_codec,
            &bytes,
            &before,
            &balance,
            gate(&before, &balance),
            &STARTER_DISASSEMBLY_C26_BODY,
            roll(qty),
        )
        .unwrap();
        let prepared = codec.prepare(&proposal, &activity, stamp).unwrap();
        let current = prepared.current();
        assert_eq!(current.identity(), before.identity());
        assert_eq!((current.revision(), current.asset_revision()), (26, 2));
        assert_eq!(current.historical_move(), &before);
        assert_eq!(current.historical_bytes(), bytes.as_slice());
        assert_eq!(current.consumed(), proposal.role_after().consumed());
        assert_eq!(current.remaining(), proposal.role_after().remaining());
        assert_eq!(current.remaining().len(), 5);
        assert!(
            current
                .remaining()
                .iter()
                .all(|row| row.local_id != current.consumed().local_id
                    && matches!(row.position, Position::Worn(_)))
        );
        assert_eq!(
            current.next_instance(),
            before.live_starter().next_instance()
        );
        let receipt = current.receipt_evidence();
        assert_eq!(receipt.material_before, balance.scope());
        assert_eq!(receipt.material_after, proposal.materials_after().scope());
        assert_eq!(receipt.earned, *proposal.earned());
        assert_eq!(receipt.activity, stamp);
        assert_eq!(prepared.bytes().len(), bytes.len() + 72 + 4);
        assert_eq!(
            codec
                .decode(prepared.bytes(), before.identity(), 26)
                .unwrap(),
            *current
        );
        assert!(
            codec
                .decode(prepared.bytes(), before.identity(), 25)
                .is_err()
        );

        // Same event/delta at the same independent account revision but
        // different synthetic valid prior pools: role evidence contains no
        // account quantities at all. Actual commit must compare full pools.
        let other_balance = pool(&before, 8, 200, 40);
        let other_proposal = plan(
            &move_codec,
            &bytes,
            &before,
            &other_balance,
            gate(&before, &other_balance),
            &STARTER_DISASSEMBLY_C26_BODY,
            roll(qty),
        )
        .unwrap();
        assert_ne!(proposal.materials_after(), other_proposal.materials_after());
        let other_prepared = codec.prepare(&other_proposal, &activity, stamp).unwrap();
        assert_eq!(other_prepared.bytes(), prepared.bytes());
    }
}

#[test]
fn wrong_activity_and_wrong_identity_or_generation_cannot_prepare_or_decode() {
    let (bytes, before) = moved();
    let move_codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let codec = NativePinnedJob9ConsumedCodec::new(nz(1), PROFILE).unwrap();
    let balance = pool(&before, 8, 0, 0);
    let proposal = plan(
        &move_codec,
        &bytes,
        &before,
        &balance,
        gate(&before, &balance),
        &STARTER_DISASSEMBLY_C26_BODY,
        roll(9),
    )
    .unwrap();
    let (activity, stamp) = closed(before.identity().realm, 18);
    assert_eq!(
        codec.prepare(
            &proposal,
            &activity,
            DisassemblyActivityStamp {
                revision: 19,
                ..stamp
            }
        ),
        Err(E::WrongActivity)
    );
    let (foreign, foreign_stamp) = closed(NativeRealmKey::new(nz(2)), 18);
    assert_eq!(
        codec.prepare(&proposal, &foreign, foreign_stamp),
        Err(E::WrongActivity)
    );
    let prepared = codec.prepare(&proposal, &activity, stamp).unwrap();
    let mut identity = before.identity().clone();
    identity.id = CharacterId::new(101).unwrap();
    assert!(codec.decode(prepared.bytes(), &identity, 26).is_err());
    let other = NativePinnedJob9ConsumedCodec::new(nz(2), PROFILE).unwrap();
    assert!(
        other
            .decode(prepared.bytes(), before.identity(), 26)
            .is_err()
    );
    assert!(codec.decode(&bytes, before.identity(), 26).is_err());
}

#[test]
fn malformed_event_fields_and_nested_predecessor_fail_even_with_repaired_crc() {
    let (bytes, before) = moved();
    let move_codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let codec = NativePinnedJob9ConsumedCodec::new(nz(1), PROFILE).unwrap();
    let balance = pool(&before, 8, 0, 0);
    let proposal = plan(
        &move_codec,
        &bytes,
        &before,
        &balance,
        gate(&before, &balance),
        &STARTER_DISASSEMBLY_C26_BODY,
        roll(9),
    )
    .unwrap();
    let (activity, stamp) = closed(before.identity().realm, 18);
    let prepared = codec.prepare(&proposal, &activity, stamp).unwrap();
    let current = prepared.bytes();
    for at in [0, 4, 12, 20, 28, 32, 40, 44, 47, 48, 56, 72] {
        let mut altered = current.to_vec();
        altered[at] ^= 1;
        repair_crc(&mut altered);
        assert!(
            codec.decode(&altered, before.identity(), 26).is_err(),
            "offset {at}"
        );
    }
    for invalid in [0, 4, 11, 255] {
        let mut altered = current.to_vec();
        altered[46] = invalid;
        repair_crc(&mut altered);
        assert_eq!(
            codec.decode(&altered, before.identity(), 26),
            Err(E::InvalidReceipt)
        );
    }
    let mut activity_overflow = current.to_vec();
    activity_overflow[64..72].copy_from_slice(&u64::MAX.to_le_bytes());
    repair_crc(&mut activity_overflow);
    assert_eq!(
        codec.decode(&activity_overflow, before.identity(), 26),
        Err(E::WrongActivity)
    );
    assert!(
        codec
            .decode(&current[..current.len() - 1], before.identity(), 26)
            .is_err()
    );
}
