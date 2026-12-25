use dof100_domain::{
    AccountId, CharacterId, ItemId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_equipment::StarterWearSlot,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_job9_town_move_codec::{
        NativePinnedJob9TownMoveCodec, NativePinnedJob9TownMoveError as E,
        TrustedNativeJob9TownMove,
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
fn derived_current_only_one_verified_shoulder_move() {
    let (bytes, historical) = terminal();
    let before = historical.clone();
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let r = request(&historical);
    let proof = trusted(&historical);
    assert_eq!(r.item.get(), 400180181);
    let pending = codec.plan(&bytes, &historical, proof, r).unwrap();
    codec
        .revalidate(&bytes, &historical, proof, r, &pending)
        .unwrap();
    assert_eq!(historical, before);
    let after = pending.after();
    assert_eq!(after.identity(), historical.identity());
    assert_eq!(after.revision(), 25);
    assert_eq!(after.historical_terminal(), &historical);
    assert_eq!(after.historical_bytes(), bytes.as_slice());
    assert_eq!(after.live_starter().scope().revision, 1);
    assert_eq!(
        after.live_starter().next_instance(),
        historical.live_starter().next_instance()
    );
    assert_eq!(after.movement().to, Position::Bag(9));
    assert_eq!(after.movement().local_id, r.local_id);
    for (before, after) in historical
        .live_starter()
        .instances()
        .iter()
        .zip(after.live_starter().instances())
    {
        let mut expected = *before;
        if before.local_id == r.local_id {
            assert_eq!(before.current_durability, 32);
            expected.position = Position::Bag(9);
        }
        assert_eq!(*after, expected);
    }
    assert_eq!(
        codec
            .decode(pending.after_bytes(), historical.identity(), 25)
            .unwrap(),
        *after
    );
    assert!(
        codec
            .decode(pending.after_bytes(), historical.identity(), 24)
            .is_err()
    );
    assert!(
        codec
            .plan(pending.after_bytes(), &historical, proof, r)
            .is_err()
    );
}

#[test]
fn incorrect_town_role_request_and_selection_generation_are_rejected_without_change() {
    let (bytes, historical) = terminal();
    let before = historical.clone();
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let r = request(&historical);
    let gate = trusted(&historical);
    for bad in [
        TrustedNativeJob9TownMove {
            ready: false,
            ..gate
        },
        TrustedNativeJob9TownMove {
            no_active_run: false,
            ..gate
        },
        TrustedNativeJob9TownMove { town: 39, ..gate },
        TrustedNativeJob9TownMove { area: 1, ..gate },
        TrustedNativeJob9TownMove {
            entry_revision: 1,
            ..gate
        },
    ] {
        assert_eq!(codec.plan(&bytes, &historical, bad, r), Err(E::WrongGate));
    }
    for bad in [
        NativePinnedLiveSelection {
            realm: NativeRealmKey::new(nz(2)),
            ..gate.selection
        },
        NativePinnedLiveSelection {
            owner: AccountId::new(2).unwrap(),
            ..gate.selection
        },
        NativePinnedLiveSelection {
            character: CharacterId::new(101).unwrap(),
            ..gate.selection
        },
        NativePinnedLiveSelection {
            expected_role_revision: 25,
            ..gate.selection
        },
    ] {
        assert_eq!(
            codec.plan(
                &bytes,
                &historical,
                TrustedNativeJob9TownMove {
                    selection: bad,
                    ..gate
                },
                r
            ),
            Err(E::WrongScope)
        );
    }
    for bad in [
        StarterMoveRequest {
            local_id: nz(99),
            ..r
        },
        StarterMoveRequest {
            item: ItemId::new(101010912).unwrap(),
            ..r
        },
        StarterMoveRequest {
            source: Position::Worn(StarterWearSlot::Coat),
            ..r
        },
        StarterMoveRequest {
            target: StarterMoveTarget::EmptyBag(10),
            ..r
        },
    ] {
        assert_eq!(
            codec.plan(&bytes, &historical, gate, bad),
            Err(E::WrongRequest)
        );
    }
    let pending = codec.plan(&bytes, &historical, gate, r).unwrap();
    assert_eq!(
        codec.revalidate(
            &bytes,
            &historical,
            TrustedNativeJob9TownMove {
                selection_generation: nz(5),
                ..gate
            },
            r,
            &pending
        ),
        Err(E::WrongRequest)
    );
    assert_eq!(historical, before);
}

#[test]
fn byte_tamper_remains_invalid_even_with_repaired_crc() {
    let (bytes, historical) = terminal();
    let codec = NativePinnedJob9TownMoveCodec::new(nz(1), PROFILE).unwrap();
    let pending = codec
        .plan(
            &bytes,
            &historical,
            trusted(&historical),
            request(&historical),
        )
        .unwrap();
    let current = pending.after_bytes();
    for at in [0, 4, 12, 20, 24, 32, 36, 37, 39, 40] {
        let mut altered = current.to_vec();
        altered[at] ^= 1;
        repair_crc(&mut altered);
        assert!(
            codec.decode(&altered, historical.identity(), 25).is_err(),
            "offset {at}"
        );
    }
    assert!(
        codec
            .decode(&current[..current.len() - 1], historical.identity(), 25)
            .is_err()
    );
    let other_generation = NativePinnedJob9TownMoveCodec::new(nz(2), PROFILE).unwrap();
    assert!(
        other_generation
            .decode(current, historical.identity(), 25)
            .is_err()
    );
    let mut wrong_identity = historical.identity().clone();
    wrong_identity.id = CharacterId::new(101).unwrap();
    assert!(codec.decode(current, &wrong_identity, 25).is_err());
}
