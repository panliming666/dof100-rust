use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
};
use dof100_server::{NativeCreation5Error, NativeCreation5Outcome, NativeCreation5Service};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, SyntheticBirthAccount,
    SyntheticBirthRealm, SyntheticCeraSeed,
};
use dof100_wire::NativeCreation5Reply;
use std::{num::NonZeroU64, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(1).unwrap())
}
fn repository(limit: i32, next_id: i32, wallet: Option<i32>) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(),
            world_revision: 8,
            next_id,
            configured_max: limit,
            accounts: vec![
                SyntheticBirthAccount {
                    owner: owner(1),
                    roster_revision: 10,
                    wallet: wallet.map(|amount| SyntheticCeraSeed {
                        amount,
                        revision: 7,
                    }),
                },
                SyntheticBirthAccount {
                    owner: owner(2),
                    roster_revision: 20,
                    wallet: Some(SyntheticCeraSeed {
                        amount: 500,
                        revision: 1,
                    }),
                },
            ],
        },
        PROFILE,
    )
    .unwrap()
}
fn request(name: &[u8], job: u8, branch: u32, extended: bool) -> Vec<u8> {
    let mut body = vec![job];
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    body.extend(vec![0; if extended { 6 } else { 2 }]);
    body.extend([255, 0]);
    body.extend(branch.to_le_bytes());
    body
}

#[test]
fn actual_cjk_and_non_bmp_commits_return_exact_index_and_raw_name_with_no_wallet_delta() {
    for amount in [0, 1200, i32::MAX] {
        let repo = repository(32, 100, Some(amount));
        let service = NativeCreation5Service::new(&repo);
        for (index, name) in [CJK, NON_BMP].into_iter().enumerate() {
            let selection = service
                .observe_trusted_character_list(realm(), PROFILE, owner(1))
                .unwrap();
            let before = selection.account();
            let NativeCreation5Outcome::Committed(committed) = service
                .create(owner(1), &selection, &request(name, 11, 4, index == 1), NOW)
                .unwrap()
            else {
                panic!("expected actual commit");
            };
            let mut ack = vec![1, index as u8, 0, name.len() as u8, 0, 0, 0];
            ack.extend(name);
            assert_eq!(committed.ack().encode(), ack);
            assert_eq!(
                NativeCreation5Reply::decode(&ack).unwrap(),
                *committed.ack()
            );
            let receipt = committed.receipt();
            let role = receipt.role();
            assert_eq!(
                role.identity().id,
                CharacterId::new(100 + index as u64).unwrap()
            );
            assert_eq!(usize::from(receipt.roster_index()), index);
            assert_eq!(role.identity().name.raw(), name);
            assert_eq!(receipt.account().wallet(), before.wallet());
            assert_eq!(
                receipt.account().world_revision(),
                before.world_revision() + 1
            );
            assert_eq!(
                receipt.account().roster_revision(),
                before.roster_revision() + 1
            );
            assert_eq!(receipt.account().roster()[index], *role.identity());
            assert_eq!(
                repo.load_pinned_role(realm(), PROFILE, owner(1), role.identity().id)
                    .unwrap(),
                *role
            );
            assert_eq!(
                repo.observe_pinned_account(realm(), PROFILE, owner(1))
                    .unwrap(),
                *receipt.account()
            );
        }
    }
}

#[test]
fn all_77_careers_and_both_aliases_commit_through_raw_body() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut total = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for raw in 0..count + u32::from(matches!(job, 9 | 10)) {
            let repo = repository(1, 1, Some(0));
            let svc = NativeCreation5Service::new(&repo);
            let selected = svc
                .observe_trusted_character_list(realm(), PROFILE, owner(1))
                .unwrap();
            let NativeCreation5Outcome::Committed(born) = svc
                .create(
                    owner(1),
                    &selected,
                    &request(b"Role", job as u8, raw, false),
                    NOW,
                )
                .unwrap()
            else {
                panic!("valid career");
            };
            assert_eq!(
                born.receipt().role().identity().birth_career.branch(),
                if matches!(job, 9 | 10) { 0 } else { raw as u8 }
            );
            total += 1;
        }
    }
    assert_eq!(total, 79);
}

#[test]
fn malformed_input_duplicate_and_capacity_fail_without_any_mutation() {
    let repo = repository(1, 100, Some(17));
    let svc = NativeCreation5Service::new(&repo);
    let selected = svc
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let mut wrong_tail = request(b"Good", 0, 0, true);
    wrong_tail[9] = 1;
    for body in [
        vec![],
        request(b"", 0, 0, false),
        request(&[0; 13], 0, 0, false),
        request(b" ", 0, 0, false),
        request(&[0x81], 0, 0, false),
        request(b"A\0", 0, 0, false),
        request(b"Good", 16, 0, false),
        request(b"Good", 9, 2, false),
        request(b"Good", 0, 256, false),
        wrong_tail,
    ] {
        assert_eq!(
            svc.create(owner(1), &selected, &body, NOW),
            Ok(NativeCreation5Outcome::Rejected20)
        );
        assert_eq!(
            repo.observe_pinned_account(realm(), PROFILE, owner(1))
                .unwrap(),
            *selected.account()
        );
    }
    assert!(matches!(
        svc.create(owner(1), &selected, &request(b"Alpha", 0, 1, false), NOW),
        Ok(NativeCreation5Outcome::Committed(_))
    ));
    assert_eq!(
        svc.create(owner(1), &selected, &request(b"Beta", 0, 1, false), NOW),
        Err(NativeCreation5Error::StaleSelection)
    );
    for (who, name) in [
        (owner(1), b"Beta".as_slice()),
        (owner(2), b"alpha".as_slice()),
    ] {
        let current = svc
            .observe_trusted_character_list(realm(), PROFILE, who)
            .unwrap();
        assert_eq!(
            svc.create(who, &current, &request(name, 0, 1, false), NOW),
            Ok(NativeCreation5Outcome::Rejected20)
        );
        assert_eq!(
            repo.observe_pinned_account(realm(), PROFILE, who).unwrap(),
            *current.account()
        );
    }
}

#[test]
fn scope_wallet_id_and_clock_are_not_client_authority() {
    let repo = repository(2, 65535, Some(20));
    let other = repository(2, 65535, Some(20));
    let svc = NativeCreation5Service::new(&repo);
    let selected = svc
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let body = request(b"Valid", 0, 0, false);
    assert_eq!(
        svc.create(owner(2), &selected, &body, NOW),
        Err(NativeCreation5Error::WrongSelection)
    );
    assert_eq!(
        NativeCreation5Service::new(&other).create(owner(1), &selected, &body, NOW),
        Err(NativeCreation5Error::WrongSelection)
    );
    assert!(matches!(
        svc.create(owner(1), &selected, &body, i64::MIN),
        Err(NativeCreation5Error::Storage(_))
    ));
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *selected.account()
    );
    assert!(matches!(
        svc.create(owner(1), &selected, &body, NOW),
        Ok(NativeCreation5Outcome::Committed(_))
    ));
    let last = svc
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        svc.create(owner(1), &last, &request(b"Full", 0, 0, false), NOW),
        Ok(NativeCreation5Outcome::Rejected20)
    );
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *last.account()
    );

    let unknown = repository(2, 1, None);
    let service = NativeCreation5Service::new(&unknown);
    let selection = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        service.create(owner(1), &selection, &body, NOW),
        Err(NativeCreation5Error::Storage(
            MemoryNativeBirthError::UnknownWallet
        ))
    );
    assert_eq!(
        unknown
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *selection.account()
    );
}

#[test]
fn two_concurrent_requests_from_one_observation_can_commit_only_one() {
    let repo = repository(2, 100, Some(12));
    let svc = NativeCreation5Service::new(&repo);
    let selected = svc
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let gate = Barrier::new(2);
    let outcomes = thread::scope(|scope| {
        let a = scope.spawn(|| {
            gate.wait();
            svc.create(owner(1), &selected, &request(b"One", 0, 0, false), NOW)
        });
        let b = scope.spawn(|| {
            gate.wait();
            svc.create(owner(1), &selected, &request(b"Two", 0, 0, false), NOW)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| matches!(r, Ok(NativeCreation5Outcome::Committed(_))))
            .count(),
        1
    );
    assert_eq!(outcomes.iter().filter(|r| r.is_err()).count(), 1);
    let actual = repo
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(actual.roster().len(), 1);
    assert_eq!(
        actual.world_revision(),
        selected.account().world_revision() + 1
    );
    assert_eq!(actual.wallet(), selected.account().wallet());
}
