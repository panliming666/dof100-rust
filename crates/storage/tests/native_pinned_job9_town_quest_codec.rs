use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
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
        NativePinnedJob9TownMoveCodec, TrustedNativeJob9TownMove, ValidatedNativePinnedJob9TownMove,
    },
    native_pinned_job9_town_quest_codec::{
        NativePinnedJob9TownQuestCodec, NativePinnedJob9TownQuestError as E,
        TrustedNativeJob9TownQuest,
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

fn quest_gate(p: &ValidatedNativePinnedJob9TownMove) -> TrustedNativeJob9TownQuest {
    TrustedNativeJob9TownQuest {
        selection: NativePinnedLiveSelection {
            realm: p.identity().realm,
            owner: p.identity().owner,
            character: p.identity().id,
            expected_role_revision: p.revision(),
        },
        selection_generation: nz(5),
        entry_revision: 0,
        town: 38,
        area: 0,
        ready: true,
        no_active_run: true,
        original_eligible: true,
    }
}

#[test]
fn original_first_acceptance_keeps_moved_shoulder_and_uses_current_revision() {
    let (bytes, before) = moved();
    let original = before.clone();
    let codec = NativePinnedJob9TownQuestCodec::new(nz(1), PROFILE).unwrap();
    let gate = quest_gate(&before);
    let candidate = codec.plan_first(&bytes, &before, gate, 3145).unwrap();
    codec
        .revalidate_first(&bytes, &before, gate, 3145, &candidate)
        .unwrap();
    let after = candidate.after();
    assert_eq!(before, original);
    assert_eq!(before.revision(), 25);
    assert_eq!((after.revision(), after.quest_revision()), (26, 1));
    assert_eq!(after.identity(), before.identity());
    assert_eq!(after.prior_move(), &before);
    assert_eq!(after.prior_bytes(), bytes.as_slice());
    assert_eq!(after.live_starter(), before.live_starter());
    assert_eq!(after.live_starter().scope().revision, 1);
    assert_eq!(after.live_starter().instances().len(), 6);
    let shoulder = after
        .live_starter()
        .instances()
        .iter()
        .find(|row| row.item.get() == 400180181)
        .unwrap();
    assert_eq!(shoulder.position, Position::Bag(9));
    assert_eq!(shoulder.current_durability, 32);
    assert_eq!(
        after.live_progression(),
        before.historical_terminal().live_progression()
    );
    assert_eq!(after.live_progression().total_exp(), 1248);
    assert_eq!(
        after.current_skills(),
        before.historical_terminal().current_skills()
    );
    assert_eq!(after.current_skill_paid_sp(), 0);
    assert_eq!(after.live_gold(), 0);
    assert_eq!(after.raw_accepted_quests(), [3145]);
    assert!(after.raw_completed_quests().is_empty());
    assert!(!after.quest_ready());
    assert_eq!(
        codec
            .decode(candidate.after_bytes(), before.identity(), 26)
            .unwrap(),
        *after
    );
    assert!(
        codec
            .decode(candidate.after_bytes(), before.identity(), 25)
            .is_err()
    );
    assert!(
        codec
            .decode(candidate.after_bytes(), before.identity(), 24)
            .is_err()
    );
    assert!(
        codec
            .decode(before.historical_bytes(), before.identity(), 26)
            .is_err()
    );
    assert!(codec.decode(&bytes, before.identity(), 26).is_err());
    assert!(
        codec
            .plan_first(candidate.after_bytes(), &before, gate, 3145)
            .is_err()
    );
}

#[test]
fn actual_current_replay_is_noop_and_stale_or_wrong_scope_rejected() {
    let (bytes, before) = moved();
    let codec = NativePinnedJob9TownQuestCodec::new(nz(1), PROFILE).unwrap();
    let gate = quest_gate(&before);
    let candidate = codec.plan_first(&bytes, &before, gate, 3145).unwrap();
    let after = candidate.after();
    assert_eq!(
        codec.plan_first(&bytes, &before, gate, 4873),
        Err(E::UnsupportedQuest)
    );
    for bad in [
        TrustedNativeJob9TownQuest {
            ready: false,
            ..gate
        },
        TrustedNativeJob9TownQuest {
            original_eligible: false,
            ..gate
        },
        TrustedNativeJob9TownQuest {
            no_active_run: false,
            ..gate
        },
        TrustedNativeJob9TownQuest { town: 39, ..gate },
        TrustedNativeJob9TownQuest { area: 1, ..gate },
        TrustedNativeJob9TownQuest {
            entry_revision: 1,
            ..gate
        },
    ] {
        assert_eq!(
            codec.plan_first(&bytes, &before, bad, 3145),
            Err(E::WrongGate)
        );
    }
    for bad in [
        NativePinnedLiveSelection {
            expected_role_revision: 24,
            ..gate.selection
        },
        NativePinnedLiveSelection {
            expected_role_revision: 26,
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
            realm: NativeRealmKey::new(nz(2)),
            ..gate.selection
        },
    ] {
        assert_eq!(
            codec.plan_first(
                &bytes,
                &before,
                TrustedNativeJob9TownQuest {
                    selection: bad,
                    ..gate
                },
                3145
            ),
            Err(E::WrongScope)
        );
    }
    assert_eq!(
        codec.revalidate_first(
            &bytes,
            &before,
            TrustedNativeJob9TownQuest {
                selection_generation: nz(6),
                ..gate
            },
            3145,
            &candidate
        ),
        Err(E::WrongScope)
    );
    let current = TrustedNativeJob9TownQuest {
        selection: NativePinnedLiveSelection {
            expected_role_revision: 26,
            ..gate.selection
        },
        ..gate
    };
    assert_eq!(
        codec.verify_replay(candidate.after_bytes(), after, gate, 3145),
        Err(E::WrongScope)
    );
    codec
        .verify_replay(candidate.after_bytes(), after, current, 3145)
        .unwrap();
    assert_eq!(
        codec.verify_replay(candidate.after_bytes(), after, current, 4873),
        Err(E::UnsupportedQuest)
    );
    assert_eq!(after.revision(), 26);
    assert_eq!(after.quest_revision(), 1);
    assert_eq!(after.live_starter(), before.live_starter());
}

#[test]
fn canonical_moved_predecessor_is_required_even_with_repaired_crc() {
    let (bytes, before) = moved();
    let codec = NativePinnedJob9TownQuestCodec::new(nz(1), PROFILE).unwrap();
    let candidate = codec
        .plan_first(&bytes, &before, quest_gate(&before), 3145)
        .unwrap();
    let current = candidate.after_bytes();
    for at in [0, 4, 12, 20, 28, 32, 34, 36] {
        let mut altered = current.to_vec();
        altered[at] ^= 1;
        repair_crc(&mut altered);
        assert!(
            codec.decode(&altered, before.identity(), 26).is_err(),
            "offset {at}"
        );
    }
    assert!(
        codec
            .decode(&current[..current.len() - 1], before.identity(), 26)
            .is_err()
    );
    let mut identity = before.identity().clone();
    identity.id = CharacterId::new(101).unwrap();
    assert!(codec.decode(current, &identity, 26).is_err());
    let other = NativePinnedJob9TownQuestCodec::new(nz(2), PROFILE).unwrap();
    assert!(other.decode(current, before.identity(), 26).is_err());
}
