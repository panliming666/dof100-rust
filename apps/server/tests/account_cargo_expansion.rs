use dof100_domain::{
    AccountCargoHeader, AccountId, Character, CharacterId, FatigueDay, FatigueState,
    NativeBagState, NativeWearState,
};
use dof100_server::{
    AccountCargoContext, AccountCargoExpansionService, AccountCargoPhase, AccountCargoService,
    ErrorCode as E, ExpansionCeraEvidence, TrustedExpansionCeraEvidence,
};
use dof100_storage::{
    AccountCargoExpansionReceipt, AccountCargoExpansionRequest,
    AccountCargoExpansionTransactionError, AccountCargoFirstExpansionRepository,
    AccountCargoOpenRequest, AccountCargoReceipt, AccountCargoRepository,
    AccountCargoTransactionError, AccountCargoVersion, CharacterRepository, CharacterVersion,
    MemoryCharacterRepository, StoreError, VersionedAccountCargo, VersionedCharacter,
};
use std::{
    num::NonZeroU64,
    sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    },
};

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn state(n: u64, who: u64, level: u8, gold: u64) -> Character {
    let mut c =
        Character::restore(id(n), owner(who), format!("synthetic {n}"), level, gold).unwrap();
    c.initialize_native_bag(NativeBagState::restore(0, vec![], [], [], nz(10)).unwrap())
        .unwrap();
    c.initialize_native_wear(NativeWearState::empty()).unwrap();
    c.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(7)]).unwrap(),
    )
    .unwrap();
    c
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn cargo_version(cargo: VersionedAccountCargo) -> AccountCargoVersion {
    AccountCargoVersion {
        owner: cargo.state.owner(),
        revision: cargo.revision,
    }
}
fn context(row: &VersionedCharacter) -> AccountCargoContext {
    AccountCargoContext {
        selected: Some(version(row)),
        phase: AccountCargoPhase::Town,
    }
}
fn request(row: &VersionedCharacter, cargo: VersionedAccountCargo) -> AccountCargoExpansionRequest {
    AccountCargoExpansionRequest {
        character: version(row),
        cargo: cargo_version(cargo),
    }
}
fn proof(req: AccountCargoExpansionRequest) -> TrustedExpansionCeraEvidence {
    // This isolated fixture explicitly supplies known nonnegative/no-mutation context.
    // We do not derive a Cera value from the persisted role or absent fields.
    TrustedExpansionCeraEvidence {
        character: req.character,
        cargo: req.cargo,
        evidence: ExpansionCeraEvidence::ConfirmedNonnegativeNoMutation,
    }
}
fn open(
    store: &MemoryCharacterRepository,
    n: u64,
    who: u64,
    gold_after: u64,
) -> (VersionedCharacter, VersionedAccountCargo) {
    let cargo = store
        .initialize_uncreated_account_cargo(owner(who))
        .unwrap();
    let character = store
        .create(state(n, who, 60, gold_after + 100_000))
        .unwrap();
    let committed = AccountCargoService::new(store)
        .open_trusted(
            owner(who),
            context(&character),
            AccountCargoOpenRequest {
                character: version(&character),
                cargo: cargo_version(cargo),
            },
        )
        .unwrap();
    (
        committed.receipt().character.clone(),
        committed.receipt().cargo,
    )
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}

#[test]
fn c305_then_first_expansion_preserves_all_other_character_assets_and_blocks_replay() {
    let store = MemoryCharacterRepository::default();
    let (row, cargo) = open(&store, 1, 1, 2_000_005);
    let sibling = store.create(state(2, 1, 60, 123)).unwrap();
    let other = store.initialize_uncreated_account_cargo(owner(2)).unwrap();
    assert_eq!((cargo.revision, cargo.state.capacity()), (1, 1));
    let req = request(&row, cargo);
    let svc = AccountCargoExpansionService::new(&store);
    let committed = svc
        .expand_first_trusted(owner(1), context(&row), req, Some(proof(req)))
        .unwrap();
    let mut candidate = row.state.clone();
    candidate.spend_gold(2_000_000).unwrap();
    let actual = read(&store, &row);
    assert_eq!(
        actual,
        VersionedCharacter {
            state: candidate,
            revision: 2
        }
    );
    assert_eq!(committed.receipt().character, actual);
    let expanded = store.load_account_cargo(owner(1)).unwrap();
    assert_eq!((expanded.state.capacity(), expanded.revision), (8, 2));
    assert_eq!(committed.receipt().cargo, expanded);
    assert_eq!(committed.header_projection().capacity, 8);
    assert_eq!(read(&store, &sibling), sibling);
    assert_eq!(store.load_account_cargo(owner(2)).unwrap(), other);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&row), req, Some(proof(req))),
        Err(E::Conflict)
    );
    let next = request(&actual, expanded);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&actual), next, Some(proof(next))),
        Err(E::Conflict)
    );
    assert_eq!(
        AccountCargoService::new(&store).open_trusted(
            owner(1),
            context(&actual),
            AccountCargoOpenRequest {
                character: version(&actual),
                cargo: cargo_version(expanded)
            }
        ),
        Err(E::Conflict)
    );
    let header = AccountCargoService::new(&store)
        .read_header_trusted(owner(1), context(&actual))
        .unwrap();
    assert_eq!(header.header.capacity, 8);
    assert_eq!(read(&store, &row), actual);
}

#[test]
fn invalid_capacity_missing_account_insufficient_gold_and_stale_versions_never_write() {
    let store = MemoryCharacterRepository::default();
    let (row, cargo) = open(&store, 1, 1, 1_999_999);
    let svc = AccountCargoExpansionService::new(&store);
    let req = request(&row, cargo);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&row), req, Some(proof(req))),
        Err(E::InsufficientGold)
    );
    let low = store.create(state(2, 1, 59, 2_000_000)).unwrap();
    let req = request(&low, cargo);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&low), req, Some(proof(req))),
        Err(E::InvalidCommand)
    );
    let high = store.create(state(3, 1, 60, i32::MAX as u64 + 1)).unwrap();
    let req = request(&high, cargo);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&high), req, Some(proof(req))),
        Err(E::InvalidCommand)
    );
    assert_eq!(read(&store, &low), low);
    assert_eq!(read(&store, &high), high);
    assert_eq!(read(&store, &row), row);
    assert_eq!(store.load_account_cargo(owner(1)).unwrap(), cargo);

    let uncreated = store.initialize_uncreated_account_cargo(owner(2)).unwrap();
    let unknown = store.create(state(4, 2, 60, 2_000_000)).unwrap();
    let req = request(&unknown, uncreated);
    assert_eq!(
        svc.expand_first_trusted(owner(2), context(&unknown), req, Some(proof(req))),
        Err(E::Conflict)
    );
    let row = store.create(state(5, 3, 60, 2_000_000)).unwrap();
    let req = AccountCargoExpansionRequest {
        character: version(&row),
        cargo: AccountCargoVersion {
            owner: owner(3),
            revision: 0,
        },
    };
    assert_eq!(
        svc.expand_first_trusted(owner(3), context(&row), req, Some(proof(req))),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(read(&store, &row), row);
    assert_eq!(read(&store, &unknown), unknown);
    assert_eq!(store.load_account_cargo(owner(2)).unwrap(), uncreated);

    let row = store.create(state(6, 1, 60, 3_000_000)).unwrap();
    let mut stale = request(&row, cargo);
    stale.cargo.revision += 1;
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&row), stale, Some(proof(stale))),
        Err(E::Conflict)
    );
    let mut forged = request(&row, uncreated);
    forged.cargo.owner = owner(2);
    assert_eq!(
        store.expand_account_cargo_first(forged),
        Err(StoreError::NotFound.into())
    );
    let mut next = row.state.clone();
    next.credit_gold(1).unwrap();
    let saved = store.save(row.revision, next).unwrap();
    let stale = request(&row, cargo);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(&row), stale, Some(proof(stale))),
        Err(E::Conflict)
    );
    assert_eq!(read(&store, &row), saved);
    assert_eq!(store.load_account_cargo(owner(1)).unwrap(), cargo);
}

#[test]
fn same_account_competing_roles_only_pay_once() {
    let store = MemoryCharacterRepository::default();
    let (first, cargo) = open(&store, 1, 1, 2_100_000);
    let second = store.create(state(2, 1, 60, 2_100_000)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            let req = request(&first, cargo);
            gate.wait();
            AccountCargoExpansionService::new(&store).expand_first_trusted(
                owner(1),
                context(&first),
                req,
                Some(proof(req)),
            )
        });
        let b = scope.spawn(|| {
            let req = request(&second, cargo);
            gate.wait();
            AccountCargoExpansionService::new(&store).expand_first_trusted(
                owner(1),
                context(&second),
                req,
                Some(proof(req)),
            )
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let a = read(&store, &first);
    let b = read(&store, &second);
    assert_eq!(a.state.gold() + b.state.gold(), 2_200_000);
    assert_eq!(
        a.revision + b.revision,
        first.revision + second.revision + 1
    );
    let header = store.load_account_cargo(owner(1)).unwrap();
    assert_eq!((header.state.capacity(), header.revision), (8, 2));
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(winner.receipt().cargo, header);
    if winner.receipt().character.state.id() == a.state.id() {
        assert_eq!(winner.receipt().character, a);
        assert_eq!(b, second);
    } else {
        assert_eq!(winner.receipt().character, b);
        assert_eq!(a, first);
    }
}

struct Probe {
    inner: MemoryCharacterRepository,
    calls: AtomicUsize,
    mode: u8,
}
impl CharacterRepository for Probe {
    fn create(&self, c: Character) -> Result<VersionedCharacter, StoreError> {
        self.inner.create(c)
    }
    fn load(&self, who: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.inner.load(who, id)
    }
    fn save(&self, revision: u64, c: Character) -> Result<VersionedCharacter, StoreError> {
        self.inner.save(revision, c)
    }
}
impl AccountCargoRepository for Probe {
    fn load_account_cargo(&self, who: AccountId) -> Result<VersionedAccountCargo, StoreError> {
        self.inner.load_account_cargo(who)
    }
    fn open_account_cargo(
        &self,
        req: AccountCargoOpenRequest,
    ) -> Result<AccountCargoReceipt, AccountCargoTransactionError> {
        self.inner.open_account_cargo(req)
    }
}
impl AccountCargoFirstExpansionRepository for Probe {
    fn expand_account_cargo_first(
        &self,
        req: AccountCargoExpansionRequest,
    ) -> Result<AccountCargoExpansionReceipt, AccountCargoExpansionTransactionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match self.mode {
            0 => self.inner.expand_account_cargo_first(req),
            1 => Err(StoreError::CommitOutcomeUnknown.into()),
            2 => {
                self.inner.expand_account_cargo_first(req)?;
                Err(StoreError::CommitOutcomeUnknown.into())
            }
            _ => {
                let old_header = self.inner.load_account_cargo(req.cargo.owner)?;
                let mut actual = self.inner.expand_account_cargo_first(req)?;
                actual.cargo = old_header;
                Ok(actual)
            }
        }
    }
}

#[test]
fn context_and_independent_cera_evidence_rejected_before_repository_and_unknown_not_retried() {
    for mode in [0, 1, 2, 3] {
        let store = Probe {
            inner: MemoryCharacterRepository::default(),
            calls: AtomicUsize::new(0),
            mode,
        };
        let (row, cargo) = open(&store.inner, 1, 1, 2_000_000);
        let req = request(&row, cargo);
        let valid = proof(req);
        let svc = AccountCargoExpansionService::new(&store);
        assert_eq!(
            svc.expand_first_trusted(owner(2), context(&row), req, Some(valid)),
            Err(E::CharacterUnavailable)
        );
        assert_eq!(
            svc.expand_first_trusted(
                owner(1),
                AccountCargoContext {
                    selected: None,
                    ..context(&row)
                },
                req,
                Some(valid)
            ),
            Err(E::CharacterUnavailable)
        );
        for phase in [AccountCargoPhase::Other, AccountCargoPhase::Unknown] {
            assert_eq!(
                svc.expand_first_trusted(
                    owner(1),
                    AccountCargoContext {
                        phase,
                        ..context(&row)
                    },
                    req,
                    Some(valid)
                ),
                Err(E::InvalidCommand)
            );
        }
        assert_eq!(
            svc.expand_first_trusted(owner(1), context(&row), req, None),
            Err(E::EligibilityRequired)
        );
        assert_eq!(
            svc.expand_first_trusted(
                owner(1),
                context(&row),
                req,
                Some(TrustedExpansionCeraEvidence {
                    evidence: ExpansionCeraEvidence::Unknown,
                    ..valid
                })
            ),
            Err(E::EligibilityRequired)
        );
        let mut wrong = valid;
        wrong.cargo.revision += 1;
        assert_eq!(
            svc.expand_first_trusted(owner(1), context(&row), req, Some(wrong)),
            Err(E::Conflict)
        );
        let mut wrong = valid;
        wrong.character.id = id(9);
        assert_eq!(
            svc.expand_first_trusted(owner(1), context(&row), req, Some(wrong)),
            Err(E::CharacterUnavailable)
        );
        assert_eq!(store.calls.load(Ordering::SeqCst), 0);
        assert_eq!(read(&store, &row), row);
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), cargo);
        let outcome = svc.expand_first_trusted(owner(1), context(&row), req, Some(valid));
        assert_eq!(store.calls.load(Ordering::SeqCst), 1);
        if mode == 0 {
            assert_eq!(outcome.unwrap().header_projection().capacity, 8);
        } else {
            assert_eq!(outcome, Err(E::CommitOutcomeUnknown));
        }
        if mode == 1 {
            assert_eq!(read(&store, &row), row);
            assert_eq!(store.load_account_cargo(owner(1)).unwrap(), cargo);
        } else {
            assert_eq!(read(&store, &row).state.gold(), 0);
            assert_eq!(
                store.load_account_cargo(owner(1)).unwrap().state.capacity(),
                8
            );
        }
    }
}

#[test]
fn pure_two_row_candidate_rejects_both_revision_overflows() {
    for (role_rev, cargo_rev) in [(u64::MAX, 0), (0, u64::MAX)] {
        let role = VersionedCharacter {
            state: state(1, 1, 60, 2_000_000),
            revision: role_rev,
        };
        let cargo = VersionedAccountCargo {
            state: AccountCargoHeader::restore_known(owner(1), 1).unwrap(),
            revision: cargo_rev,
        };
        let req = request(&role, cargo);
        assert_eq!(
            req.prepare_locked(Some(&role), Some(&cargo)),
            Err(StoreError::RevisionOverflow.into())
        );
        assert_eq!(role.state.gold(), 2_000_000);
        assert_eq!(cargo.state.capacity(), 1);
    }
}
