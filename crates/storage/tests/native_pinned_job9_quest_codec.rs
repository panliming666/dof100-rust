use dof100_domain::{
    AccountId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_job9_quest_codec::{
        NativePinnedJob9QuestCodec, NativePinnedJob9QuestCodecError as E,
    },
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use std::num::NonZeroU64;
const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
fn selection(p: &ValidatedNativePinnedJob9TutorialPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: p.identity().realm,
        owner: p.identity().owner,
        character: p.identity().id,
        expected_role_revision: p.revision(),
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
fn exact_closed_first_acceptance_and_replay_reject_current_or_historical_tamper() {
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
            b"Quest9",
        )
        .unwrap(),
        job: 9,
        raw_branch: 1,
    };
    let proposal = store
        .plan_pinned_birth(owner, &request, 1766613600)
        .unwrap();
    let role = store
        .commit_pinned_birth(owner, &proposal, account.wallet())
        .unwrap()
        .role()
        .clone();
    let tutor = NativePinnedJob9TutorialCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let quest = NativePinnedJob9QuestCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let original = tutor.encode_fresh(&role).unwrap();
    let p = tutor.decode(&original, role.identity(), 0).unwrap();
    assert!(
        quest
            .plan_first(&original, &p, selection(&p), 3145)
            .is_err()
    );
    let scope = NativeJob9TutorialScope {
        realm,
        owner,
        character: role.identity().id,
        run: NonZeroU64::MIN,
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
    let pending = quest.plan_first(&bytes, &p, selection(&p), 3145).unwrap();
    quest
        .revalidate_first(&bytes, &p, selection(&p), 3145, &pending)
        .unwrap();
    assert_eq!(pending.before(), &p);
    let current = pending.after();
    assert_eq!((current.revision(), current.quest_revision()), (25, 1));
    assert_eq!(current.raw_accepted_quests(), &[3145]);
    assert_eq!(current.historical_terminal(), &p);
    assert_eq!(current.live_progression(), p.live_progression());
    assert_eq!(current.live_gold(), 0);
    assert_eq!(current.live_starter(), p.live_starter());
    assert_eq!(current.current_skills(), p.current_skills());
    let chosen = NativePinnedLiveSelection {
        expected_role_revision: 25,
        ..selection(&p)
    };
    quest
        .verify_replay(pending.after_bytes(), current, chosen, 3145)
        .unwrap();
    assert_eq!(
        quest.verify_replay(pending.after_bytes(), current, selection(&p), 3145),
        Err(E::StaleRole)
    );
    assert!(
        quest
            .verify_replay(pending.after_bytes(), current, chosen, 4873)
            .is_err()
    );
    assert_eq!(
        quest
            .decode(pending.after_bytes(), role.identity(), 25)
            .unwrap(),
        *current
    );
    let bytes = pending.after_bytes();
    let offset = 26 + u32::from_le_bytes(bytes[22..26].try_into().unwrap()) as usize;
    for i in [
        0,
        4,
        6,
        14,
        22,
        26,
        offset,
        offset + 8,
        offset + 9,
        offset + 17,
        offset + 23,
        bytes.len() - 5,
    ] {
        let mut bad = bytes.to_vec();
        bad[i] ^= 0x80;
        repair_crc(&mut bad);
        assert!(
            quest.decode(&bad, role.identity(), 25).is_err(),
            "changed {i}"
        );
    }
    let mut trailing = bytes.to_vec();
    trailing.insert(trailing.len() - 4, 0);
    repair_crc(&mut trailing);
    assert_eq!(
        quest.decode(&trailing, role.identity(), 25),
        Err(E::NonCanonicalPayload)
    );
    assert!(tutor.decode(bytes, role.identity(), 25).is_err());
    assert_eq!(
        store
            .load_pinned_role(realm, PROFILE, owner, role.identity().id)
            .unwrap(),
        role
    );
}
